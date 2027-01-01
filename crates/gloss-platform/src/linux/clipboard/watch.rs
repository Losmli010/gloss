//! 剪贴板图片哨兵源的平台绑定：把共享哨兵形状（平台中立共享层）绑定到
//! 系统（Linux）原语。
//!
//! 共享形状（基线武装、查询节流与取材轮次的计数归因）住平台中立共享层
//! （common）；本模块只提供“读变更计数”“最近变化时刻”与“是否有图”
//! 三个原语闭包——变更计数是修复扩展（XFixes）归属通知的累计数，变化时
//! 刻取通知自带的服务器毫秒时间戳，有图判定读目标清单（TARGETS），同一
//! 应用连续两次复制同样能触发（实测记录 S8）——并把哨兵实现核心层
//! 剪贴板监视端口（轮询产出契约观察事件）。构造时读一次累计数记基线：
//! 启动时的既有剪贴板内容不触发；连接缺席时基线缺失，哨兵在首次轮询就地
//! 武装，语义不变。轮询接共享新鲜度门：计入的归属通知时间戳晚于最近一次
//! 划词释放（同一服务器毫秒时钟，按 X 时间戳回绕规则比先后）才触发——
//! 划词命令执行期间落下的截图复制不再以迟到观察顶掉刚出的划词浮层；无
//! 拖选记录或读不到变化时刻不设门。真机人工测试（写真实剪贴板观察哨兵
//! 与取材读取器）留在平台侧。

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use gloss_core::ports::{ClipboardImageObserved, ClipboardWatcher};

pub use crate::common::clipboard_watch::{
    ClipboardWatchSource, PasteboardImageObserved, PasteboardObserver, RoundWrites, WatchRoundFlag,
};
use crate::common::gesture;

use super::{clipboard_change_count, clipboard_has_image, clipboard_last_change_ms};

impl ClipboardWatchSource {
    pub fn new(enabled: Arc<AtomicBool>) -> Self {
        Self::arm(enabled, clipboard_change_count)
    }
}

impl ClipboardWatcher for ClipboardWatchSource {
    fn poll(&mut self) -> Vec<ClipboardImageObserved> {
        self.poll_at_with_freshness(
            Instant::now(),
            clipboard_change_count,
            clipboard_has_image,
            image_copy_predates_last_drag,
        )
        .into_iter()
        .map(|_| ClipboardImageObserved)
        .collect()
    }
}

fn image_copy_predates_last_drag() -> bool {
    let Some(change) = clipboard_last_change_ms() else {
        return false;
    };
    let Ok(drag) = u32::try_from(gesture::last_drag_release_ms().unwrap_or(0)) else {
        return false;
    };
    drag != 0 && x_timestamp_after(drag, change)
}

fn x_timestamp_after(later: u32, earlier: u32) -> bool {
    later != earlier && later.wrapping_sub(earlier) < 1 << 31
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use std::time::{Duration, Instant};

    use gloss_core::ports::ClipboardWatcher as _;

    use super::*;
    use crate::common::gesture::{SLOT_LOCK, set_last_drag_release_ms_for_test};
    use crate::linux::clipboard::{clipboard_change_count, clipboard_has_image};
    use crate::linux::x11::selection::tests_harness::install_connected_host;

    #[test]
    fn an_image_copy_fires_once_and_stays_quiet_without_a_change() {
        let installed = install_connected_host();
        let mut watch = ClipboardWatchSource::new(Arc::new(AtomicBool::new(true)));
        installed
            .server
            .stage_targets(&[installed.server.png_atom()]);
        installed.server.claim(0x2222);
        let events = watch.poll();
        assert_eq!(events.len(), 1, "the image write must be observed once");
        assert!(
            watch.poll().is_empty(),
            "no further observation without a change"
        );
    }

    #[test]
    fn an_image_copy_older_than_the_last_drag_stays_suppressed() {
        let _guard = SLOT_LOCK.lock().unwrap();
        let installed = install_connected_host();
        let mut watch = ClipboardWatchSource::new(Arc::new(AtomicBool::new(true)));
        set_last_drag_release_ms_for_test(500);
        let base = Instant::now();
        let tick = Duration::from_millis(300);
        let poll_at = |watch: &mut ClipboardWatchSource, at: Instant| {
            watch.poll_at_with_freshness(
                at,
                clipboard_change_count,
                clipboard_has_image,
                image_copy_predates_last_drag,
            )
        };

        installed
            .server
            .stage_targets(&[installed.server.png_atom()]);
        installed.server.claim_at(0x2222, 400);
        assert!(
            watch.poll().is_empty(),
            "a copy stamped before the drag is not an observation"
        );
        assert!(
            poll_at(&mut watch, base + tick).is_empty(),
            "the suppressed change must be consumed without a refire"
        );

        installed.server.claim_at(0x3333, 600);
        assert_eq!(
            poll_at(&mut watch, base + 2 * tick).len(),
            1,
            "a copy stamped after the drag fires"
        );
        set_last_drag_release_ms_for_test(0);
    }

    #[test]
    fn without_a_drag_record_or_a_change_clock_the_gate_stays_open() {
        let _guard = SLOT_LOCK.lock().unwrap();
        let installed = install_connected_host();
        installed
            .server
            .stage_targets(&[installed.server.png_atom()]);
        installed.server.claim_at(0x2222, 400);
        assert!(
            !image_copy_predates_last_drag(),
            "no drag record means no gate"
        );
        set_last_drag_release_ms_for_test(600);
        assert!(
            image_copy_predates_last_drag(),
            "a drag after the change makes the copy stale"
        );
        assert!(
            !x_timestamp_after(400, 600),
            "a change after the drag is not stale"
        );
        assert!(
            !x_timestamp_after(600, 600),
            "an equal timestamp defers to the fire"
        );
        assert!(
            x_timestamp_after(600, u32::MAX - 10),
            "the comparison wraps with the server clock"
        );
        set_last_drag_release_ms_for_test(0);
    }

    #[test]
    fn a_text_write_is_consumed_without_firing() {
        let installed = install_connected_host();
        let mut watch = ClipboardWatchSource::new(Arc::new(AtomicBool::new(true)));
        installed.server.stage_targets(&[0x0777]);
        installed.server.claim(0x8888);
        assert!(
            watch.poll().is_empty(),
            "a text-only board is not an image copy"
        );
    }

    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "文本复制、图片复制、兜底轮自写与轮外复制的交替序列必须在同一条节流时间线上整段推进，拆体会割裂不漏不重的计数叙述"
    )]
    fn alternating_text_and_image_copies_fire_exactly_once_per_image_copy() {
        let installed = install_connected_host();
        let mut watch = ClipboardWatchSource::new(Arc::new(AtomicBool::new(true)));
        let base = Instant::now();
        let tick = Duration::from_millis(300);
        let poll_at = |watch: &mut ClipboardWatchSource, at: Instant| {
            watch.poll_at(at, clipboard_change_count, clipboard_has_image)
        };
        assert!(
            poll_at(&mut watch, base).is_empty(),
            "the armed baseline stays quiet before any copy"
        );

        installed
            .server
            .stage_targets(&[installed.server.png_atom()]);
        installed.server.claim(0x2222);
        assert_eq!(
            poll_at(&mut watch, base + tick).len(),
            1,
            "the first image copy of the alternation fires exactly once"
        );
        assert!(
            poll_at(&mut watch, base + 2 * tick).is_empty(),
            "the same copy must not refire on the next poll"
        );

        installed.server.stage_targets(&[0x0777]);
        installed.server.claim(0x3333);
        assert!(
            poll_at(&mut watch, base + 3 * tick).is_empty(),
            "a text copy between image copies advances the count without firing"
        );

        installed
            .server
            .stage_targets(&[installed.server.png_atom()]);
        installed.server.claim(0x4444);
        assert_eq!(
            poll_at(&mut watch, base + 4 * tick).len(),
            1,
            "the second image copy must not be missed after the text copy"
        );
        assert!(
            poll_at(&mut watch, base + 5 * tick).is_empty(),
            "the second copy must not duplicate either"
        );

        let current = clipboard_change_count().expect("fake host stays connected");
        watch.round_flag().enter(RoundWrites {
            pre: current,
            ours: 1,
        });
        installed.server.claim(0x5555);
        assert!(
            poll_at(&mut watch, base + 6 * tick).is_empty(),
            "our own fallback round writes are attributed, not observed"
        );

        installed
            .server
            .stage_targets(&[installed.server.png_atom()]);
        installed.server.claim(0x6666);
        assert_eq!(
            poll_at(&mut watch, base + 7 * tick).len(),
            1,
            "a genuine copy beyond the round still fires"
        );
        assert!(
            poll_at(&mut watch, base + 8 * tick).is_empty(),
            "and it fires once, never twice"
        );
    }
}
