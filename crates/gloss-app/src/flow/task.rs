//! 编排用例·任务段：消费通道 4（取材产物与任务回传）→ 状态机转移 →
//! 通道 3 下发 → 批后露面决策与重绘。显形“要不要”的策略归状态机，
//! “怎么显示”在显隐段。缓存命中的提交例外：壳在提交后查任务缓存，
//! 命中即定格产物卡，不经确认也不经通道 3。

use gloss_core::log::{Span, debug, info, thread, warn};
use gloss_core::model::GlossError;
use gloss_core::task::TaskInput;
use winit::dpi::LogicalPosition;

use crate::channel::{Command, Event, Traced};
use crate::machine::{
    FailureOutcome, Generation, InputOutcome, OverlayView, ProbeId, RunRequest, TaskStateMachine,
    event_kind, should_reveal,
};
use crate::present::windows::WindowManager;
use crate::runtime::cache::cache_key;

use super::reveal::show_position;
use crate::app::GlossApp;

impl GlossApp {
    pub(crate) fn drain_events(
        &mut self,
        centered_position: impl FnOnce(&WindowManager) -> LogicalPosition<f64>,
    ) {
        let events: Vec<Event> = self
            .endpoints
            .as_ref()
            .map_or(Vec::new(), |e| e.events.try_iter().collect());
        let mut batch = Vec::with_capacity(events.len());
        for event in events {
            let kind = event_kind(&event);
            let Some(accepted) = self.accept_event(event) else {
                continue;
            };
            batch.push((kind, accepted));
        }
        let pending_reveal = std::mem::take(&mut self.session.pending_reveal);
        if should_reveal(pending_reveal, self.machine.overlay_view().is_some(), batch)
            && let Some(windows) = &mut self.workspace.windows
        {
            let centered = centered_position(windows);
            let (position, placement) = show_position(
                self.session.selection_anchor,
                self.machine.generation(),
                centered,
            );
            windows.set_placement(placement);
            let position = windows.clamp_position(position);
            self.show_overlay(position);
        }
        self.request_redraw();
    }

    fn accept_event(&mut self, event: Event) -> Option<bool> {
        match event {
            Event::SecretPrewarmed { result } => {
                self.on_secret_prewarmed(&result);
                None
            }
            Event::InputReady { generation, input } => {
                Some(self.accept_input(ProbeId::from_wire(generation), input))
            }
            Event::TaskClassified { generation, kind } => {
                Some(self.accept_classified(Generation::from_wire(generation), kind))
            }
            Event::TaskChunk { generation, delta } => {
                Some(self.accept_chunk(Generation::from_wire(generation), delta))
            }
            Event::TaskRepairing { generation } => {
                Some(self.accept_repairing(Generation::from_wire(generation)))
            }
            Event::LanguageRepairing { generation } => {
                Some(self.accept_language_repairing(Generation::from_wire(generation)))
            }
            Event::TaskDone {
                generation,
                outcome,
            } => Some(self.accept_done(Generation::from_wire(generation), outcome)),
            Event::TaskFailed { generation, error } => Some(self.accept_failed(
                ProbeId::from_wire(generation),
                Generation::from_wire(generation),
                &error,
            )),
        }
    }

    pub(crate) fn accept_input(&mut self, probe: ProbeId, input: TaskInput) -> bool {
        if self.machine.probe_id() == Some(probe) {
            return self.commit_probe(probe, input);
        }
        debug!(
            thread = thread::UI,
            generation = probe.wire(),
            current = self.machine.generation().wire(),
            "stale or unexpected input ready dropped"
        );
        false
    }

    fn commit_probe(&mut self, probe: ProbeId, input: TaskInput) -> bool {
        let image_bytes = match &input {
            TaskInput::Image { png, .. } => Some(png.len()),
            _ => None,
        };
        match self.machine.commit_probe(probe, input) {
            InputOutcome::Pending => {
                self.session.probe_front_app = None;
                if self.settle_cached_hit(probe) {
                    return true;
                }
                match image_bytes {
                    Some(bytes) => info!(
                        thread = thread::UI,
                        generation = probe.wire(),
                        bytes,
                        "pasteboard image committed, pending user confirmation"
                    ),
                    None => info!(
                        thread = thread::UI,
                        generation = probe.wire(),
                        "selection committed, pending user confirmation"
                    ),
                }
                self.session.pending_reveal = true;
                true
            }
            InputOutcome::Blocked(reason) => {
                warn!(
                    thread = thread::UI,
                    generation = probe.wire(),
                    reason = ?reason,
                    "probed selection suppressed by the sensitive content guard, task not dispatched"
                );
                self.session.probe_front_app = None;
                false
            }
            InputOutcome::Ignored => {
                debug!(
                    thread = thread::UI,
                    generation = probe.wire(),
                    current = self.machine.generation().wire(),
                    "stale probe result dropped"
                );
                false
            }
        }
    }

    fn settle_cached_hit(&mut self, probe: ProbeId) -> bool {
        let cached = match self.machine.overlay_view() {
            Some(OverlayView::Pending { input, options }) => {
                self.env.task_cache.get(cache_key(input, options))
            }
            _ => None,
        };
        let Some(outcome) = cached else {
            return false;
        };
        let settled = self.machine.settle_cached(outcome);
        debug_assert!(
            settled,
            "the view was pending at the lookup a moment ago; \
             anything that moved it in between must be re-examined"
        );
        info!(
            thread = thread::UI,
            generation = probe.wire(),
            "cache hit, outcome settled without the confirmation gate"
        );
        self.session.pending_reveal = true;
        true
    }

    pub(crate) fn send_run(&mut self, request: RunRequest) {
        let Some(endpoints) = &self.endpoints else {
            warn!(
                thread = thread::UI,
                generation = request.generation.wire(),
                "endpoints missing, task dropped"
            );
            self.machine.fail_transport(request.generation);
            return;
        };
        let traced = Traced {
            payload: Command::RunTask {
                generation: request.generation.wire(),
                input: request.input,
                options: request.options,
                cancel: request.cancel,
            },
            span: self.span_for(request.generation).unwrap_or_else(Span::none),
        };
        if endpoints.commands.send(traced).is_err() {
            warn!(
                thread = thread::UI,
                generation = request.generation.wire(),
                "command channel closed, task dropped"
            );
            self.machine.fail_transport(request.generation);
        }
    }

    fn forward_stream_event(
        &mut self,
        generation: Generation,
        forward: impl FnOnce(&mut TaskStateMachine, Generation) -> bool,
        dropped_message: &str,
    ) -> bool {
        let accepted = forward(&mut self.machine, generation);
        if !accepted {
            debug!(
                thread = thread::UI,
                generation = generation.wire(),
                current = self.machine.generation().wire(),
                state = ?self.machine.state(),
                "{}", dropped_message
            );
        }
        accepted
    }

    fn accept_chunk(&mut self, generation: Generation, delta: String) -> bool {
        self.forward_stream_event(
            generation,
            |machine, generation| machine.accept_chunk(generation, delta),
            "superseded or hidden chunk dropped",
        )
    }

    fn accept_repairing(&mut self, generation: Generation) -> bool {
        self.forward_stream_event(
            generation,
            |machine, generation| machine.accept_repairing(generation),
            "superseded or hidden repair marker dropped",
        )
    }

    fn accept_language_repairing(&mut self, generation: Generation) -> bool {
        self.forward_stream_event(
            generation,
            |machine, generation| machine.accept_language_repairing(generation),
            "superseded or hidden language repair marker dropped",
        )
    }

    fn accept_classified(
        &mut self,
        generation: Generation,
        kind: gloss_core::task::TaskKind,
    ) -> bool {
        self.forward_stream_event(
            generation,
            |machine, generation| machine.accept_classified(generation, kind),
            "stale classification dropped",
        )
    }

    pub(crate) fn accept_done(
        &mut self,
        generation: Generation,
        outcome: gloss_core::task::TaskOutcome,
    ) -> bool {
        let accepted = self.machine.accept_done(generation, outcome);
        if accepted {
            info!(
                thread = thread::UI,
                generation = generation.wire(),
                "task done, showing outcome"
            );
        } else {
            debug!(
                thread = thread::UI,
                generation = generation.wire(),
                current = self.machine.generation().wire(),
                state = ?self.machine.state(),
                "superseded or hidden task done dropped"
            );
        }
        accepted
    }

    pub(crate) fn accept_failed(
        &mut self,
        probe: ProbeId,
        generation: Generation,
        error: &gloss_core::model::GlossError,
    ) -> bool {
        if self.machine.probe_id() == Some(probe) {
            return self.fail_probe(probe, error);
        }
        match self.machine.accept_failed(generation, error) {
            FailureOutcome::Shown => {
                warn!(
                    thread = thread::UI,
                    generation = generation.wire(),
                    error = %error,
                    "task failed"
                );
                true
            }
            FailureOutcome::SilentlyDropped => {
                debug!(
                    thread = thread::UI,
                    generation = generation.wire(),
                    error = %error,
                    "silent failure dropped outside the probe path"
                );
                false
            }
            FailureOutcome::Ignored => {
                info!(
                    thread = thread::UI,
                    generation = generation.wire(),
                    current = self.machine.generation().wire(),
                    "stale task failed dropped, superseded by a newer gesture"
                );
                false
            }
        }
    }

    fn fail_probe(&mut self, probe: ProbeId, error: &gloss_core::model::GlossError) -> bool {
        match self.machine.commit_probe_failed(probe, error) {
            FailureOutcome::SilentlyDropped => {
                let front_app = self
                    .session
                    .probe_front_app
                    .as_ref()
                    .map(|app| {
                        app.bundle_id
                            .as_deref()
                            .or(app.name.as_deref())
                            .unwrap_or("unknown")
                    })
                    .unwrap_or("unknown");
                info!(
                    thread = thread::UI,
                    generation = probe.wire(),
                    error = %error,
                    front_app,
                    "selection probe found nothing, treated as a mis-slide"
                );
                self.session.probe_front_app = None;
                false
            }
            FailureOutcome::Shown => {
                warn!(
                    thread = thread::UI,
                    generation = probe.wire(),
                    error = %error,
                    "probe failed"
                );
                self.session.probe_front_app = None;
                true
            }
            FailureOutcome::Ignored => {
                debug!(
                    thread = thread::UI,
                    generation = probe.wire(),
                    current = self.machine.generation().wire(),
                    "stale probe failure dropped"
                );
                false
            }
        }
    }
}

impl GlossApp {
    pub(crate) fn on_accessibility_granted(&mut self) {
        if self.session.permissions_ready {
            debug!(
                thread = thread::UI,
                "accessibility grant event ignored, permissions already ready"
            );
            return;
        }
        self.session.permissions_ready = true;
        info!(
            thread = thread::UI,
            "accessibility granted mid-run, dispatching the deferred secret prewarm"
        );
        self.send_secret_prewarm();
    }

    pub(crate) fn send_secret_prewarm(&mut self) {
        if !self.session.permissions_ready {
            debug!(
                thread = thread::UI,
                "startup permissions not ready, secret prewarm deferred to the first task"
            );
            return;
        }
        let keychain_id = self
            .env
            .config
            .snapshot()
            .resolved_provider()
            .keychain_id
            .clone();
        let Some(endpoints) = &self.endpoints else {
            return;
        };
        let command = Traced::untraced(Command::PrewarmSecret { keychain_id });
        if let Err(err) = endpoints.commands.send(command) {
            debug!(
                thread = thread::UI,
                error = %err,
                "command channel closed, secret prewarm dropped"
            );
        }
    }

    pub(crate) fn on_secret_prewarmed(&mut self, result: &Result<(), GlossError>) {
        if let Err(err) = result {
            debug!(thread = thread::UI, error = %err, "secret prewarm reported failure");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gloss_core::config::{Config, DEFAULT_MODEL};
    use gloss_core::engine::RepairPhase;
    use gloss_core::model::{GlossError, Lang, Locale};
    use gloss_core::task::TaskInput;

    use crate::app::test_support::{
        DrivenApp, driven_app, driven_app_without_startup_permissions, generation, outcome_note,
        plain_outcome, probe_id, streaming_raw, text_input, trigger_selection,
    };
    use crate::channel::{AcquireCommand, Command, PlatformEvent, Traced};
    use crate::machine::{AppState, OverlayView, task_options};
    use crate::runtime::cache::cache_key;
    use crate::ui::popup::OverlayAction;

    use crate::app::GlossApp;

    fn confirm(app: &mut GlossApp) {
        app.handle_overlay_action(OverlayAction::Confirm);
    }

    fn warm_cache(app: &mut GlossApp, input: &TaskInput, note: &str) {
        let options = task_options(&Config::default(), Locale::Zh);
        let key = cache_key(input, &options);
        app.env.task_cache.set(key, plain_outcome(note));
    }

    fn pasteboard_probe(app: &mut GlossApp, pe_tx: &crossbeam_channel::Sender<PlatformEvent>) {
        pe_tx
            .send(PlatformEvent::PasteboardImageObserved)
            .expect("platform channel open");
        app.drain_platform_events();
    }

    fn image_input() -> TaskInput {
        TaskInput::Image {
            png: Arc::from(&b"png-bytes"[..]),
        }
    }

    fn expect_idle_probe(
        app: &mut GlossApp,
        pe_tx: &crossbeam_channel::Sender<PlatformEvent>,
        ac_rx: &crossbeam_channel::Receiver<Traced<AcquireCommand>>,
    ) {
        trigger_selection(app, pe_tx);
        assert_eq!(
            app.machine.state(),
            AppState::Idle,
            "the probe leaves the state machine alone until content arrives"
        );
        assert_eq!(app.machine.generation(), generation(0));
        assert!(matches!(
            ac_rx.try_recv().unwrap().payload,
            AcquireCommand::AcquireText { generation: 1, .. }
        ));
    }

    #[test]
    fn accessibility_grant_event_unblocks_and_dispatches_deferred_prewarm() {
        let DrivenApp {
            mut app,
            pe_tx,
            ac_rx: _ac_rx,
            mut cmd_rx,
            ..
        } = driven_app_without_startup_permissions();

        pe_tx
            .send(PlatformEvent::AccessibilityGranted)
            .expect("platform channel open");
        app.drain_platform_events();

        let first = cmd_rx
            .try_recv()
            .expect("the grant must unblock the deferred prewarm");
        assert!(
            matches!(first.payload, Command::PrewarmSecret { .. }),
            "the dispatched command is the secret prewarm, got {:?}",
            first.payload
        );

        pe_tx
            .send(PlatformEvent::AccessibilityGranted)
            .expect("platform channel open");
        app.drain_platform_events();
        assert!(
            cmd_rx.try_recv().is_err(),
            "a repeat grant event must not re-dispatch: the gate stays unblocked"
        );
    }

    #[test]
    fn accessibility_grant_event_is_a_noop_when_already_ready() {
        let DrivenApp {
            mut app,
            pe_tx,
            ac_rx: _ac_rx,
            mut cmd_rx,
            ..
        } = driven_app();

        pe_tx
            .send(PlatformEvent::AccessibilityGranted)
            .expect("platform channel open");
        app.drain_platform_events();
        assert!(
            cmd_rx.try_recv().is_err(),
            "a ready app gains nothing from the grant event"
        );
    }

    #[test]
    fn prewarm_dispatches_the_configured_keychain_entry_exactly_once() {
        let DrivenApp {
            mut app,
            ac_rx: _ac_rx,
            mut cmd_rx,
            ..
        } = driven_app();

        app.send_secret_prewarm();
        app.send_secret_prewarm();

        let first = cmd_rx
            .try_recv()
            .expect("the first prewarm lands on channel 3");
        assert!(
            matches!(
                first.payload,
                Command::PrewarmSecret { ref keychain_id }
                    if *keychain_id == app.env.config.snapshot().resolved_provider().keychain_id
            ),
            "the entry id must come from the current snapshot, got {:?}",
            first.payload
        );
        let second = cmd_rx.try_recv().expect("each call sends its own command");
        assert!(matches!(second.payload, Command::PrewarmSecret { .. }));
        assert!(
            cmd_rx.try_recv().is_err(),
            "two calls send exactly two commands"
        );
    }

    #[test]
    fn prewarm_without_endpoints_is_a_silent_no_op() {
        let DrivenApp {
            mut app,
            ac_rx: _ac_rx,
            mut cmd_rx,
            ..
        } = driven_app();
        app.endpoints = None;

        app.send_secret_prewarm();
        assert!(
            cmd_rx.try_recv().is_err(),
            "no endpoints means nothing is sent and nothing panics"
        );
    }

    #[test]
    fn prewarm_is_deferred_when_startup_permissions_are_not_ready() {
        let DrivenApp {
            mut app,
            ac_rx: _ac_rx,
            mut cmd_rx,
            ..
        } = driven_app_without_startup_permissions();

        app.send_secret_prewarm();
        assert!(
            cmd_rx.try_recv().is_err(),
            "with permission guidance still in flight the keychain read must not be pulled \
             forward to startup"
        );
    }

    #[test]
    fn a_repair_marker_resets_the_stream_through_the_shell() {
        let DrivenApp {
            mut app,
            pe_tx,
            ac_rx: _ac_rx,
            cmd_rx: _cmd_rx,
            ..
        } = driven_app();
        trigger_selection(&mut app, &pe_tx);
        assert!(app.accept_input(probe_id(1), text_input("hello")));
        confirm(&mut app);
        app.accept_chunk(generation(1), "上一轮的违约正文".into());

        assert!(
            app.accept_repairing(generation(1)),
            "the shell adopts the current generation's repair marker"
        );
        assert!(
            matches!(
                app.machine.overlay_view(),
                Some(OverlayView::Streaming {
                    raw,
                    repairing: Some(RepairPhase::Task),
                    ..
                }) if raw.is_empty()
            ),
            "the shell clears the violated accumulation and flips the repairing footer"
        );

        assert!(
            !app.accept_repairing(generation(9)),
            "a stale repair marker is dropped without disturbing the live session"
        );
        assert!(matches!(
            app.machine.overlay_view(),
            Some(OverlayView::Streaming {
                repairing: Some(RepairPhase::Task),
                ..
            })
        ));
    }

    #[test]
    fn a_language_repair_marker_keeps_the_stream_through_the_shell() {
        let DrivenApp {
            mut app,
            pe_tx,
            ac_rx: _ac_rx,
            cmd_rx: _cmd_rx,
            ..
        } = driven_app();
        trigger_selection(&mut app, &pe_tx);
        assert!(app.accept_input(probe_id(1), text_input("hello")));
        confirm(&mut app);
        app.accept_chunk(generation(1), "已在屏上的上一条回复".into());

        assert!(
            app.accept_language_repairing(generation(1)),
            "the shell adopts the current generation's language repair marker"
        );
        assert!(
            matches!(
                app.machine.overlay_view(),
                Some(OverlayView::Streaming {
                    raw,
                    repairing: Some(RepairPhase::Language),
                    ..
                }) if raw == "已在屏上的上一条回复"
            ),
            "the dark run keeps the delivered reply on screen and only flips the footer"
        );

        assert!(
            !app.accept_language_repairing(generation(9)),
            "a stale language repair marker is dropped without disturbing the live session"
        );
        assert!(matches!(
            app.machine.overlay_view(),
            Some(OverlayView::Streaming {
                repairing: Some(RepairPhase::Language),
                ..
            })
        ));
    }

    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "DrivenApp 具名解构比元组多占五行，测试主体本身在限内，拆体会割裂双任务竞速的时序叙述"
    )]
    fn late_events_of_superseded_trigger_do_not_bleed() {
        let DrivenApp {
            mut app,
            pe_tx,
            ac_rx,
            mut cmd_rx,
            ..
        } = driven_app();

        expect_idle_probe(&mut app, &pe_tx, &ac_rx);

        assert!(app.accept_input(probe_id(1), text_input("A")));
        assert!(
            matches!(app.machine.state(), AppState::PendingConfirm),
            "the commit parks the pending card; channel 3 stays silent until the confirm"
        );
        assert!(cmd_rx.try_recv().is_err());
        confirm(&mut app);
        assert_eq!(
            app.machine.generation(),
            generation(1),
            "commit promotes the probe id"
        );
        assert_eq!(app.machine.state(), AppState::Translating);
        let Command::RunTask {
            generation: 1,
            cancel: token_a,
            ..
        } = cmd_rx.try_recv().unwrap().payload
        else {
            panic!("expected a RunTask command, got another variant")
        };
        assert!(!token_a.is_cancelled());

        assert!(app.accept_chunk(generation(1), "部分A".into()));
        assert!(streaming_raw(&app).contains("部分A"));

        trigger_selection(&mut app, &pe_tx);
        assert_eq!(
            app.machine.generation(),
            generation(1),
            "the second gesture probes without superseding anything"
        );
        assert_eq!(
            app.machine.state(),
            AppState::Translating,
            "the visible session keeps running while the probe is out"
        );
        assert!(!token_a.is_cancelled(), "a probe must not cancel task A");
        assert!(
            app.accept_chunk(generation(1), "续A".into()),
            "A's stream keeps flowing during the probe"
        );

        assert!(app.accept_input(probe_id(2), text_input("B")));
        assert!(token_a.is_cancelled(), "the commit supersedes task A");
        confirm(&mut app);
        assert!(matches!(
            cmd_rx.try_recv().unwrap().payload,
            Command::RunTask { generation: 2, .. }
        ));
        assert!(!app.accept_chunk(generation(1), "迟到A".into()));
        assert!(!app.accept_done(generation(1), plain_outcome("迟到结果A")));
        assert!(app.accept_done(generation(2), plain_outcome("结果B")));
        assert_eq!(app.machine.state(), AppState::Show);
        assert_eq!(outcome_note(&app), "结果B");
    }

    #[test]
    fn failed_task_lands_in_error_and_retry_works() {
        let DrivenApp {
            mut app,
            pe_tx,
            ac_rx: _ac_rx,
            cmd_rx: _cmd_rx,
            ..
        } = driven_app();
        trigger_selection(&mut app, &pe_tx);
        assert!(app.accept_input(probe_id(1), text_input("A")));
        confirm(&mut app);

        assert!(!app.accept_failed(probe_id(0), generation(0), &GlossError::EngineNetwork));
        assert_eq!(app.machine.state(), AppState::Translating);

        assert!(app.accept_failed(probe_id(1), generation(1), &GlossError::EngineNetwork));
        assert_eq!(app.machine.state(), AppState::Error);
        assert!(app.machine.current_cancel().is_none());

        trigger_selection(&mut app, &pe_tx);
        assert_eq!(
            app.machine.state(),
            AppState::Error,
            "a probe never disturbs the visible failure card"
        );
        assert_eq!(app.machine.probe_id(), Some(probe_id(2)));
    }

    #[test]
    fn stale_input_ready_is_dropped_entirely() {
        let DrivenApp {
            mut app,
            pe_tx,
            ac_rx: _ac_rx,
            mut cmd_rx,
            ..
        } = driven_app();
        trigger_selection(&mut app, &pe_tx);
        assert!(!app.accept_input(probe_id(42), text_input("来自未来")));
        assert_eq!(
            app.machine.state(),
            AppState::Idle,
            "stale input must not move state"
        );
        assert!(
            cmd_rx.try_recv().is_err(),
            "stale input must not reach tokio"
        );
    }

    #[test]
    fn saved_config_applies_to_the_next_trigger() {
        let DrivenApp {
            mut app,
            config,
            pe_tx,
            ac_rx: _ac_rx,
            mut cmd_rx,
            ..
        } = driven_app();

        trigger_selection(&mut app, &pe_tx);
        assert!(app.accept_input(probe_id(1), text_input("A")));
        confirm(&mut app);
        let Command::RunTask { options, .. } = cmd_rx.try_recv().unwrap().payload else {
            panic!("expected a RunTask command, got another variant")
        };
        assert_eq!(options.target_lang, Some(Lang::Zh));
        assert_eq!(
            options.model.as_ref(),
            DEFAULT_MODEL,
            "the factory model freezes into the first task"
        );

        config
            .save(Config {
                target_lang: Lang::En,
                model: "deepseek-reasoner".into(),
                ..Default::default()
            })
            .expect("save should succeed");

        trigger_selection(&mut app, &pe_tx);
        assert!(app.accept_input(probe_id(2), text_input("B")));
        confirm(&mut app);
        let Command::RunTask { options, .. } = cmd_rx.try_recv().unwrap().payload else {
            panic!("expected a RunTask command, got another variant")
        };
        assert_eq!(options.target_lang, Some(Lang::En));
        assert_eq!(
            options.model.as_ref(),
            "deepseek-reasoner",
            "the saved model freezes into the next task"
        );
    }

    #[test]
    fn saved_config_does_not_leak_into_the_inflight_task() {
        let DrivenApp {
            mut app,
            config,
            pe_tx,
            ac_rx: _ac_rx,
            mut cmd_rx,
            ..
        } = driven_app();

        trigger_selection(&mut app, &pe_tx);
        config
            .save(Config {
                target_lang: Lang::En,
                ..Default::default()
            })
            .expect("save should succeed");
        assert!(app.accept_input(probe_id(1), text_input("A")));
        confirm(&mut app);

        let Command::RunTask { options, .. } = cmd_rx.try_recv().unwrap().payload else {
            panic!("expected a RunTask command, got another variant")
        };
        assert_eq!(
            options.target_lang,
            Some(Lang::Zh),
            "in-flight task must keep the snapshot taken at trigger"
        );

        trigger_selection(&mut app, &pe_tx);
        assert!(app.accept_input(probe_id(2), text_input("B")));
        confirm(&mut app);
        let Command::RunTask { options, .. } = cmd_rx.try_recv().unwrap().payload else {
            panic!("expected a RunTask command, got another variant")
        };
        assert_eq!(options.target_lang, Some(Lang::En));
    }

    #[test]
    fn probe_empty_selection_is_silently_dropped() {
        let DrivenApp {
            mut app,
            pe_tx,
            ac_rx: _ac_rx,
            cmd_rx: _cmd_rx,
            ..
        } = driven_app();
        trigger_selection(&mut app, &pe_tx);
        assert_eq!(
            app.machine.state(),
            AppState::Idle,
            "the probe never enters the state machine"
        );

        assert!(
            !app.accept_failed(
                probe_id(1),
                generation(1),
                &GlossError::SelectionUnavailable
            ),
            "a pure mis-drag must not pop the overlay for a failure card"
        );
        assert_eq!(app.machine.state(), AppState::Idle);
        assert!(
            app.machine.overlay_view().is_none(),
            "nothing was ever shown, nothing needs withdrawing"
        );
        assert!(app.machine.probe_id().is_none(), "the probe is consumed");
    }

    #[test]
    fn a_mis_slide_over_a_visible_session_preserves_it_entirely() {
        let DrivenApp {
            mut app,
            pe_tx,
            ac_rx: _ac_rx,
            mut cmd_rx,
            ..
        } = driven_app();
        trigger_selection(&mut app, &pe_tx);
        assert!(app.accept_input(probe_id(1), text_input("正常选区")));
        confirm(&mut app);
        let Command::RunTask { cancel: token, .. } = cmd_rx.try_recv().unwrap().payload else {
            panic!("expected a RunTask command, got another variant")
        };
        assert!(
            app.session.pending_reveal,
            "the commit flagged the reveal for drain_events"
        );
        app.session.pending_reveal = false;
        assert!(app.accept_chunk(generation(1), "流式正文".into()));
        let view_before = app.machine.overlay_view().cloned();
        let state_before = app.machine.state();

        trigger_selection(&mut app, &pe_tx);
        assert!(
            !token.is_cancelled(),
            "the probe must not cancel the stream"
        );
        assert!(
            !app.accept_failed(
                probe_id(2),
                generation(2),
                &GlossError::SelectionUnavailable
            ),
            "a mis-slide over a visible session shows nothing new"
        );
        assert_eq!(app.machine.state(), state_before);
        assert_eq!(app.machine.overlay_view(), view_before.as_ref());
        assert!(!app.session.pending_reveal, "nothing new to reveal");
        assert!(app.machine.probe_id().is_none());

        assert!(app.accept_chunk(generation(1), "、继续".into()));
        assert!(streaming_raw(&app).contains("继续"));
    }

    #[test]
    fn committing_the_probe_flags_the_reveal_for_the_same_frame() {
        let DrivenApp {
            mut app,
            pe_tx,
            ac_rx: _ac_rx,
            cmd_rx: _cmd_rx,
            ..
        } = driven_app();
        trigger_selection(&mut app, &pe_tx);
        assert!(!app.session.pending_reveal, "probing never reveals");

        assert!(app.accept_input(probe_id(1), text_input("内容到了")));
        assert!(
            app.session.pending_reveal,
            "the commit flags the reveal; drain_events consumes it the same frame"
        );
        assert_eq!(app.machine.state(), AppState::PendingConfirm);
    }

    #[test]
    fn a_cached_selection_skips_confirmation_and_lands_the_outcome() {
        let DrivenApp {
            mut app,
            pe_tx,
            ac_rx: _ac_rx,
            mut cmd_rx,
            ..
        } = driven_app();
        warm_cache(&mut app, &text_input("缓存命中词"), "缓存产物");

        trigger_selection(&mut app, &pe_tx);
        assert!(app.accept_input(probe_id(1), text_input("缓存命中词")));
        assert_eq!(
            app.machine.state(),
            AppState::Show,
            "a cache hit lands the outcome card, no pending stop in between"
        );
        assert_eq!(outcome_note(&app), "缓存产物");
        assert!(
            cmd_rx.try_recv().is_err(),
            "a cache hit never reaches channel 3: nothing leaves the process"
        );
        assert!(
            app.session.pending_reveal,
            "the settled outcome still pops the overlay in the same frame"
        );

        trigger_selection(&mut app, &pe_tx);
        assert!(app.accept_input(probe_id(2), text_input("未缓存过的词")));
        assert_eq!(
            app.machine.state(),
            AppState::PendingConfirm,
            "a cache miss keeps the confirmation gate"
        );
        confirm(&mut app);
        assert!(matches!(
            cmd_rx.try_recv().unwrap().payload,
            Command::RunTask { generation: 2, .. }
        ));
    }

    #[test]
    fn a_cached_pasteboard_image_skips_confirmation_too() {
        let DrivenApp {
            mut app,
            pe_tx,
            ac_rx: _ac_rx,
            mut cmd_rx,
            ..
        } = driven_app();
        let png = Arc::from(&b"png-bytes"[..]);
        warm_cache(
            &mut app,
            &TaskInput::Image {
                png: Arc::clone(&png),
            },
            "缓存解读",
        );

        pasteboard_probe(&mut app, &pe_tx);
        assert!(app.accept_input(probe_id(1), TaskInput::Image { png }));
        assert_eq!(app.machine.state(), AppState::Show);
        assert_eq!(outcome_note(&app), "缓存解读");
        assert!(
            cmd_rx.try_recv().is_err(),
            "a cached image never reaches channel 3 either"
        );
    }

    #[test]
    fn the_pending_card_cancel_path_sends_no_channel3_message() {
        let DrivenApp {
            mut app,
            pe_tx,
            ac_rx: _ac_rx,
            mut cmd_rx,
            ..
        } = driven_app();
        trigger_selection(&mut app, &pe_tx);
        assert!(app.accept_input(probe_id(1), text_input("待确认的选区")));
        assert!(app.session.pending_reveal);
        app.session.pending_reveal = false;

        app.dismiss_overlay("cancel button");
        assert_eq!(app.machine.state(), AppState::Idle);
        assert!(
            cmd_rx.try_recv().is_err(),
            "Esc/×/取消 all collapse the pending card: tokio never hears about it"
        );
        assert!(
            !app.accept_done(generation(1), plain_outcome("迟到的产物")),
            "a pending card holds no generation session to adopt late events"
        );
        confirm(&mut app);
        assert!(
            cmd_rx.try_recv().is_err(),
            "a stale confirmation after dismissal must not redispatch"
        );
    }

    #[test]
    fn suspicious_input_is_suppressed_and_shows_nothing() {
        let suspicious_text = format!("{{\"token\":\"sk-{}\"}}", "9f2b7c1d");
        let DrivenApp {
            mut app,
            pe_tx,
            ac_rx: _ac_rx,
            mut cmd_rx,
            ..
        } = driven_app();
        trigger_selection(&mut app, &pe_tx);

        assert!(
            !app.accept_input(probe_id(1), text_input(&suspicious_text)),
            "a refused fetch must not ask for the overlay"
        );
        assert!(
            cmd_rx.try_recv().is_err(),
            "nothing may reach tokio — there is no confirmation path to wait for"
        );
        assert_eq!(app.machine.state(), AppState::Idle);
        assert!(
            app.machine.overlay_view().is_none(),
            "no card, no question: the guard is not a dialog"
        );

        trigger_selection(&mut app, &pe_tx);
        assert!(app.accept_input(probe_id(2), text_input("普通的文本")));
        confirm(&mut app);
        assert!(matches!(
            cmd_rx.try_recv().unwrap().payload,
            Command::RunTask { generation: 2, .. }
        ));
    }

    #[test]
    fn pasteboard_commit_retains_the_image_and_flags_the_reveal() {
        let DrivenApp {
            mut app,
            pe_tx,
            ac_rx: _ac_rx,
            mut cmd_rx,
            ..
        } = driven_app();
        pasteboard_probe(&mut app, &pe_tx);

        assert!(
            app.accept_input(probe_id(1), image_input()),
            "the pasteboard product enters a task that needs the overlay"
        );
        assert_eq!(app.machine.state(), AppState::PendingConfirm);
        assert!(app.machine.attached_image().is_some());
        assert!(
            app.session.pending_reveal,
            "the commit flags the reveal; drain_events consumes it the same frame"
        );
        assert!(
            app.session
                .selection_anchor
                .is_none_or(|(generation, _)| generation != app.machine.generation().wire()),
            "no anchor matches a pasteboard generation: the reveal centers"
        );
        assert!(
            cmd_rx.try_recv().is_err(),
            "no channel 3 message before the confirmation click"
        );
        confirm(&mut app);
        assert!(matches!(
            cmd_rx.try_recv().unwrap().payload,
            Command::RunTask {
                generation: 1,
                input: TaskInput::Image { .. },
                ..
            }
        ));
        assert!(matches!(
            app.machine.overlay_view(),
            Some(OverlayView::Streaming { .. })
        ));
    }

    #[test]
    fn a_selection_after_a_settled_image_task_still_flags_the_reveal() {
        let DrivenApp {
            mut app,
            pe_tx,
            ac_rx: _ac_rx,
            mut cmd_rx,
            ..
        } = driven_app();
        let png = Arc::from(&b"png-bytes"[..]);
        warm_cache(
            &mut app,
            &TaskInput::Image {
                png: Arc::clone(&png),
            },
            "缓存解读",
        );

        pasteboard_probe(&mut app, &pe_tx);
        assert!(app.accept_input(probe_id(1), TaskInput::Image { png }));
        assert_eq!(
            app.machine.state(),
            AppState::Show,
            "the cached image settles straight to the outcome card"
        );
        app.session.pending_reveal = false;

        trigger_selection(&mut app, &pe_tx);
        assert!(app.accept_input(probe_id(2), text_input("划词")));
        assert_eq!(app.machine.state(), AppState::PendingConfirm);
        assert!(
            app.session.pending_reveal,
            "the next selection must still pop the overlay after an image task"
        );
        confirm(&mut app);
        assert!(matches!(
            cmd_rx.try_recv().unwrap().payload,
            Command::RunTask {
                generation: 2,
                input: TaskInput::Text { .. },
                ..
            }
        ));
    }

    #[test]
    fn a_pasteboard_product_without_a_matching_probe_is_dropped() {
        let DrivenApp {
            mut app,
            ac_rx: _ac_rx,
            mut cmd_rx,
            ..
        } = driven_app();

        assert!(
            !app.accept_input(probe_id(7), image_input()),
            "no outstanding probe: the product is stale"
        );
        assert_eq!(app.machine.state(), AppState::Idle);
        assert!(app.machine.attached_image().is_none());
        assert!(
            cmd_rx.try_recv().is_err(),
            "stale input must not reach tokio"
        );
    }

    #[test]
    fn pasteboard_oversized_failure_lands_in_the_error_card() {
        let DrivenApp {
            mut app,
            pe_tx,
            ac_rx: _ac_rx,
            cmd_rx: _cmd_rx,
            ..
        } = driven_app();
        pasteboard_probe(&mut app, &pe_tx);

        assert!(
            app.accept_failed(probe_id(1), generation(1), &GlossError::ImageTooLarge),
            "an oversized image must be observable: the failure card pops"
        );
        assert_eq!(app.machine.state(), AppState::Error);
        assert!(
            app.machine.overlay_view().is_some(),
            "the card carries the oversized-image wording via the i18n mapping"
        );
        assert!(app.machine.probe_id().is_none());
    }
}
