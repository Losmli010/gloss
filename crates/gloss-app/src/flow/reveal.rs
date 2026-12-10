//! 编排用例·显隐段：浮层的显示入口与收起出口，以及“在哪显示”的定位
//! 决策。露面“要不要”的策略（挂起请求与失败即弹）归状态机；
//! 本模块执行“怎么显示”。

use gloss_core::log::{info, thread};
use gloss_core::model::ScreenPoint;
use winit::dpi::LogicalPosition;

use crate::app::GlossApp;
use crate::machine::Generation;
use crate::present::windows::Placement;

impl GlossApp {
    pub(crate) fn show_overlay(&mut self, position: LogicalPosition<f64>) {
        if let Some(frame) = self.workspace.overlay_frame.as_ref() {
            frame.reset_appear_animation();
            frame.reset_overlay_drag();
        }
        if let Some(windows) = &mut self.workspace.windows {
            windows.show_at(position);
        }
    }

    pub(crate) fn dismiss_overlay(&mut self, reason: &'static str) {
        info!(
            thread = thread::UI,
            generation = self.machine.generation().wire(),
            reason,
            "overlay dismissed"
        );
        self.workspace.overlay_repaint = None;
        if let Some(frame) = self.workspace.overlay_frame.as_ref() {
            frame.reset_overlay_drag();
        }
        if let Some(windows) = &mut self.workspace.windows {
            windows.hide();
        }
        self.machine.hide_overlay();
        self.env.memory_relief.relieve();
    }
}

pub(super) fn show_position(
    anchor: Option<(u64, ScreenPoint)>,
    generation: Generation,
    centered: LogicalPosition<f64>,
) -> (LogicalPosition<f64>, Placement) {
    match anchor.filter(|(anchored_gen, _)| *anchored_gen == generation.wire()) {
        Some((_, pos)) => {
            let position = LogicalPosition::new(
                f64::from(pos.x) + SELECTION_OFFSET_X,
                f64::from(pos.y) + SELECTION_OFFSET_Y,
            );
            (position, Placement::At(position))
        }
        None => (centered, Placement::Centered),
    }
}

const SELECTION_OFFSET_X: f64 = 16.0;
const SELECTION_OFFSET_Y: f64 = 20.0;

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use gloss_core::model::ScreenPoint;
    use winit::dpi::LogicalPosition;

    use crate::app::test_support::{
        DrivenApp, driven_app, generation, plain_outcome, probe_id, text_input, trigger_selection,
    };
    use crate::channel::{Command, PlatformEvent};
    use crate::machine::AppState;
    use crate::present::windows::Placement;

    use super::show_position;

    #[test]
    fn show_position_follows_selection_only_for_the_current_generation() {
        let anchor = Some((1, ScreenPoint::new(100, 200)));
        let centered = LogicalPosition::new(500.0, 500.0);

        let (position, placement) = show_position(anchor, generation(1), centered);
        assert_eq!(
            position,
            LogicalPosition::new(116.0, 220.0),
            "当前代数的划词触发跟随选区（右下偏移）"
        );
        assert_eq!(
            placement,
            Placement::At(position),
            "跟随触发必须记为定点摆放"
        );

        let (position, placement) = show_position(anchor, generation(2), centered);
        assert_eq!(position, centered, "代数对不上（后续触发）回落居中");
        assert_eq!(placement, Placement::Centered);

        let (position, placement) = show_position(None, generation(1), centered);
        assert_eq!(position, centered, "无划词锚点回落居中");
        assert_eq!(placement, Placement::Centered);
    }

    #[test]
    fn selection_trigger_records_its_anchor_per_generation() {
        let DrivenApp {
            mut app,
            pe_tx,
            ac_rx: _ac_rx,
            cmd_rx: _cmd_rx,
            ..
        } = driven_app();

        pe_tx
            .send(PlatformEvent::SelectionGesture {
                pos: ScreenPoint::new(123, 45),
            })
            .unwrap();
        app.drain_platform_events();
        assert_eq!(
            app.session.selection_anchor,
            Some((1, ScreenPoint::new(123, 45))),
            "划词触发记录释放坐标随代数"
        );

        pe_tx
            .send(PlatformEvent::SelectionGesture {
                pos: ScreenPoint::new(9, 9),
            })
            .unwrap();
        app.drain_platform_events();
        assert_eq!(
            app.session.selection_anchor,
            Some((2, ScreenPoint::new(9, 9))),
            "新触发推进代数并刷新锚点"
        );
    }

    #[test]
    fn dismiss_abandons_the_inflight_task_and_returns_to_idle() {
        let DrivenApp {
            mut app,
            pe_tx,
            ac_rx: _ac_rx,
            mut cmd_rx,
            ..
        } = driven_app();
        trigger_selection(&mut app, &pe_tx);
        assert!(app.accept_input(probe_id(1), text_input("A")));
        app.handle_overlay_action(crate::ui::popup::OverlayAction::Confirm);
        let Command::RunTask { cancel, .. } = cmd_rx.try_recv().unwrap().payload else {
            panic!("expected a RunTask command, got another variant")
        };

        app.dismiss_overlay("test");
        assert_eq!(app.machine.state(), AppState::Idle);
        assert!(
            cancel.is_cancelled(),
            "dismiss must cancel the in-flight task"
        );
        assert!(app.machine.overlay_view().is_none());
        assert!(
            !app.accept_done(generation(1), plain_outcome("迟到结果")),
            "a late outcome after dismissal must be dropped"
        );
    }

    #[test]
    fn dismiss_requests_allocator_pressure_relief() {
        let DrivenApp {
            mut app,
            relief_calls,
            ..
        } = driven_app();
        assert_eq!(relief_calls.load(Ordering::Relaxed), 0);
        app.show_overlay(LogicalPosition::new(10.0, 10.0));
        assert_eq!(
            relief_calls.load(Ordering::Relaxed),
            0,
            "显示浮层不请求压力释放"
        );
        app.dismiss_overlay("test");
        assert_eq!(
            relief_calls.load(Ordering::Relaxed),
            1,
            "收起浮层恰向分配器请求一次压力释放"
        );
    }
}
