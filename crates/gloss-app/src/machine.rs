//! 任务状态机与浮层视图（函数式内核）：纯状态转移，不做输入输出（IO）。
//! 通道 2、3 由壳发送——去向分别是平台事件线程与后台运行时（tokio）；通道 1、4 由壳
//! 消费——来源分别是平台事件与回传事件；浮层显隐与日志亦在壳侧。三段式
//! “探测—确认—提交”：探测只领编号、冻结任务选项，不改状态也不取消在途任务；
//! 产物到达先落待确认卡（视图换待确认形态，代数提升、旧任务让位，但不取消
//! 令牌、不下发通道 3）——用户点确认后才走确认入口下发推理；确认前浮层里
//! 没有在途推理，取消零成本。缓存命中时没有要发送的东西，把关没有对象：
//! 壳在提交后查任务缓存，命中即把待确认卡直接定格为产物卡，整段跳过确认
//! （通道 3 依旧零流量）。代数只在提交路径赋值，回传按它过滤陈旧。
//! 敏感闸门两处：场景闸门在触发决策（触发前），内容闸门在提交的文本分支
//! （待确认卡出现之前，命中保留当前显示，图像没有可扫描文本故不设闸门）
//! ——确认不是闸门的放行出口。

mod policy;
mod types;

use std::sync::Arc;

use tokio_util::sync::CancellationToken;

use gloss_core::config::Config;
use gloss_core::engine::RepairPhase;
use gloss_core::guard::{self, SceneFacts};
use gloss_core::model::GlossError;
use gloss_core::model::Locale;
use gloss_core::task::{TaskInput, TaskKind, TaskOptions, TaskOutcome};

use crate::channel::AcquireCommand;
use policy::{error_action, source_text, streaming_view, trigger_decision_for};
use types::{PendingOptions, ProbeTask};

pub use policy::{TriggerDecision, trigger_decision};
pub(crate) use policy::{event_kind, should_reveal, task_options};
pub use types::{
    AppState, ErrorAction, FailureCause, FailureOutcome, Generation, InputOutcome, OverlayView,
    ProbeId, ProbeSource, RunRequest,
};

#[derive(Debug)]
pub struct TaskStateMachine {
    next_id: u64,
    generation: Generation,
    probe: Option<ProbeTask>,
    current_cancel: Option<CancellationToken>,
    active_request: Option<(TaskInput, TaskOptions)>,
    attached_image: Option<Arc<[u8]>>,
    overlay_view: Option<OverlayView>,
}

impl Default for TaskStateMachine {
    fn default() -> Self {
        Self {
            next_id: 0,
            generation: Generation::first(),
            probe: None,
            current_cancel: None,
            active_request: None,
            attached_image: None,
            overlay_view: None,
        }
    }
}

struct StreamingFields<'a> {
    raw: &'a mut String,
    classified: &'a mut Option<TaskKind>,
    repairing: &'a mut Option<RepairPhase>,
}

impl TaskStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn generation(&self) -> Generation {
        self.generation
    }

    pub fn probe_id(&self) -> Option<ProbeId> {
        self.probe.as_ref().map(|probe| probe.id)
    }

    pub fn state(&self) -> AppState {
        match &self.overlay_view {
            None => AppState::Idle,
            Some(OverlayView::Pending { .. }) => AppState::PendingConfirm,
            Some(OverlayView::Streaming { .. }) => AppState::Translating,
            Some(OverlayView::Outcome { .. }) => AppState::Show,
            Some(OverlayView::Failed { .. }) => AppState::Error,
        }
    }

    pub fn overlay_view(&self) -> Option<&OverlayView> {
        self.overlay_view.as_ref()
    }

    pub fn attached_image(&self) -> Option<&Arc<[u8]>> {
        self.attached_image.as_ref()
    }

    #[cfg(test)]
    pub fn current_cancel(&self) -> Option<&CancellationToken> {
        self.current_cancel.as_ref()
    }

    pub fn begin_probe(
        &mut self,
        source: ProbeSource,
        config: &Config,
        system_locale: Locale,
        scene: &SceneFacts,
    ) -> Option<AcquireCommand> {
        match trigger_decision_for(source, scene) {
            TriggerDecision::Acquire => {}
            TriggerDecision::Blocked(_)
            | TriggerDecision::SelfSuppressed
            | TriggerDecision::Unwired => return None,
        }
        let id = ProbeId::mint(self.next_id + 1);
        self.next_id += 1;
        self.probe = Some(ProbeTask {
            id,
            pending: PendingOptions(task_options(config, system_locale)),
            source,
        });
        Some(match source {
            ProbeSource::Selection => AcquireCommand::AcquireText {
                generation: id.wire(),
            },
            ProbeSource::PasteboardImage => AcquireCommand::AcquireClipboardImage {
                generation: id.wire(),
            },
        })
    }

    pub fn commit_probe(&mut self, probe_id: ProbeId, input: TaskInput) -> InputOutcome {
        let source = match self.probe.as_ref() {
            Some(probe) if probe.id == probe_id => probe.source,
            _ => return InputOutcome::Ignored,
        };
        let attached = match (&input, source) {
            (TaskInput::Text { text }, ProbeSource::Selection) => {
                if let Some(reason) = guard::detect_sensitive(text) {
                    self.probe = None;
                    return InputOutcome::Blocked(reason);
                }
                None
            }
            (TaskInput::Image { png, .. }, ProbeSource::PasteboardImage) => Some(Arc::clone(png)),
            _ => return InputOutcome::Ignored,
        };
        let Some(ProbeTask {
            id,
            pending: PendingOptions(options),
            ..
        }) = self.probe.take()
        else {
            return InputOutcome::Ignored;
        };
        if let Some(cancel) = self.current_cancel.take() {
            cancel.cancel();
        }
        self.active_request = None;
        self.generation = id.promote();
        self.attached_image = attached;
        self.overlay_view = Some(OverlayView::Pending { input, options });
        InputOutcome::Pending
    }

    pub fn commit_probe_failed(&mut self, probe_id: ProbeId, error: &GlossError) -> FailureOutcome {
        let source = match self.probe.as_ref() {
            Some(probe) if probe.id == probe_id => probe.source,
            _ => return FailureOutcome::Ignored,
        };
        self.probe = None;
        let silent = match source {
            ProbeSource::Selection => matches!(
                error,
                GlossError::SelectionUnavailable | GlossError::SelectionEmpty
            ),
            ProbeSource::PasteboardImage => false,
        };
        if silent {
            return FailureOutcome::SilentlyDropped;
        }
        self.land_error(error);
        FailureOutcome::Shown
    }

    pub fn drop_probe(&mut self) {
        self.probe = None;
    }

    fn land_error(&mut self, error: &GlossError) {
        if let Some(cancel) = self.current_cancel.take() {
            cancel.cancel();
        }
        let mut action = error_action(error);
        if action == Some(ErrorAction::Retry) {
            if self.active_request.is_none() {
                action = None;
            }
        } else {
            self.active_request = None;
        }
        self.overlay_view = Some(OverlayView::Failed {
            cause: FailureCause::Task(error.clone()),
            action,
        });
    }

    fn update_streaming<R>(
        &mut self,
        generation: Generation,
        apply: impl FnOnce(StreamingFields<'_>) -> R,
    ) -> Option<R> {
        if generation != self.generation {
            return None;
        }
        match &mut self.overlay_view {
            Some(OverlayView::Streaming {
                raw,
                classified,
                repairing,
                ..
            }) => Some(apply(StreamingFields {
                raw,
                classified,
                repairing,
            })),
            _ => None,
        }
    }

    pub fn accept_chunk(&mut self, generation: Generation, delta: String) -> bool {
        self.update_streaming(generation, |view| view.raw.push_str(&delta))
            .is_some()
    }

    pub fn accept_done(&mut self, generation: Generation, outcome: TaskOutcome) -> bool {
        if generation != self.generation {
            return false;
        }
        let source = match &mut self.overlay_view {
            Some(OverlayView::Streaming { source, .. }) => std::mem::take(source),
            _ => return false,
        };
        self.current_cancel = None;
        if !outcome.degraded {
            self.active_request = None;
        }
        self.overlay_view = Some(OverlayView::Outcome { source, outcome });
        true
    }

    pub fn accept_classified(&mut self, generation: Generation, kind: TaskKind) -> bool {
        self.update_streaming(generation, |view| *view.classified = Some(kind))
            .is_some()
    }

    pub fn accept_repairing(&mut self, generation: Generation) -> bool {
        self.update_streaming(generation, |view| {
            view.raw.clear();
            *view.repairing = Some(RepairPhase::Task);
        })
        .is_some()
    }

    pub fn accept_language_repairing(&mut self, generation: Generation) -> bool {
        self.update_streaming(generation, |view| {
            *view.repairing = Some(RepairPhase::Language);
        })
        .is_some()
    }

    pub fn accept_failed(&mut self, generation: Generation, error: &GlossError) -> FailureOutcome {
        if generation != self.generation || self.state() != AppState::Translating {
            return FailureOutcome::Ignored;
        }
        self.current_cancel = None;
        self.land_error(error);
        FailureOutcome::Shown
    }

    pub fn retry(&mut self) -> Option<RunRequest> {
        let retryable = matches!(
            self.overlay_view,
            Some(OverlayView::Failed { .. })
                | Some(OverlayView::Outcome {
                    outcome: TaskOutcome { degraded: true, .. },
                    ..
                })
        );
        if !retryable {
            return None;
        }
        let (input, options) = self.active_request.take()?;
        Some(self.begin_run(input, options))
    }

    pub fn confirm_pending(&mut self) -> Option<RunRequest> {
        if !matches!(self.overlay_view, Some(OverlayView::Pending { .. })) {
            return None;
        }
        let Some(OverlayView::Pending { input, options }) = self.overlay_view.take() else {
            return None;
        };
        Some(self.begin_run(input, options))
    }

    pub fn settle_cached(&mut self, outcome: TaskOutcome) -> bool {
        if !matches!(self.overlay_view, Some(OverlayView::Pending { .. })) {
            return false;
        }
        let Some(OverlayView::Pending { input, options }) = self.overlay_view.take() else {
            return false;
        };
        let source = source_text(&input);
        if outcome.degraded {
            self.active_request = Some((input, options));
        }
        self.overlay_view = Some(OverlayView::Outcome { source, outcome });
        true
    }

    fn begin_run(&mut self, input: TaskInput, options: TaskOptions) -> RunRequest {
        let cancel = CancellationToken::new();
        self.current_cancel = Some(cancel.clone());
        self.overlay_view = Some(streaming_view(&input));
        self.active_request = Some((input.clone(), options.clone()));
        RunRequest {
            generation: self.generation,
            input,
            options,
            cancel,
        }
    }

    pub fn hide_overlay(&mut self) {
        if let Some(cancel) = self.current_cancel.take() {
            cancel.cancel();
        }
        self.active_request = None;
        self.probe = None;
        self.attached_image = None;
        self.overlay_view = None;
    }

    pub fn fail_transport(&mut self, generation: Generation) {
        if generation != self.generation || self.state() != AppState::Translating {
            return;
        }
        self.current_cancel = None;
        self.active_request = None;
        self.overlay_view = Some(OverlayView::Failed {
            cause: FailureCause::TransportChannel,
            action: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use crate::channel::PlatformEvent;

    use gloss_core::config::Language;
    use gloss_core::guard::{FrontApp, SceneFacts, SensitiveKind, TriggerBlock};
    use gloss_core::model::{GlossError, Lang, ScreenPoint};
    use gloss_core::task::OutcomeStructured;

    use super::*;

    fn selection_gesture() -> PlatformEvent {
        PlatformEvent::SelectionGesture {
            pos: ScreenPoint::new(0, 0),
        }
    }

    fn plain_outcome(note: &str) -> TaskOutcome {
        TaskOutcome {
            kind: TaskKind::TranslateWord,
            note: note.into(),
            structured: OutcomeStructured::Plain {
                examples: Vec::new(),
            },
            degraded: false,
            lang_violations: Vec::new(),
        }
    }

    fn degraded_outcome() -> TaskOutcome {
        TaskOutcome {
            kind: TaskKind::ExplainCode,
            note: String::new(),
            structured: OutcomeStructured::Code {
                examples: Vec::new(),
                code_language: None,
            },
            degraded: true,
            lang_violations: Vec::new(),
        }
    }

    fn text_input(text: &str) -> TaskInput {
        TaskInput::Text { text: text.into() }
    }

    fn suspicious_text() -> String {
        format!("key sk-{}", "aB3".repeat(8))
    }

    fn generation(wire: u64) -> Generation {
        Generation::from_wire(wire)
    }

    fn probe_id(wire: u64) -> ProbeId {
        ProbeId::from_wire(wire)
    }

    fn probe(machine: &mut TaskStateMachine, config: &Config) -> ProbeId {
        probe_using(machine, config, Locale::Zh)
    }

    fn probe_using(
        machine: &mut TaskStateMachine,
        config: &Config,
        system_locale: Locale,
    ) -> ProbeId {
        let command = machine
            .begin_probe(
                ProbeSource::Selection,
                config,
                system_locale,
                &SceneFacts::default(),
            )
            .expect("the selection source must probe");
        let AcquireCommand::AcquireText { generation } = command else {
            panic!("acquire text expected");
        };
        probe_id(generation)
    }

    fn pasteboard_probe(machine: &mut TaskStateMachine, config: &Config) -> ProbeId {
        let command = machine
            .begin_probe(
                ProbeSource::PasteboardImage,
                config,
                Locale::Zh,
                &SceneFacts::default(),
            )
            .expect("the pasteboard source must probe");
        let AcquireCommand::AcquireClipboardImage { generation } = command else {
            panic!("acquire clipboard image expected");
        };
        probe_id(generation)
    }

    fn image_input(png: &[u8]) -> TaskInput {
        TaskInput::Image {
            png: Arc::from(png),
        }
    }

    fn committed(outcome: InputOutcome) {
        assert!(
            matches!(outcome, InputOutcome::Pending),
            "expected a pending confirmation card, got {outcome:?}"
        );
    }

    fn confirmed(machine: &mut TaskStateMachine) -> RunRequest {
        machine
            .confirm_pending()
            .expect("the pending card must confirm into a dispatch")
    }

    fn commit_confirmed(
        machine: &mut TaskStateMachine,
        probe_id: ProbeId,
        input: TaskInput,
    ) -> RunRequest {
        committed(machine.commit_probe(probe_id, input));
        confirmed(machine)
    }

    fn blocked_by_app() -> SceneFacts {
        SceneFacts {
            secure_input: false,
            front_app: Some(FrontApp {
                bundle_id: Some("com.1password.1password".into()),
                name: None,
                is_self: false,
            }),
        }
    }

    fn frontmost_is_self() -> SceneFacts {
        SceneFacts {
            secure_input: false,
            front_app: Some(FrontApp {
                bundle_id: Some("com.example.gloss".into()),
                name: None,
                is_self: true,
            }),
        }
    }

    #[test]
    fn selection_probe_takes_an_id_without_touching_the_generation() {
        let mut machine = TaskStateMachine::new();
        let probed = probe(&mut machine, &Config::default());
        assert_eq!(
            probed.wire(),
            1,
            "the selection probe takes the first id from the counter"
        );
        assert_eq!(
            machine.generation(),
            generation(0),
            "a probe takes a probe id, not a generation: the visible session is untouched"
        );
        assert_eq!(
            machine.probe_id(),
            Some(probe_id(1)),
            "the outstanding probe parks until its product arrives"
        );
    }

    #[test]
    fn trigger_decision_separates_blocked_and_unwired_events() {
        let open = SceneFacts::default();
        assert_eq!(
            trigger_decision(&selection_gesture(), &open),
            TriggerDecision::Acquire,
            "a selection carries no explicit intent: the kind is the LLM layer's call"
        );
        assert_eq!(
            trigger_decision(&PlatformEvent::PasteboardImageObserved, &open),
            TriggerDecision::Acquire,
            "a pasteboard image is an explicit image-explain intent"
        );
        assert_eq!(
            trigger_decision(&PlatformEvent::PasteboardImageObserved, &blocked_by_app()),
            TriggerDecision::Blocked(TriggerBlock::BlockedApp("com.1password.1password")),
            "a pasteboard observation in a sensitive app is blocked by the scene gate alone"
        );
        assert_eq!(
            trigger_decision(
                &PlatformEvent::PasteboardImageObserved,
                &frontmost_is_self()
            ),
            TriggerDecision::Acquire,
            "the clipboard watch has no self-frontmost mistouch surface"
        );
        assert_eq!(
            trigger_decision(&PlatformEvent::OpenSettingsRequested, &blocked_by_app()),
            TriggerDecision::Unwired,
            "settings is an entry point, never a gated trigger"
        );
        assert_eq!(
            trigger_decision(&PlatformEvent::AccessibilityGranted, &open),
            TriggerDecision::Unwired,
            "the grant event is handled in the drain, never a gated trigger"
        );
        assert_eq!(
            trigger_decision(&selection_gesture(), &open),
            TriggerDecision::Acquire
        );
        assert_eq!(
            trigger_decision(&selection_gesture(), &blocked_by_app()),
            TriggerDecision::Blocked(TriggerBlock::BlockedApp("com.1password.1password")),
            "a selection in a sensitive app is blocked"
        );
    }

    #[test]
    fn scene_gate_stops_the_probe_before_acquisition() {
        let mut machine = TaskStateMachine::new();
        let secure = SceneFacts {
            secure_input: true,
            front_app: Some(FrontApp {
                bundle_id: Some("com.example.editor".into()),
                name: None,
                is_self: false,
            }),
        };
        assert!(
            begin_probe_on(&mut machine, &secure),
            "a focused password field stops the probe"
        );
        assert!(
            begin_probe_on(&mut machine, &blocked_by_app()),
            "a listed frontmost app stops the probe"
        );
        assert_eq!(
            machine.probe_id(),
            None,
            "a suppressed probe takes no probe id"
        );
        assert_eq!(
            machine.state(),
            AppState::Idle,
            "no overlay, no failure card"
        );

        assert_eq!(
            probe(&mut machine, &Config::default()).wire(),
            1,
            "the same gesture probes once the scene clears"
        );
        assert_eq!(
            machine.generation(),
            generation(0),
            "the probe itself still leaves the generation alone"
        );
    }

    #[test]
    fn probe_in_the_self_frontmost_scene_is_suppressed_without_an_id() {
        assert_eq!(
            trigger_decision(&selection_gesture(), &frontmost_is_self()),
            TriggerDecision::SelfSuppressed,
            "a drag over gloss's own window is anti-mistouch territory, not a trigger"
        );

        let mut machine = TaskStateMachine::new();
        assert!(
            machine
                .begin_probe(
                    ProbeSource::Selection,
                    &Config::default(),
                    Locale::Zh,
                    &frontmost_is_self()
                )
                .is_none(),
            "the suppressed gesture acquires nothing"
        );
        assert_eq!(machine.probe_id(), None);
        assert_eq!(machine.state(), AppState::Idle);
        assert!(machine.overlay_view().is_none());
    }

    #[test]
    fn selection_options_pair_with_one_snapshot_including_the_model() {
        let mut machine = TaskStateMachine::new();
        let config = Config {
            target_lang: Lang::En,
            model: "frozen-model".into(),
            ..Default::default()
        };

        let probed = probe(&mut machine, &config);
        assert_eq!(
            probed.wire(),
            1,
            "the gesture dispatches no kind; the LLM layer classifies"
        );

        let request = commit_confirmed(&mut machine, probe_id(1), text_input("fn main() {}"));
        assert_eq!(
            request.options.model.as_ref(),
            "frozen-model",
            "the model freezes from the probe-time snapshot"
        );
        assert_eq!(
            request.options.target_lang,
            Some(Lang::En),
            "target language still freezes from the probe-time snapshot"
        );
    }

    #[test]
    fn prompt_locale_follows_config_language_and_the_system() {
        let mut explicit = TaskStateMachine::new();
        let chosen = Config {
            language: Language::En,
            ..Default::default()
        };
        assert_eq!(probe(&mut explicit, &chosen).wire(), 1);
        let request = commit_confirmed(&mut explicit, probe_id(1), text_input("hello"));
        assert_eq!(
            request.options.prompt_locale,
            Some(Locale::En),
            "an explicit choice ignores the injected system language"
        );

        let mut following = TaskStateMachine::new();
        let factory = Config::default();
        assert_eq!(factory.language, Language::System);
        assert_eq!(probe_using(&mut following, &factory, Locale::En).wire(), 1);
        let request = commit_confirmed(&mut following, probe_id(1), text_input("hello"));
        assert_eq!(
            request.options.prompt_locale,
            Some(Locale::En),
            "follow-the-system takes the injected system language"
        );
    }

    #[test]
    fn options_freeze_at_probe_time() {
        let mut machine = TaskStateMachine::new();
        let before = Config {
            target_lang: Lang::En,
            model: "before-model".into(),
            language: Language::En,
            ..Default::default()
        };
        let after = Config {
            target_lang: Lang::Zh,
            model: "after-model".into(),
            language: Language::Zh,
            ..Default::default()
        };

        assert_eq!(probe(&mut machine, &before).wire(), 1);
        let request = commit_confirmed(&mut machine, probe_id(1), text_input("hello"));
        assert_eq!(
            request.options.target_lang,
            Some(Lang::En),
            "in-flight task must keep the snapshot taken at probe time"
        );
        assert_eq!(
            request.options.model.as_ref(),
            "before-model",
            "the model is frozen with the rest of the options"
        );
        assert_eq!(
            request.options.prompt_locale,
            Some(Locale::En),
            "the prompt locale is frozen with the rest of the options"
        );
        assert_eq!(probe(&mut machine, &after).wire(), 2);
        let request = commit_confirmed(&mut machine, probe_id(2), text_input("world"));
        assert_eq!(request.options.target_lang, Some(Lang::Zh));
        assert_eq!(request.options.model.as_ref(), "after-model");
        assert_eq!(request.options.prompt_locale, Some(Locale::Zh));
    }

    #[test]
    fn commit_lands_the_pending_card_and_confirm_dispatches_the_task() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);

        committed(machine.commit_probe(probe_id(1), text_input("hello")));
        assert_eq!(
            machine.generation(),
            generation(1),
            "the probe id is promoted"
        );
        assert_eq!(machine.state(), AppState::PendingConfirm);
        assert!(
            machine.current_cancel().is_none(),
            "the pending stage holds no in-flight task: no token, no channel 3"
        );
        assert!(machine.probe_id().is_none(), "the probe is consumed");
        assert!(matches!(
            machine.overlay_view(),
            Some(OverlayView::Pending {
                input: TaskInput::Text { text },
                ..
            }) if text == "hello"
        ));

        let request = confirmed(&mut machine);
        assert_eq!(request.generation, generation(1));
        assert_eq!(machine.state(), AppState::Translating);
        assert!(machine.current_cancel().is_some());
        assert!(matches!(
            machine.overlay_view(),
            Some(OverlayView::Streaming { source, .. }) if source == "hello"
        ));

        assert!(
            machine.confirm_pending().is_none(),
            "a consumed pending card accepts no duplicate confirmation"
        );
        assert_eq!(
            machine.generation(),
            generation(1),
            "confirmation never bumps the generation"
        );
    }

    #[test]
    fn confirm_pending_carries_the_frozen_options_snapshot() {
        let mut machine = TaskStateMachine::new();
        let config = Config {
            target_lang: Lang::En,
            model: "frozen-model".into(),
            ..Default::default()
        };
        assert_eq!(probe(&mut machine, &config).wire(), 1);
        committed(machine.commit_probe(probe_id(1), text_input("hello")));

        let request = confirmed(&mut machine);
        assert_eq!(
            request.options.model.as_ref(),
            "frozen-model",
            "the model freezes from the probe-time snapshot across the confirmation"
        );
        assert_eq!(
            request.options.target_lang,
            Some(Lang::En),
            "target language still freezes from the probe-time snapshot"
        );
    }

    #[test]
    fn confirm_pending_is_refused_outside_the_pending_card() {
        let mut machine = TaskStateMachine::new();
        assert!(
            machine.confirm_pending().is_none(),
            "no card, no confirmation"
        );

        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        commit_confirmed(&mut machine, probe_id(1), text_input("hello"));
        assert!(
            machine.confirm_pending().is_none(),
            "a streaming session has nothing to confirm"
        );
        assert!(machine.accept_done(generation(1), plain_outcome("产物")));
        assert!(
            machine.confirm_pending().is_none(),
            "a settled outcome card has nothing to confirm"
        );
        assert_eq!(
            machine.accept_failed(generation(1), &GlossError::EngineNetwork),
            FailureOutcome::Ignored,
            "the outcome already settled this generation"
        );
        machine.hide_overlay();
    }

    #[test]
    fn hide_drops_the_pending_card_without_a_token_to_cancel() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        committed(machine.commit_probe(probe_id(1), text_input("hello")));
        machine.hide_overlay();
        assert_eq!(machine.state(), AppState::Idle);
        assert!(machine.overlay_view().is_none());
        assert!(
            machine.confirm_pending().is_none(),
            "a dismissed pending card must not resurrect into a dispatch"
        );
    }

    #[test]
    fn a_new_commit_supersedes_the_pending_card_and_confirm_acts_on_the_current_card() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        committed(machine.commit_probe(probe_id(1), text_input("旧待确认")));

        assert_eq!(probe(&mut machine, &Config::default()).wire(), 2);
        committed(machine.commit_probe(probe_id(2), text_input("新待确认")));
        let request = confirmed(&mut machine);
        assert!(
            matches!(
                request.input,
                TaskInput::Text { ref text } if text == "新待确认"
            ),
            "the confirmation dispatches only the card that is on screen"
        );
        assert_eq!(request.generation, generation(2));
        assert!(
            machine.confirm_pending().is_none(),
            "a consumed pending card must not confirm twice"
        );
    }

    #[test]
    fn a_cache_hit_settles_the_pending_card_straight_to_the_outcome() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        committed(machine.commit_probe(probe_id(1), text_input("hello")));

        assert!(machine.settle_cached(plain_outcome("缓存产物")));
        assert_eq!(
            machine.state(),
            AppState::Show,
            "a cache hit lands the outcome card, skipping the confirmation stop"
        );
        assert!(
            matches!(
                machine.overlay_view(),
                Some(OverlayView::Outcome { source, outcome })
                    if source == "hello" && outcome.note == "缓存产物"
            ),
            "the settled card carries the source text and the cached outcome"
        );
        assert!(
            machine.current_cancel().is_none(),
            "a cache settle dispatches nothing: no token, no channel 3"
        );
        assert!(
            machine.retry().is_none(),
            "a normal cached outcome has no retry exit"
        );
        assert_eq!(
            machine.generation(),
            generation(1),
            "settling never moves the generation"
        );
        assert!(
            !machine.settle_cached(plain_outcome("迟到的缓存产物")),
            "a settled card is no longer a pending card"
        );
    }

    #[test]
    fn a_cached_degraded_hit_keeps_the_request_copy_for_retry() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        committed(machine.commit_probe(probe_id(1), text_input("hello")));

        assert!(machine.settle_cached(degraded_outcome()));
        assert_eq!(machine.state(), AppState::Show);
        let retried = machine
            .retry()
            .expect("a degraded cached outcome keeps the request copy");
        assert!(
            matches!(
                retried.input,
                TaskInput::Text { ref text } if text == "hello"
            ),
            "the retry resends the very input the cache settled"
        );
        assert_eq!(
            machine.state(),
            AppState::Translating,
            "the retry walks the ordinary dispatch path"
        );
    }

    #[test]
    fn cached_settle_only_accepts_the_pending_card() {
        let mut machine = TaskStateMachine::new();
        assert!(
            !machine.settle_cached(plain_outcome("空机")),
            "no card, no settle"
        );

        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        commit_confirmed(&mut machine, probe_id(1), text_input("hello"));
        assert!(
            !machine.settle_cached(plain_outcome("流式中")),
            "a streaming session has nothing to settle"
        );
        assert!(machine.accept_done(generation(1), plain_outcome("产物")));
        assert!(
            !machine.settle_cached(plain_outcome("已定格")),
            "an outcome card is not a pending card either"
        );
    }

    #[test]
    fn a_cached_pasteboard_hit_settles_with_the_image_retained() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(pasteboard_probe(&mut machine, &Config::default()).wire(), 1);
        let png: Arc<[u8]> = Arc::from(&b"png-bytes"[..]);
        committed(machine.commit_probe(
            probe_id(1),
            TaskInput::Image {
                png: Arc::clone(&png),
            },
        ));

        assert!(machine.settle_cached(plain_outcome("缓存解读")));
        assert_eq!(machine.state(), AppState::Show);
        assert!(
            matches!(
                machine.overlay_view(),
                Some(OverlayView::Outcome { source, .. }) if source.is_empty()
            ),
            "the image itself is the 经: the settled source stays empty"
        );
        assert!(
            machine
                .attached_image()
                .is_some_and(|attached| Arc::ptr_eq(attached, &png)),
            "the image survives the settle for the outcome card's 经 slot"
        );
    }

    #[test]
    fn commit_probe_promotes_the_generation_and_supersedes_the_previous_session() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);

        let request = commit_confirmed(&mut machine, probe_id(1), text_input("hello"));
        assert_eq!(request.generation, generation(1));
        assert_eq!(
            machine.generation(),
            generation(1),
            "the probe id is promoted"
        );
        assert_eq!(machine.state(), AppState::Translating);
        assert!(machine.current_cancel().is_some());
        assert!(machine.probe_id().is_none(), "the probe is consumed");

        let old_cancel = request.cancel;
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 2);
        assert_eq!(machine.state(), AppState::Translating, "探测不动当前会话");
        committed(machine.commit_probe(probe_id(2), text_input("world")));
        assert_eq!(machine.generation(), generation(2));
        assert_eq!(machine.state(), AppState::PendingConfirm, "提交落待确认卡");
        assert!(
            old_cancel.is_cancelled(),
            "commit must cancel the superseded in-flight task"
        );
        assert!(matches!(
            machine.overlay_view(),
            Some(OverlayView::Pending {
                input: TaskInput::Text { text },
                ..
            }) if text == "world"
        ));

        assert!(
            matches!(
                machine.commit_probe(probe_id(2), text_input("again")),
                InputOutcome::Ignored
            ),
            "a consumed probe accepts no duplicate commit"
        );
    }

    #[test]
    fn a_probe_leaves_a_visible_session_completely_untouched() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        let request = commit_confirmed(&mut machine, probe_id(1), text_input("hello"));
        machine.accept_chunk(generation(1), "已到达的正文".into());
        let view_before = machine.overlay_view().cloned();
        let state_before = machine.state();
        let cancel_before = request.cancel.clone();

        assert_eq!(probe(&mut machine, &Config::default()).wire(), 2);
        assert_eq!(machine.state(), state_before);
        assert_eq!(machine.overlay_view(), view_before.as_ref());
        assert!(machine.current_cancel().is_some());
        assert!(
            !cancel_before.is_cancelled(),
            "probing must not cancel the visible session's task"
        );

        let outcome = machine.commit_probe_failed(probe_id(2), &GlossError::SelectionEmpty);
        assert_eq!(outcome, FailureOutcome::SilentlyDropped);
        assert_eq!(machine.state(), state_before, "误滑连状态都不碰");
        assert_eq!(machine.overlay_view(), view_before.as_ref());
        assert!(!cancel_before.is_cancelled());
    }

    #[test]
    fn image_input_for_text_kind_is_rejected() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        assert!(matches!(
            machine.commit_probe(
                probe_id(1),
                TaskInput::Image {
                    png: Arc::from(&b"png"[..])
                }
            ),
            InputOutcome::Ignored
        ));
    }

    #[test]
    fn classified_kind_updates_the_streaming_chip_only_once_current() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        commit_confirmed(&mut machine, probe_id(1), text_input("hello"));

        assert!(
            !machine.accept_classified(generation(0), TaskKind::TranslateWord),
            "a stale classification must be dropped"
        );
        assert!(machine.accept_classified(generation(1), TaskKind::TranslateWord));
        assert!(matches!(
            machine.overlay_view(),
            Some(OverlayView::Streaming {
                classified: Some(TaskKind::TranslateWord),
                ..
            })
        ));

        machine.accept_done(generation(1), plain_outcome("产物"));
        assert!(
            !machine.accept_classified(generation(1), TaskKind::ExplainCode),
            "a late classification must not touch a settled outcome card"
        );
    }

    #[test]
    fn the_streaming_view_waits_unclassified_until_the_llm_layer_reports() {
        let mut machine = TaskStateMachine::new();
        let probe_id = probe(&mut machine, &Config::default());
        commit_confirmed(
            &mut machine,
            probe_id,
            TaskInput::Text {
                text: "hello".into(),
            },
        );
        assert!(
            matches!(
                machine.overlay_view(),
                Some(OverlayView::Streaming {
                    classified: None,
                    ..
                })
            ),
            "the streaming view stays unclassified until the LLM layer reports"
        );
    }

    #[test]
    fn the_repair_marker_clears_the_stream_and_refuses_stale_rounds() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        commit_confirmed(&mut machine, probe_id(1), text_input("hello"));
        machine.accept_chunk(generation(1), "上一轮的违约正文".into());

        assert!(
            !machine.accept_repairing(generation(0)),
            "a stale repair marker must be dropped"
        );
        assert!(matches!(
            machine.overlay_view(),
            Some(OverlayView::Streaming {
                raw,
                repairing: None,
                ..
            }) if raw == "上一轮的违约正文"
        ));

        assert!(machine.accept_repairing(generation(1)));
        assert!(
            matches!(
                machine.overlay_view(),
                Some(OverlayView::Streaming {
                    raw,
                    repairing: Some(RepairPhase::Task),
                    ..
                }) if raw.is_empty()
            ),
            "the violated accumulation is cleared when the repair round starts"
        );

        machine.accept_chunk(generation(1), "新一轮的正文".into());
        assert!(
            matches!(
                machine.overlay_view(),
                Some(OverlayView::Streaming {
                    repairing: Some(RepairPhase::Task),
                    ..
                })
            ),
            "chunks of the repair round keep the repairing footer on"
        );

        machine.accept_done(generation(1), plain_outcome("产物"));
        assert!(
            !machine.accept_repairing(generation(1)),
            "a settled outcome card must not be cleared by a late repair marker"
        );

        assert_eq!(probe(&mut machine, &Config::default()).wire(), 2);
        commit_confirmed(&mut machine, probe_id(2), text_input("新任务"));
        assert!(
            machine.accept_repairing(generation(2)),
            "a fresh session accepts its own repair markers"
        );
    }

    #[test]
    fn the_language_repair_marker_keeps_the_stream_and_refuses_stale_rounds() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        commit_confirmed(&mut machine, probe_id(1), text_input("hello"));
        machine.accept_chunk(generation(1), "已交付的上一条回复".into());

        assert!(
            !machine.accept_language_repairing(generation(0)),
            "a stale language repair marker must be dropped"
        );
        assert!(matches!(
            machine.overlay_view(),
            Some(OverlayView::Streaming {
                raw,
                repairing: None,
                ..
            }) if raw == "已交付的上一条回复"
        ));

        assert!(
            machine.accept_language_repairing(generation(1)),
            "the dark run marker lands on the current generation"
        );
        assert!(
            matches!(
                machine.overlay_view(),
                Some(OverlayView::Streaming {
                    raw,
                    repairing: Some(RepairPhase::Language),
                    ..
                }) if raw == "已交付的上一条回复"
            ),
            "the dark run keeps the delivered reply on screen, only the footer flips"
        );

        machine.accept_done(generation(1), plain_outcome("验收通过的产物"));
        assert!(
            !machine.accept_language_repairing(generation(1)),
            "a settled outcome card must not be flipped by a late dark run marker"
        );

        assert_eq!(probe(&mut machine, &Config::default()).wire(), 2);
        commit_confirmed(&mut machine, probe_id(2), text_input("新任务"));
        assert!(
            machine.accept_language_repairing(generation(2)),
            "a fresh session accepts its own dark run markers"
        );
    }

    #[test]
    fn a_degraded_done_keeps_the_request_and_retry_redispatches_it() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        let original = commit_confirmed(&mut machine, probe_id(1), text_input("hello"));
        machine.accept_chunk(generation(1), "{\"note\":".into());
        assert!(machine.accept_done(generation(1), degraded_outcome()));
        assert_eq!(machine.state(), AppState::Show);
        assert!(
            machine.current_cancel().is_none(),
            "a settled task drops its token: Some must imply Translating"
        );
        assert!(
            matches!(
                machine.overlay_view(),
                Some(OverlayView::Outcome { outcome, .. }) if outcome.degraded
            ),
            "the degraded outcome settles on the outcome card"
        );

        let retried = machine
            .retry()
            .expect("a degraded card keeps the request copy for the retry");
        assert_eq!(retried.generation, original.generation, "same generation");
        assert_eq!(retried.input, original.input, "same input is re-dispatched");
        assert_eq!(
            retried.options, original.options,
            "same options are re-dispatched (no config re-read)"
        );
        assert_eq!(machine.state(), AppState::Translating);
        assert!(
            machine.current_cancel().is_some(),
            "the retry re-enters Translating with a fresh token"
        );
        assert!(
            matches!(
                machine.overlay_view(),
                Some(OverlayView::Streaming { source, .. }) if source == "hello"
            ),
            "the retry returns to the streaming view"
        );

        assert_eq!(probe(&mut machine, &Config::default()).wire(), 2);
        commit_confirmed(&mut machine, probe_id(2), text_input("world"));
        assert!(machine.accept_done(generation(2), plain_outcome("正常产物")));
        assert_eq!(machine.state(), AppState::Show);
        assert!(
            machine.retry().is_none(),
            "a normal outcome has no retry exit"
        );
    }

    #[test]
    fn hide_abandons_inflight_and_drops_late_events() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        let request = commit_confirmed(&mut machine, probe_id(1), text_input("hello"));
        let token = request.cancel;

        machine.hide_overlay();
        assert_eq!(machine.state(), AppState::Idle);
        assert!(machine.overlay_view().is_none());
        assert!(token.is_cancelled(), "hide must cancel the in-flight task");
        assert!(machine.current_cancel().is_none());

        assert!(
            !machine.accept_done(generation(1), plain_outcome("迟到产物")),
            "hidden task's late outcome must be dropped"
        );
        assert_eq!(
            machine.accept_failed(generation(1), &GlossError::EngineNetwork),
            FailureOutcome::Ignored,
            "hidden task's late failure must be dropped"
        );
        assert_eq!(machine.state(), AppState::Idle);
    }

    #[test]
    fn hide_overlay_drops_the_outstanding_probe() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        machine.hide_overlay();
        assert!(
            matches!(
                machine.commit_probe(probe_id(1), text_input("迟到的产物")),
                InputOutcome::Ignored
            ),
            "a probe dropped by hide must not resurrect the overlay"
        );
        assert_eq!(
            machine.commit_probe_failed(probe_id(1), &GlossError::SelectionEmpty),
            FailureOutcome::Ignored
        );

        assert_eq!(pasteboard_probe(&mut machine, &Config::default()).wire(), 2);
        machine.hide_overlay();
        assert!(
            matches!(
                machine.commit_probe(probe_id(2), image_input(b"late product")),
                InputOutcome::Ignored
            ),
            "a pasteboard probe dropped by hide must not resurrect the overlay either"
        );
    }

    #[test]
    fn pasteboard_probe_takes_an_id_without_touching_the_session() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(pasteboard_probe(&mut machine, &Config::default()).wire(), 1);
        assert_eq!(
            machine.probe_id(),
            Some(probe_id(1)),
            "the observation parks an outstanding probe"
        );
        assert_eq!(
            machine.generation(),
            generation(0),
            "a probe takes a probe id, not a generation"
        );
        assert_eq!(machine.state(), AppState::Idle);
        assert!(machine.overlay_view().is_none());
        assert!(machine.attached_image().is_none());
        machine.drop_probe();

        assert_eq!(probe(&mut machine, &Config::default()).wire(), 2);
        let request = commit_confirmed(&mut machine, probe_id(2), text_input("hello"));
        machine.accept_chunk(generation(2), "已到达的正文".into());
        assert_eq!(pasteboard_probe(&mut machine, &Config::default()).wire(), 3);
        assert_eq!(machine.state(), AppState::Translating);
        assert_eq!(
            machine.generation(),
            generation(2),
            "the probe leaves the visible session alone"
        );
        assert!(
            !request.cancel.is_cancelled(),
            "probing must not cancel the visible session's task"
        );
    }

    #[test]
    fn the_scene_gate_stops_the_pasteboard_probe_too() {
        let mut machine = TaskStateMachine::new();
        assert!(
            machine
                .begin_probe(
                    ProbeSource::PasteboardImage,
                    &Config::default(),
                    Locale::Zh,
                    &blocked_by_app()
                )
                .is_none(),
            "a listed frontmost app stops the observation"
        );
        let secure = SceneFacts {
            secure_input: true,
            front_app: None,
        };
        assert!(
            machine
                .begin_probe(
                    ProbeSource::PasteboardImage,
                    &Config::default(),
                    Locale::Zh,
                    &secure
                )
                .is_none(),
            "a focused password field stops the observation"
        );
        assert_eq!(
            machine.probe_id(),
            None,
            "a suppressed observation takes no probe id"
        );
        assert_eq!(machine.state(), AppState::Idle);

        assert_eq!(
            pasteboard_probe(&mut machine, &Config::default()).wire(),
            1,
            "the observation probes once the scene clears"
        );
        assert_eq!(
            machine.generation(),
            generation(0),
            "the probe itself still leaves the generation alone"
        );
    }

    #[test]
    fn pasteboard_commit_retains_the_image_and_parks_the_pending_card() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(pasteboard_probe(&mut machine, &Config::default()).wire(), 1);
        let png: Arc<[u8]> = Arc::from(&b"png-bytes"[..]);
        committed(machine.commit_probe(
            probe_id(1),
            TaskInput::Image {
                png: Arc::clone(&png),
            },
        ));
        assert_eq!(
            machine.generation(),
            generation(1),
            "the probe id is promoted"
        );
        assert_eq!(machine.state(), AppState::PendingConfirm);
        assert!(machine.probe_id().is_none(), "the probe is consumed");
        assert!(
            machine
                .attached_image()
                .is_some_and(|attached| Arc::ptr_eq(attached, &png)),
            "the image is retained by Arc without copying bytes"
        );
        assert!(machine.current_cancel().is_none());

        let request = confirmed(&mut machine);
        assert_eq!(request.generation, generation(1));
        assert_eq!(
            request.input,
            TaskInput::Image {
                png: Arc::clone(&png)
            },
            "the confirmation dispatch carries the image input"
        );
        assert_eq!(machine.state(), AppState::Translating);
        assert!(
            matches!(
                machine.overlay_view(),
                Some(OverlayView::Streaming { source, .. }) if source.is_empty()
            ),
            "the streaming card carries no source text: the image itself is the 经"
        );
    }

    #[test]
    fn probes_are_mutually_exclusive_across_triggers() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        assert_eq!(
            pasteboard_probe(&mut machine, &Config::default()).wire(),
            2,
            "a pasteboard probe replaces the outstanding selection probe"
        );
        assert!(matches!(
            machine.commit_probe(probe_id(1), text_input("旧探测的产物")),
            InputOutcome::Ignored
        ));
        assert_eq!(
            machine.commit_probe_failed(probe_id(1), &GlossError::ImageTooLarge),
            FailureOutcome::Ignored,
            "the superseded probe's late failure is stale too"
        );
        assert_eq!(
            commit_confirmed(&mut machine, probe_id(2), image_input(b"png")).generation,
            generation(2)
        );

        assert_eq!(
            probe(&mut machine, &Config::default()).wire(),
            3,
            "a selection probe replaces the outstanding pasteboard probe"
        );
        assert!(matches!(
            machine.commit_probe(probe_id(2), image_input(b"png")),
            InputOutcome::Ignored
        ));
        assert_eq!(
            commit_confirmed(&mut machine, probe_id(3), text_input("新选区")).generation,
            generation(3)
        );
    }

    #[test]
    fn text_on_a_pasteboard_probe_is_ignored_without_consuming() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(pasteboard_probe(&mut machine, &Config::default()).wire(), 1);
        assert!(
            matches!(
                machine.commit_probe(probe_id(1), text_input("剪贴板探测不收文本")),
                InputOutcome::Ignored
            ),
            "a pasteboard probe only accepts image products"
        );
        assert_eq!(
            commit_confirmed(&mut machine, probe_id(1), image_input(b"png")).generation,
            generation(1),
            "the probe survives the mismatch and still commits"
        );
    }

    #[test]
    fn pasteboard_commit_supersedes_and_a_new_task_clears_the_image() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        let old = commit_confirmed(&mut machine, probe_id(1), text_input("旧任务"));
        assert_eq!(pasteboard_probe(&mut machine, &Config::default()).wire(), 2);
        let png: Arc<[u8]> = Arc::from(&b"png-bytes"[..]);
        committed(machine.commit_probe(
            probe_id(2),
            TaskInput::Image {
                png: Arc::clone(&png),
            },
        ));
        assert!(
            old.cancel.is_cancelled(),
            "the pasteboard commit supersedes the in-flight task"
        );
        assert!(machine.attached_image().is_some());

        assert_eq!(probe(&mut machine, &Config::default()).wire(), 3);
        committed(machine.commit_probe(probe_id(3), text_input("回到文本")));
        assert!(
            machine.attached_image().is_none(),
            "a text task clears the attached image"
        );
    }

    #[test]
    fn hide_overlay_clears_the_attached_image() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(pasteboard_probe(&mut machine, &Config::default()).wire(), 1);
        committed(machine.commit_probe(probe_id(1), image_input(b"png")));
        assert!(machine.attached_image().is_some());
        machine.hide_overlay();
        assert!(
            machine.attached_image().is_none(),
            "hide clears the attached image with the rest of the session"
        );
    }

    #[test]
    fn image_too_large_failure_lands_in_the_failure_card() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(pasteboard_probe(&mut machine, &Config::default()).wire(), 1);
        assert_eq!(
            machine.commit_probe_failed(probe_id(1), &GlossError::ImageTooLarge),
            FailureOutcome::Shown,
            "an oversized image is a real failure, not a mis-slide"
        );
        assert_eq!(machine.state(), AppState::Error);
        assert!(matches!(
            machine.overlay_view(),
            Some(OverlayView::Failed { action: None, .. })
        ));
        assert!(
            machine.retry().is_none(),
            "an oversized image has no button-shaped exit"
        );
        assert!(machine.probe_id().is_none(), "the probe is consumed");
        assert!(
            machine.attached_image().is_none(),
            "nothing was ever committed"
        );
    }

    #[test]
    fn retrying_a_failed_image_task_keeps_the_attached_image() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(pasteboard_probe(&mut machine, &Config::default()).wire(), 1);
        let png: Arc<[u8]> = Arc::from(&b"png-bytes"[..]);
        commit_confirmed(
            &mut machine,
            probe_id(1),
            TaskInput::Image {
                png: Arc::clone(&png),
            },
        );
        machine.accept_chunk(generation(1), "{\"note\":\"描述".into());
        assert_eq!(
            machine.accept_failed(generation(1), &GlossError::EngineNetwork),
            FailureOutcome::Shown
        );

        let retried = machine.retry().expect("retry must be available");
        assert_eq!(
            retried.input,
            TaskInput::Image {
                png: Arc::clone(&png)
            },
            "the retry resends the same image input"
        );
        assert!(
            machine
                .attached_image()
                .is_some_and(|attached| Arc::ptr_eq(attached, &png)),
            "the image survives the retry for the streaming card"
        );
        assert!(matches!(
            machine.overlay_view(),
            Some(OverlayView::Streaming { source, .. }) if source.is_empty()
        ));
    }

    #[test]
    fn failed_guard_matches_translating_only() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        commit_confirmed(&mut machine, probe_id(1), text_input("hello"));
        assert_eq!(
            machine.accept_failed(generation(1), &GlossError::EngineNetwork),
            FailureOutcome::Shown,
            "an engine failure is not the no-selection family, the card still shows"
        );
        assert_eq!(machine.state(), AppState::Error);

        machine.hide_overlay();
        assert_eq!(
            machine.accept_failed(generation(1), &GlossError::EngineNetwork),
            FailureOutcome::Ignored,
            "hidden error card must not be resurrected"
        );
    }

    #[test]
    fn probe_no_selection_failures_are_silently_dropped() {
        for error in [GlossError::SelectionUnavailable, GlossError::SelectionEmpty] {
            let mut machine = TaskStateMachine::new();
            assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
            assert_eq!(
                machine.commit_probe_failed(probe_id(1), &error),
                FailureOutcome::SilentlyDropped,
                "{error:?} on a probe is a pure mis-drag: no card, no state change"
            );
            assert_eq!(machine.state(), AppState::Idle);
            assert!(machine.overlay_view().is_none());
            assert!(machine.probe_id().is_none(), "the probe is consumed");
        }
    }

    #[test]
    fn probe_permission_failures_still_raise_the_card() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        assert_eq!(
            machine.commit_probe_failed(probe_id(1), &GlossError::AccessibilityDenied),
            FailureOutcome::Shown,
            "a permission failure is actionable feedback, not a mis-drag"
        );
        assert_eq!(machine.state(), AppState::Error);
        assert!(matches!(
            machine.overlay_view(),
            Some(OverlayView::Failed { .. })
        ));
    }

    #[test]
    fn selection_failures_outside_the_probe_still_raise_the_card() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        commit_confirmed(&mut machine, probe_id(1), text_input("hello"));
        assert_eq!(
            machine.accept_failed(generation(1), &GlossError::SelectionUnavailable),
            FailureOutcome::Shown,
            "the silent drop covers the probe leg only; an inference failure is a card"
        );
        assert_eq!(machine.state(), AppState::Error);
    }

    #[test]
    fn stale_probe_results_are_dropped() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        assert_eq!(
            probe(&mut machine, &Config::default()).wire(),
            2,
            "a newer probe replaces the older one"
        );
        assert!(
            matches!(
                machine.commit_probe(probe_id(1), text_input("旧探测的产物")),
                InputOutcome::Ignored
            ),
            "a superseded probe must not commit"
        );
        assert_eq!(
            machine.commit_probe_failed(probe_id(1), &GlossError::SelectionUnavailable),
            FailureOutcome::Ignored
        );
    }

    #[test]
    fn modality_mismatch_preserves_pending_options() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        assert!(matches!(
            machine.commit_probe(
                probe_id(1),
                TaskInput::Image {
                    png: Arc::from(&b"png"[..])
                }
            ),
            InputOutcome::Ignored
        ));
        assert!(
            matches!(
                machine.commit_probe(probe_id(1), text_input("第二次")),
                InputOutcome::Pending
            ),
            "pending options must survive a modality mismatch"
        );
    }

    #[test]
    fn transport_failure_lands_in_error() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        let request = commit_confirmed(&mut machine, probe_id(1), text_input("x"));
        machine.fail_transport(request.generation);
        assert_eq!(machine.state(), AppState::Error);
        assert!(machine.current_cancel().is_none());
        assert!(matches!(
            machine.overlay_view(),
            Some(OverlayView::Failed { action: None, .. })
        ));
        assert!(machine.retry().is_none());
    }

    #[test]
    fn retryable_failure_keeps_request_and_retry_redispatches_it() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        let original = commit_confirmed(&mut machine, probe_id(1), text_input("hello"));
        assert_eq!(
            machine.accept_failed(generation(1), &GlossError::EngineNetwork),
            FailureOutcome::Shown
        );

        assert!(matches!(
            machine.overlay_view(),
            Some(OverlayView::Failed {
                cause: FailureCause::Task(GlossError::EngineNetwork),
                action: Some(ErrorAction::Retry),
            })
        ));

        let retried = machine.retry().expect("retry must be available");
        assert_eq!(retried.generation, original.generation, "same generation");
        assert_eq!(retried.input, original.input, "same input is re-dispatched");
        assert_eq!(
            retried.options, original.options,
            "same options are re-dispatched (no config re-read)"
        );
        assert!(retried.cancel != original.cancel, "fresh cancel token");
        assert_eq!(machine.state(), AppState::Translating);
        assert!(matches!(
            machine.overlay_view(),
            Some(OverlayView::Streaming { source, .. }) if source == "hello"
        ));
    }

    fn begin_probe_on(machine: &mut TaskStateMachine, scene: &SceneFacts) -> bool {
        machine
            .begin_probe(
                ProbeSource::Selection,
                &Config::default(),
                Locale::Zh,
                scene,
            )
            .is_none()
    }

    fn fail_with(machine: &mut TaskStateMachine, wire: u64, error: &GlossError) {
        assert_eq!(probe(machine, &Config::default()).wire(), wire);
        commit_confirmed(machine, probe_id(wire), text_input("x"));
        assert_eq!(
            machine.accept_failed(generation(wire), error),
            FailureOutcome::Shown
        );
    }

    fn assert_settings_card(machine: &TaskStateMachine) {
        assert!(matches!(
            machine.overlay_view(),
            Some(OverlayView::Failed {
                action: Some(ErrorAction::OpenSettings),
                ..
            })
        ));
    }

    #[test]
    fn error_actions_follow_the_mapping_table() {
        let mut machine = TaskStateMachine::new();
        fail_with(&mut machine, 1, &GlossError::EngineRateLimited);
        assert!(machine.retry().is_some());

        fail_with(&mut machine, 2, &GlossError::EngineAuth);
        assert_settings_card(&machine);
        assert!(
            machine.retry().is_none(),
            "auth failure must not offer a retry button"
        );

        fail_with(&mut machine, 3, &GlossError::UnsupportedModality);
        assert_settings_card(&machine);

        fail_with(
            &mut machine,
            4,
            &GlossError::Config("empty model id".into()),
        );
        assert_settings_card(&machine);

        fail_with(&mut machine, 5, &GlossError::JsonModeUnsupported);
        assert!(matches!(
            machine.overlay_view(),
            Some(OverlayView::Failed {
                cause: FailureCause::Task(GlossError::JsonModeUnsupported),
                action: Some(ErrorAction::OpenSettings),
            })
        ));
        assert!(
            machine.retry().is_none(),
            "an unsupported endpoint cannot be fixed by resending"
        );
    }

    #[test]
    fn every_error_variant_maps_to_its_registered_action() {
        let cases: &[(GlossError, Option<ErrorAction>)] = &[
            (GlossError::EngineNetwork, Some(ErrorAction::Retry)),
            (GlossError::EngineRateLimited, Some(ErrorAction::Retry)),
            (GlossError::EngineAuth, Some(ErrorAction::OpenSettings)),
            (
                GlossError::UnsupportedModality,
                Some(ErrorAction::OpenSettings),
            ),
            (
                GlossError::JsonModeUnsupported,
                Some(ErrorAction::OpenSettings),
            ),
            (
                GlossError::Config("x".into()),
                Some(ErrorAction::OpenSettings),
            ),
            (GlossError::SelectionUnavailable, None),
            (GlossError::SelectionEmpty, None),
            (GlossError::AccessibilityDenied, None),
            (GlossError::PlatformUnsupported, None),
            (GlossError::ImageUnavailable, None),
            (GlossError::ImageTooLarge, None),
            (GlossError::EmptyCompletion, None),
            (GlossError::EngineResponse("bad".into()), None),
        ];
        for (error, registered) in cases {
            let mut machine = TaskStateMachine::new();
            assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
            commit_confirmed(&mut machine, probe_id(1), text_input("x"));
            assert_eq!(
                machine.accept_failed(generation(1), error),
                FailureOutcome::Shown,
                "{error:?} must land its failure card on the inference path"
            );
            assert_landed_action(&mut machine, error, *registered);
        }
    }

    fn assert_landed_action(
        machine: &mut TaskStateMachine,
        error: &GlossError,
        registered: Option<ErrorAction>,
    ) {
        assert!(
            matches!(
                machine.overlay_view(),
                Some(OverlayView::Failed {
                    cause: FailureCause::Task(landed),
                    action,
                }) if landed == error && *action == registered
            ),
            "{error:?} must carry exactly its registered action {registered:?}"
        );
        assert_eq!(
            machine.retry().is_some(),
            registered == Some(ErrorAction::Retry),
            "{error:?} must expose exactly its registered retry exit"
        );
    }

    #[test]
    fn new_commit_and_hide_supersede_the_retry_request() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        commit_confirmed(&mut machine, probe_id(1), text_input("x"));
        assert_eq!(
            machine.accept_failed(generation(1), &GlossError::EngineNetwork),
            FailureOutcome::Shown
        );

        assert_eq!(
            probe(&mut machine, &Config::default()).wire(),
            2,
            "probing alone leaves the retry offer alone"
        );
        assert!(
            machine.retry().is_some(),
            "a mis-slide must not kill the retry"
        );
        commit_confirmed(&mut machine, probe_id(2), text_input("y"));
        assert!(
            machine.retry().is_none(),
            "the committed selection supersedes the retry offer"
        );

        assert_eq!(
            machine.accept_failed(generation(2), &GlossError::EngineNetwork),
            FailureOutcome::Shown
        );
        machine.hide_overlay();
        assert_eq!(machine.state(), AppState::Idle);
        assert!(machine.retry().is_none(), "hide drops the retry request");
    }

    #[test]
    fn suspicious_input_is_dropped_while_the_visible_session_survives() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        let settled = commit_confirmed(&mut machine, probe_id(1), text_input("上一次的普通文本"));
        assert!(machine.accept_done(generation(1), plain_outcome("上一次的产物")));
        let view_before = machine.overlay_view().cloned();

        assert_eq!(probe(&mut machine, &Config::default()).wire(), 2);
        let outcome = machine.commit_probe(probe_id(2), text_input(&suspicious_text()));
        assert!(
            matches!(outcome, InputOutcome::Blocked(SensitiveKind::Token)),
            "a selection that looks like a token must be refused, got {outcome:?}"
        );
        assert_eq!(
            machine.state(),
            AppState::Show,
            "the refused probe leaves the visible session alone"
        );
        assert_eq!(
            machine.overlay_view(),
            view_before.as_ref(),
            "the previous card is preserved — a refusal is not a dismissal"
        );
        assert!(machine.probe_id().is_none(), "the probe is consumed");
        assert!(
            machine.active_request.is_none(),
            "no request copy is left behind for a later retry to pick up"
        );
        assert!(
            !settled.cancel.is_cancelled(),
            "nothing new was dispatched, so the finished session's token is untouched"
        );
    }

    #[test]
    fn blocked_input_is_not_redispatched_by_any_later_path() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);
        machine.commit_probe(probe_id(1), text_input("card 4111 1111 1111 1111"));

        assert!(
            machine.retry().is_none(),
            "a refused probe is not a retryable failure"
        );
        assert!(matches!(
            machine.commit_probe(probe_id(1), text_input("second arrival")),
            InputOutcome::Ignored
        ));
        assert!(
            !machine.accept_chunk(generation(1), "迟到的正文".into())
                && !machine.accept_done(generation(1), plain_outcome("迟到的产物"))
                && machine.accept_failed(generation(1), &GlossError::EngineNetwork)
                    == FailureOutcome::Ignored,
            "no product of a refused probe may be adopted either"
        );
        machine.fail_transport(generation(1));
        assert_eq!(
            machine.generation(),
            generation(0),
            "the refusal never touches the machine: no session to disturb"
        );

        assert_eq!(
            probe(&mut machine, &Config::default()).wire(),
            2,
            "the next probe starts over"
        );
        assert!(matches!(
            machine.commit_probe(probe_id(2), text_input(&suspicious_text())),
            InputOutcome::Blocked(_)
        ));
        assert!(machine.probe_id().is_none());
    }

    #[test]
    fn ordinary_input_still_passes_the_content_gate() {
        let mut machine = TaskStateMachine::new();
        assert_eq!(probe(&mut machine, &Config::default()).wire(), 1);

        assert!(
            matches!(
                machine.commit_probe(probe_id(1), text_input("今天下午三点开会")),
                InputOutcome::Pending
            ),
            "the gate only fires on the high-confidence patterns"
        );
        assert_eq!(machine.state(), AppState::PendingConfirm);
    }
}

#[cfg(test)]
mod reveal_policy_tests {
    use super::policy::{EventKind, auto_show_after, auto_show_for};
    use super::should_reveal;

    #[test]
    fn auto_show_policy_decides_when_the_overlay_pops() {
        use EventKind::{InputReady, TaskChunk, TaskDone, TaskFailed};

        assert!(
            !auto_show_for(InputReady, true),
            "显形走挂起请求，取材成功不负责露面"
        );
        assert!(!auto_show_for(TaskDone, true), "完成时浮层早已可见");
        assert!(!auto_show_for(TaskChunk, true), "chunk 只追加不露面");
        assert!(auto_show_for(TaskFailed, true), "错误不该被吞掉");

        for kind in [InputReady, TaskChunk, TaskDone, TaskFailed] {
            assert!(
                !auto_show_for(kind, false),
                "未被采纳的 {kind:?} 不得触发显示"
            );
        }
    }

    #[test]
    fn auto_show_survives_a_mixed_batch() {
        use EventKind::{InputReady, TaskChunk, TaskDone, TaskFailed};

        assert!(
            auto_show_after([(TaskChunk, true), (TaskFailed, true)]),
            "任一事件要显示就显示"
        );
        assert!(
            auto_show_after([(TaskDone, false), (TaskFailed, true)]),
            "陈旧的成功不得抵消一条被采纳的失败"
        );
        assert!(
            !auto_show_after([(TaskDone, false), (InputReady, false)]),
            "整批都没被采纳（陈旧）→ 不显示：迟到的产物不得把浮层弹回来"
        );
        assert!(!auto_show_after([]), "空批不显示");
    }

    #[test]
    fn pending_reveal_shows_only_over_a_live_view() {
        use EventKind::TaskFailed;

        assert!(
            should_reveal(true, true, []),
            "划词提交：挂起请求只在活视图在场时显形"
        );
        assert!(
            !should_reveal(true, false, []),
            "视图为空时弹出的会是渲染自检卡，守卫必须拦下挂起显形"
        );
        assert!(
            !should_reveal(false, false, [(TaskFailed, false)]),
            "无挂起且批次里没有失败即弹时不显示"
        );
    }

    #[test]
    fn reveal_decision_combines_the_pending_request_with_the_batch() {
        use EventKind::{InputReady, TaskChunk, TaskDone, TaskFailed};

        assert!(
            should_reveal(true, true, [(TaskDone, false), (InputReady, false)]),
            "挂起显形不依赖回传批次：整批陈旧也拦不下它"
        );
        assert!(
            should_reveal(false, false, [(TaskFailed, true)]),
            "失败即弹独立成立：无挂起也照常显示"
        );
        assert!(
            !should_reveal(false, true, [(InputReady, true), (TaskChunk, true)]),
            "取材成功与流式增量不负责露面：批次再新鲜也不显形"
        );
    }
}
