//! 模拟复制兜底流程的平台中立共享形状：兜底读取的装配骨架（板创建守卫、
//! 文本读取接线与确认超时单源）、写入确认轮询、兜底读取一轮（快照 → 注入
//! → 确认 → 读回 → 恢复收尾）、恢复重试骨架与写盘归因的收尾结构只写一份，
//! 三个平台目录共用。本模块零目标条件编译、
//! 零外部函数接口（FFI）、零不安全块，板创建与文本读取经
//! 跨平台兜底库（arboard）触板——与共享层剪贴板文本写入同款依赖；
//! 其余平台差异只经板面原语束注入：基线
//! 计数、快照与还原、写入确认监视、注入复制快捷键。快照内容类型（系统
//! （macOS）逐条目逐风格原始字节、系统（Windows）文本或空板或图像风格）留
//! 在平台侧，快照的保全与放弃边界以各侧快照函数的文档为准。
//!
//! 流程语义：主路（辅助功能读取、用户界面自动化（UIA）读取）读不到选区时的
//! 兜底通道——快照原剪贴板，注入复制快捷键，轮询确认目标应用写入，读回；
//! 读回成功且现值未变才按快照恢复，失败轮一律不恢复——板上要么未变，要么
//! 是本轮之外的新写入或注入副产物，都不是可覆盖的内容。未确认时重注入一
//! 轮再等一个完整超时窗口。产物与收尾分离：恢复决策与写盘归因装在恢复收
//! 尾结构里，调用方在取材产物上抛之后收口——恢复写盘不挡在弹窗链路上。
//! 失败轮一律不恢复有一个绑定侧的例外：注入原语若在注入时本身就改写了板
//! 面（先占归属放哨兵再注入），未确认时板上留下的是本轮副产物而非“未变”，
//! 应按快照恢复。绑定束的板面占用判定（board_claimed）回答这一事实——只有先
//! 占归属的平台会答真，其余平台恒假；装配骨架在失败轮据它改判收尾结构，改
//! 判只升不降，成功轮的现值守卫判定不被覆盖。
//! 写盘轮次经取材轮次闩锁向哨兵自报计数归因（见剪贴板监视共享模块的轮次
//! 写入闩锁）。读取须在平台事件线程上调用，收尾同线程。
//!
//! 终类前台闸门：复制键序（控制键加复制文本键）送进终类应用是中断信号
//! （SIGINT）而非复制，误注入会打断前台正在跑的命令并在命令行留下中断回
//! 显（^C）。注入前按前台进程名对照平台名单先行拒绝（平台未支持，不占归
//! 属、不触键盘）——骨架随本模块单源，名单各平台自持一份保守集合（系统
//! （Linux）注入测试扩展（XTest）键序、系统（Windows）注入按键注入键序，
//! 两平台同形同险），匹配不区分拉丁字母大小写，名单外与解析不出（无进程
//! 名）照常注入，读不到事实不升级成拦截；系统（macOS）的复制键序是命令
//! 键加复制文本键，在终类应用里同为复制，信号风险不存在，不设此门。
//!
//! 失败原因可见性：兜底轮放弃与失败的原因（板不可用、快照放弃、监视缺
//! 席、写入未确认、读回超时）记可见级别（info），成功路径的竞态细节（读
//! 回后被改）保持调试级别（debug）。
//!
//! 监视缝协议：注入前首调返回确认基线，此后每调返回代数现值，读不出返回
//! 空、继续轮询。基线与代数同源：系统（macOS）为同步标志闩锁后的 0／1，
//! 系统（Windows）为剪贴板序列号差。复制写盘数与恢复写盘数都按真实计数增
//! 量自报：复制写盘数在恢复开始前取监视读数与确认基线之差，覆盖注入引发
//! 的全部写入（目标应用一次复制往往清板加多个风格各记一跳，其余格式的落
//! 地可能晚于读回定稿），成功轮与失败轮同规——失败轮漏计会让注入引发的
//! 写入被哨兵判成外来复制，恢复回板的原图随之伪触发；恢复被跳过时改取读
//! 回定稿读数，板上的外来内容留给哨兵放行。恢复写盘数按实际发生的写盘（系
//! 统（macOS）的清板数、系统（Windows）的序列号跳变数）自报，供计数归因
//! 对齐哨兵口径。时序与预算常量随本模块单源。

use std::time::{Duration, Instant};

use arboard::{Clipboard, Error};

use gloss_core::log::{debug, info, thread};
use gloss_core::model::GlossError;

use super::clipboard_watch::{RoundWrites, WatchRoundFlag};

pub(crate) fn terminal_front_gate(
    front: Option<&str>,
    terminals: &[&str],
) -> Result<(), GlossError> {
    let Some(name) = front else {
        return Ok(());
    };
    if terminals.contains(&name.to_ascii_lowercase().as_str()) {
        info!(
            thread = thread::EVENT,
            front = name,
            "copy injection skipped: the front app is a terminal, Ctrl+C would \
             signal it instead of copying"
        );
        return Err(GlossError::PlatformUnsupported);
    }
    Ok(())
}

const WRITE_CONFIRM_TIMEOUT: Duration = Duration::from_millis(800);

const WRITE_POLL_INTERVAL: Duration = Duration::from_millis(30);

pub(crate) const RESTORE_ATTEMPTS: usize = 6;

pub(crate) const RESTORE_RETRY_DELAY: Duration = Duration::from_millis(200);

pub(crate) struct RestoreOutcome<Stage> {
    pub(crate) ok: bool,
    pub(crate) writes: u64,
    pub(crate) stage: Stage,
    pub(crate) status: i32,
}

pub(crate) fn restore_with_retry<Stage>(
    attempts: usize,
    delay: Duration,
    mut once: impl FnMut() -> RestoreOutcome<Stage>,
) -> RestoreOutcome<Stage>
where
    Stage: Default,
{
    let mut writes = 0;
    let mut last: Option<RestoreOutcome<Stage>> = None;
    for attempt in 0..attempts {
        let outcome = once();
        writes += outcome.writes;
        if outcome.ok {
            return RestoreOutcome {
                ok: true,
                writes,
                stage: Stage::default(),
                status: 0,
            };
        }
        last = Some(outcome);
        if attempt + 1 < attempts {
            std::thread::sleep(delay);
        }
    }
    match last {
        Some(RestoreOutcome { stage, status, .. }) => RestoreOutcome {
            ok: false,
            writes,
            stage,
            status,
        },
        None => RestoreOutcome {
            ok: false,
            writes,
            stage: Stage::default(),
            status: 0,
        },
    }
}

pub(crate) struct PendingRestore<S> {
    saved: S,
    restore: fn(&S) -> u64,
    skip: bool,
}

impl<S> PendingRestore<S> {
    fn new(saved: S, restore: fn(&S) -> u64) -> Self {
        Self {
            saved,
            restore,
            skip: false,
        }
    }

    fn restore_now(&mut self) -> u64 {
        self.skip = true;
        (self.restore)(&self.saved)
    }

    fn skip_restore(&mut self) {
        self.skip = true;
    }
}

impl<S> Drop for PendingRestore<S> {
    fn drop(&mut self) {
        if !self.skip {
            (self.restore)(&self.saved);
        }
    }
}

pub(crate) struct RoundReport {
    pre: u64,
    probe: Option<Box<dyn FnMut() -> Option<u64>>>,
    readback_jumps: u64,
}

pub(crate) struct FallbackSettle<S> {
    pending: Option<PendingRestore<S>>,
    round: WatchRoundFlag,
    report: RoundReport,
    restore: bool,
}

impl<S> FallbackSettle<S> {
    pub(crate) fn idle(round: WatchRoundFlag) -> Self {
        Self {
            pending: None,
            round,
            report: RoundReport {
                pre: 0,
                probe: None,
                readback_jumps: 0,
            },
            restore: false,
        }
    }

    fn planned(
        pending: PendingRestore<S>,
        round: WatchRoundFlag,
        report: RoundReport,
        restore: bool,
    ) -> Self {
        Self {
            pending: Some(pending),
            round,
            report,
            restore,
        }
    }

    pub fn finish(mut self) {
        let Some(pending) = self.pending.as_mut() else {
            return;
        };
        let acquired = if self.restore {
            self.report
                .probe
                .as_mut()
                .and_then(|probe| probe())
                .unwrap_or(self.report.readback_jumps)
        } else {
            self.report.readback_jumps
        };
        let restored = if self.restore {
            pending.restore_now()
        } else {
            pending.skip_restore();
            0
        };
        self.round.enter(RoundWrites {
            pre: self.report.pre,
            ours: acquired + restored,
        });
    }

    pub(crate) fn restore_if(mut self, claimed: bool) -> Self {
        if claimed {
            self.restore = true;
        }
        self
    }

    #[cfg(test)]
    pub(crate) fn restores_on_unwind(&self) -> bool {
        self.pending.is_some()
    }
}

pub(crate) struct FallbackBoard<S, P, Sn, M, I, T> {
    pub(crate) pre_count: P,
    pub(crate) snapshot: Sn,
    pub(crate) restore: fn(&S) -> u64,
    pub(crate) monitor: M,
    pub(crate) inject: I,
    pub(crate) read_text: T,
}

pub(crate) struct FallbackBindings<S, P, Sn, M, I> {
    pub(crate) pre_count: P,
    pub(crate) snapshot: Sn,
    pub(crate) restore: fn(&S) -> u64,
    pub(crate) monitor: M,
    pub(crate) inject: I,
    pub(crate) board_claimed: fn() -> bool,
}

pub(crate) fn read_with_fallback<S, P, Sn, M, I>(
    round: WatchRoundFlag,
    bindings: FallbackBindings<S, P, Sn, M, I>,
) -> (Result<String, GlossError>, FallbackSettle<S>)
where
    P: FnOnce() -> u64,
    Sn: FnOnce(Result<String, Error>) -> Option<S>,
    M: FnMut() -> Option<u64> + 'static,
    I: Fn() -> Result<(), GlossError>,
{
    let mut clipboard = match Clipboard::new() {
        Ok(clipboard) => clipboard,
        Err(err) => {
            info!(
                thread = thread::EVENT,
                error = %err,
                "clipboard unavailable, fallback read skipped"
            );
            return (
                Err(GlossError::SelectionUnavailable),
                FallbackSettle::idle(round.clone()),
            );
        }
    };
    let FallbackBindings {
        pre_count,
        snapshot,
        restore,
        monitor,
        inject,
        board_claimed,
    } = bindings;
    let (outcome, settle) = read_with(
        round,
        WRITE_CONFIRM_TIMEOUT,
        FallbackBoard {
            pre_count,
            snapshot,
            restore,
            monitor,
            inject,
            read_text: move || clipboard.get_text(),
        },
    );
    let claimed = outcome.is_err() && board_claimed();
    (outcome, settle.restore_if(claimed))
}

pub(crate) fn read_with<S, P, Sn, M, I, T>(
    round: WatchRoundFlag,
    confirm_timeout: Duration,
    board: FallbackBoard<S, P, Sn, M, I, T>,
) -> (Result<String, GlossError>, FallbackSettle<S>)
where
    P: FnOnce() -> u64,
    Sn: FnOnce(Result<String, Error>) -> Option<S>,
    M: FnMut() -> Option<u64> + 'static,
    I: Fn() -> Result<(), GlossError>,
    T: FnMut() -> Result<String, Error>,
{
    let FallbackBoard {
        pre_count,
        snapshot,
        restore,
        monitor,
        inject,
        mut read_text,
    } = board;
    let pre = pre_count();
    let Some(saved) = snapshot(read_text()) else {
        info!(
            thread = thread::EVENT,
            "original clipboard content cannot be fully preserved, fallback declined"
        );
        return (
            Err(GlossError::SelectionUnavailable),
            FallbackSettle::idle(round),
        );
    };
    let pending = PendingRestore::new(saved, restore);
    let mut monitor = monitor;
    let (outcome, readback_jumps, baseline) =
        attempt(confirm_timeout, &mut read_text, &mut monitor, inject);
    let report = RoundReport {
        pre,
        probe: probe_from(baseline, monitor),
        readback_jumps,
    };
    let restore = board_still_holds_our_read(&outcome, &mut read_text);
    (
        outcome,
        FallbackSettle::planned(pending, round, report, restore),
    )
}

fn board_still_holds_our_read<T>(outcome: &Result<String, GlossError>, read_text: &mut T) -> bool
where
    T: FnMut() -> Result<String, Error>,
{
    let Ok(acquired) = outcome else {
        return false;
    };
    let current_is_ours = matches!(read_text(), Ok(current) if current == *acquired);
    if !current_is_ours {
        debug!(
            thread = thread::EVENT,
            "clipboard changed after read, restore skipped"
        );
    }
    current_is_ours
}

fn probe_from(
    baseline: Option<u64>,
    mut monitor: impl FnMut() -> Option<u64> + 'static,
) -> Option<Box<dyn FnMut() -> Option<u64>>> {
    baseline.map(|baseline| {
        Box::new(move || monitor().map(|reading| reading.saturating_sub(baseline)))
            as Box<dyn FnMut() -> Option<u64>>
    })
}

fn attempt(
    confirm_timeout: Duration,
    read_text: &mut impl FnMut() -> Result<String, Error>,
    monitor: &mut impl FnMut() -> Option<u64>,
    inject: impl Fn() -> Result<(), GlossError>,
) -> (Result<String, GlossError>, u64, Option<u64>) {
    let Some(baseline) = monitor() else {
        info!(
            thread = thread::EVENT,
            "change monitor unavailable, fallback declined"
        );
        return (Err(GlossError::SelectionUnavailable), 0, None);
    };
    if let Err(err) = inject() {
        return (Err(err), 0, Some(baseline));
    }
    let mut deadline = Instant::now() + confirm_timeout;
    let mut confirmed = wait_for_write(baseline, monitor, deadline);
    if confirmed.is_none() {
        info!(
            thread = thread::EVENT,
            "copy write not confirmed, retrying injection once"
        );
        if let Err(err) = inject() {
            return (Err(err), 0, Some(baseline));
        }
        deadline = Instant::now() + confirm_timeout;
        confirmed = wait_for_write(baseline, monitor, deadline);
    }
    let Some(confirmed) = confirmed else {
        info!(
            thread = thread::EVENT,
            "copy write not confirmed within timeout"
        );
        return (Err(GlossError::SelectionUnavailable), 0, Some(baseline));
    };
    loop {
        if let Ok(text) = read_text()
            && !text.is_empty()
        {
            let reading = monitor().unwrap_or(confirmed);
            return (Ok(text), reading.saturating_sub(baseline), Some(baseline));
        }
        if Instant::now() >= deadline {
            info!(
                thread = thread::EVENT,
                "copy confirmed but no text readable within timeout"
            );
            return (Err(GlossError::SelectionUnavailable), 0, Some(baseline));
        }
        std::thread::sleep(WRITE_POLL_INTERVAL);
    }
}

fn wait_for_write(
    baseline: u64,
    probe: &mut impl FnMut() -> Option<u64>,
    deadline: Instant,
) -> Option<u64> {
    loop {
        if let Some(current) = probe()
            && current != baseline
        {
            return Some(current);
        }
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(WRITE_POLL_INTERVAL);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use std::time::{Duration, Instant};

    use gloss_core::model::GlossError;

    use super::super::clipboard_watch::{ClipboardWatchSource, RoundWrites, WatchRoundFlag};

    use super::{
        FallbackBoard, FallbackSettle, RestoreOutcome, read_with, restore_with_retry,
        wait_for_write,
    };

    fn t(seconds: u64) -> Instant {
        Instant::now() + Duration::from_secs(seconds)
    }

    #[derive(Debug, PartialEq)]
    struct Snapshot(&'static str);

    thread_local! {
        static RESTORE_LOG: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
        static RESTORE_WRITES: Cell<u64> = const { Cell::new(1) };
    }

    fn recorded_restore(saved: &Snapshot) -> u64 {
        RESTORE_LOG.with(|log| log.borrow_mut().push(saved.0));
        RESTORE_WRITES.with(Cell::get)
    }

    fn restore_log() -> Vec<&'static str> {
        RESTORE_LOG.with(|log| log.borrow().clone())
    }

    fn with_restore_writes(writes: u64) {
        RESTORE_WRITES.with(|cell| cell.set(writes));
    }

    fn confirmed_monitor() -> impl FnMut() -> Option<u64> {
        let calls = Cell::new(0u32);
        move || {
            let call = calls.get();
            calls.set(call + 1);
            Some(u64::from(call > 0))
        }
    }

    #[derive(Debug, Default, PartialEq)]
    enum Stage {
        #[default]
        Fresh,
        Set,
    }

    fn outcome(ok: bool, writes: u64) -> RestoreOutcome<Stage> {
        RestoreOutcome {
            ok,
            writes,
            stage: Stage::Fresh,
            status: 0,
        }
    }

    #[test]
    fn retry_stops_at_the_first_success() {
        let calls = std::cell::Cell::new(0u32);
        let outcome = restore_with_retry(3, Duration::ZERO, || {
            calls.set(calls.get() + 1);
            outcome(true, 1)
        });
        assert!(outcome.ok);
        assert_eq!(outcome.writes, 1);
        assert_eq!(outcome.stage, Stage::Fresh);
        assert_eq!(outcome.status, 0);
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn a_failed_round_still_attributes_the_writes_its_injection_caused() {
        let calls = Cell::new(0u32);
        let monitor = move || {
            calls.set(calls.get() + 1);
            Some(if calls.get() >= 4 { 9 } else { 7 })
        };
        let mut watch = ClipboardWatchSource::arm(Arc::new(AtomicBool::new(true)), || Some(6));
        let round = watch.round_flag();
        let board = FallbackBoard {
            pre_count: || 6,
            snapshot: |_| Some(Snapshot("image")),
            restore: recorded_restore,
            monitor,
            inject: || Ok(()),
            read_text: || Err(arboard::Error::ContentNotAvailable),
        };
        let (_, settle) = read_with(round.clone(), Duration::ZERO, board);
        let settle = settle.restore_if(true);
        settle.finish();

        assert_eq!(
            round.peek(),
            Some(RoundWrites { pre: 6, ours: 3 }),
            "the injection-caused jumps (baseline 7 to finish 9) plus the \
             restore write are all attributed on a failed round too"
        );

        let events = watch.poll_at(t(0), || Some(9), || true);
        assert!(
            events.is_empty(),
            "the restored image must not fire as a foreign user copy"
        );
        let events = watch.poll_at(t(1), || Some(9), || true);
        assert!(
            events.is_empty(),
            "the consumed round never refires on the same reading"
        );
    }

    #[test]
    fn retry_counts_the_writes_of_every_attempt_until_success() {
        let calls = std::cell::Cell::new(0u32);
        let outcome = restore_with_retry(3, Duration::ZERO, || {
            calls.set(calls.get() + 1);
            match calls.get() {
                1 => outcome(false, 1),
                2 => outcome(false, 0),
                _ => outcome(true, 1),
            }
        });
        assert!(outcome.ok);
        assert_eq!(outcome.writes, 2);
        assert_eq!(calls.get(), 3);
    }

    #[test]
    fn exhausted_retries_carry_the_last_attempt_stage_status_and_total_writes() {
        let calls = std::cell::Cell::new(0u32);
        let outcome = restore_with_retry(2, Duration::ZERO, || {
            calls.set(calls.get() + 1);
            match calls.get() {
                1 => RestoreOutcome {
                    ok: false,
                    writes: 1,
                    stage: Stage::Fresh,
                    status: 5,
                },
                _ => RestoreOutcome {
                    ok: false,
                    writes: 0,
                    stage: Stage::Set,
                    status: 42,
                },
            }
        });
        assert!(!outcome.ok);
        assert_eq!(outcome.writes, 1);
        assert_eq!(outcome.stage, Stage::Set);
        assert_eq!(outcome.status, 42);
    }

    #[test]
    fn change_is_detected_when_generation_bumps() {
        let mut calls = 0;
        let deadline = Instant::now() + Duration::from_secs(5);
        let confirmed = wait_for_write(
            0,
            &mut || {
                calls += 1;
                Some(u64::from(calls >= 3))
            },
            deadline,
        );
        assert_eq!(confirmed, Some(1));
        assert_eq!(calls, 3);
    }

    #[test]
    fn timeout_returns_empty_without_hanging() {
        let start = Instant::now();
        let deadline = start + Duration::from_millis(60);
        assert!(wait_for_write(0, &mut || Some(0), deadline).is_none());
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "timeout path must return promptly"
        );
    }

    #[test]
    fn unavailable_probe_keeps_polling_until_deadline() {
        let start = Instant::now();
        let deadline = start + Duration::from_millis(50);
        assert!(wait_for_write(0, &mut || None, deadline).is_none());
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "timeout path must return promptly"
        );
    }

    #[test]
    fn a_multi_jump_copy_is_attributed_with_its_real_jumps() {
        let monitor_calls = Cell::new(0u32);
        let text_calls = Cell::new(0u32);
        let round = WatchRoundFlag::default();
        let (outcome, settle) = read_with(
            round.clone(),
            Duration::ZERO,
            FallbackBoard {
                pre_count: || 7,
                snapshot: |_| Some(Snapshot("saved-content")),
                restore: recorded_restore,
                monitor: move || {
                    let call = monitor_calls.get();
                    monitor_calls.set(call + 1);
                    match call {
                        0 => Some(7),
                        1 => Some(9),
                        _ => Some(10),
                    }
                },
                inject: || Ok(()),
                read_text: || {
                    let call = text_calls.get();
                    text_calls.set(call + 1);
                    match call {
                        0 => Ok("preset".to_owned()),
                        _ => Ok("the selection".to_owned()),
                    }
                },
            },
        );
        assert_eq!(outcome, Ok("the selection".to_owned()));
        settle.finish();
        assert_eq!(
            round.peek(),
            Some(RoundWrites { pre: 7, ours: 4 }),
            "归因 = 实测注入跳变 3（清板加多风格各记一跳）加恢复写盘 1"
        );
    }

    #[test]
    fn a_failed_final_reading_falls_back_to_the_confirmed_reading() {
        let monitor_calls = Cell::new(0u32);
        let round = WatchRoundFlag::default();
        let (outcome, settle) = read_with(
            round.clone(),
            Duration::ZERO,
            FallbackBoard {
                pre_count: || 7,
                snapshot: |_| Some(Snapshot("saved-content")),
                restore: recorded_restore,
                monitor: move || {
                    let call = monitor_calls.get();
                    monitor_calls.set(call + 1);
                    match call {
                        0 => Some(7),
                        1 => Some(9),
                        _ => None,
                    }
                },
                inject: || Ok(()),
                read_text: || Ok("the selection".to_owned()),
            },
        );
        assert_eq!(outcome, Ok("the selection".to_owned()));
        settle.finish();
        assert_eq!(
            round.peek(),
            Some(RoundWrites { pre: 7, ours: 3 }),
            "定稿读数缺席时按确认读数计注入跳变，不低于单跳"
        );
    }

    #[test]
    fn a_late_write_before_the_restore_is_attributed_to_the_round() {
        let monitor_calls = Cell::new(0u32);
        let round = WatchRoundFlag::default();
        let (outcome, settle) = read_with(
            round.clone(),
            Duration::ZERO,
            FallbackBoard {
                pre_count: || 7,
                snapshot: |_| Some(Snapshot("saved-content")),
                restore: recorded_restore,
                monitor: move || {
                    let call = monitor_calls.get();
                    monitor_calls.set(call + 1);
                    match call {
                        0 => Some(7),
                        1 => Some(9),
                        2 => Some(10),
                        _ => Some(11),
                    }
                },
                inject: || Ok(()),
                read_text: || Ok("the selection".to_owned()),
            },
        );
        assert_eq!(outcome, Ok("the selection".to_owned()));
        settle.finish();
        assert_eq!(
            round.peek(),
            Some(RoundWrites { pre: 7, ours: 5 }),
            "归因按恢复开始前的读数计（注入 4 跳含读回后落地的一跳），加恢复写盘 1"
        );
    }

    #[test]
    fn a_skipped_restore_keeps_the_readback_measurement() {
        let monitor_calls = Rc::new(Cell::new(0u32));
        let monitor_seen = Rc::clone(&monitor_calls);
        let text_calls = Cell::new(0u32);
        let round = WatchRoundFlag::default();
        let (outcome, settle) = read_with(
            round.clone(),
            Duration::ZERO,
            FallbackBoard {
                pre_count: || 7,
                snapshot: |_| Some(Snapshot("saved-content")),
                restore: recorded_restore,
                monitor: move || {
                    let call = monitor_seen.get();
                    monitor_seen.set(call + 1);
                    match call {
                        0 => Some(7),
                        1 => Some(9),
                        2 => Some(10),
                        _ => Some(30),
                    }
                },
                inject: || Ok(()),
                read_text: || {
                    let call = text_calls.get();
                    text_calls.set(call + 1);
                    match call {
                        0 => Ok("preset".to_owned()),
                        1 => Ok("the selection".to_owned()),
                        _ => Ok("the user's copy".to_owned()),
                    }
                },
            },
        );
        assert_eq!(outcome, Ok("the selection".to_owned()));
        settle.finish();
        assert_eq!(
            round.peek(),
            Some(RoundWrites { pre: 7, ours: 3 }),
            "恢复被跳过时只计注入跳变，板上的外来内容留给哨兵放行"
        );
        assert_eq!(
            monitor_calls.get(),
            3,
            "恢复被跳过时不取定稿读数，外来写入不得被并进本轮"
        );
    }

    #[test]
    fn a_confirmed_write_reads_back_and_restores_with_full_attribution() {
        let inject_calls = Cell::new(0u32);
        let round = WatchRoundFlag::default();
        let (outcome, settle) = read_with(
            round.clone(),
            Duration::ZERO,
            FallbackBoard {
                pre_count: || 7,
                snapshot: |_| Some(Snapshot("saved-content")),
                restore: recorded_restore,
                monitor: confirmed_monitor(),
                inject: || {
                    inject_calls.set(inject_calls.get() + 1);
                    Ok(())
                },
                read_text: || Ok("the selection".to_owned()),
            },
        );
        assert_eq!(outcome, Ok("the selection".to_owned()));
        assert_eq!(inject_calls.get(), 1);
        assert!(settle.restores_on_unwind());
        settle.finish();
        assert_eq!(
            round.peek(),
            Some(RoundWrites { pre: 7, ours: 2 }),
            "归因 = 确认的注入复制 1 加恢复写盘 1"
        );
        assert_eq!(restore_log(), vec!["saved-content"]);
    }

    #[test]
    fn restore_writes_feed_the_round_attribution() {
        with_restore_writes(2);
        let round = WatchRoundFlag::default();
        let (outcome, settle) = read_with(
            round.clone(),
            Duration::ZERO,
            FallbackBoard {
                pre_count: || 7,
                snapshot: |_| Some(Snapshot("saved-content")),
                restore: recorded_restore,
                monitor: confirmed_monitor(),
                inject: || Ok(()),
                read_text: || Ok("the selection".to_owned()),
            },
        );
        assert_eq!(outcome, Ok("the selection".to_owned()));
        settle.finish();
        assert_eq!(
            round.peek(),
            Some(RoundWrites { pre: 7, ours: 3 }),
            "归因按恢复的实际写盘数计（重试成功会多写盘）"
        );
    }

    #[test]
    fn an_unconfirmed_write_reinjects_once_and_skips_restore() {
        let inject_calls = Cell::new(0u32);
        let monitor_calls = Rc::new(Cell::new(0u32));
        let monitor_seen = Rc::clone(&monitor_calls);
        let text_calls = Cell::new(0u32);
        let round = WatchRoundFlag::default();
        let (outcome, settle) = read_with(
            round.clone(),
            Duration::ZERO,
            FallbackBoard {
                pre_count: || 7,
                snapshot: |_| Some(Snapshot("saved-content")),
                restore: recorded_restore,
                monitor: move || {
                    monitor_seen.set(monitor_seen.get() + 1);
                    Some(0u64)
                },
                inject: || {
                    inject_calls.set(inject_calls.get() + 1);
                    Ok(())
                },
                read_text: || {
                    text_calls.set(text_calls.get() + 1);
                    Ok("on the board".to_owned())
                },
            },
        );
        assert_eq!(outcome, Err(GlossError::SelectionUnavailable));
        assert_eq!(inject_calls.get(), 2, "未确认时重注入一轮");
        assert_eq!(monitor_calls.get(), 3, "首调基线加每窗一轮探");
        assert_eq!(text_calls.get(), 1, "未确认不进读回轮询");
        assert!(settle.restores_on_unwind());
        settle.finish();
        assert_eq!(
            round.peek(),
            Some(RoundWrites { pre: 7, ours: 0 }),
            "失败轮不恢复、写盘归因为零"
        );
        assert_eq!(restore_log(), Vec::<&str>::new());
    }

    #[test]
    fn an_empty_read_back_after_confirmation_stays_unrestored() {
        let inject_calls = Cell::new(0u32);
        let text_calls = Cell::new(0u32);
        let round = WatchRoundFlag::default();
        let (outcome, settle) = read_with(
            round.clone(),
            Duration::ZERO,
            FallbackBoard {
                pre_count: || 7,
                snapshot: |_| Some(Snapshot("saved-content")),
                restore: recorded_restore,
                monitor: confirmed_monitor(),
                inject: || {
                    inject_calls.set(inject_calls.get() + 1);
                    Ok(())
                },
                read_text: || {
                    text_calls.set(text_calls.get() + 1);
                    Ok(String::new())
                },
            },
        );
        assert_eq!(outcome, Err(GlossError::SelectionUnavailable));
        assert_eq!(inject_calls.get(), 1);
        assert_eq!(text_calls.get(), 2, "读回轮询一轮后随期限收口");
        settle.finish();
        assert_eq!(
            round.peek(),
            Some(RoundWrites { pre: 7, ours: 0 }),
            "确认了写入却读不出文本按外来放行，不恢复"
        );
        assert_eq!(restore_log(), Vec::<&str>::new());
    }

    #[test]
    fn a_board_changed_after_read_skips_restore_but_keeps_the_acquisition() {
        let text_calls = Cell::new(0u32);
        let round = WatchRoundFlag::default();
        let (outcome, settle) = read_with(
            round.clone(),
            Duration::ZERO,
            FallbackBoard {
                pre_count: || 7,
                snapshot: |_| Some(Snapshot("saved-content")),
                restore: recorded_restore,
                monitor: confirmed_monitor(),
                inject: || Ok(()),
                read_text: || {
                    let call = text_calls.get();
                    text_calls.set(call + 1);
                    match call {
                        0 => Ok("preset".to_owned()),
                        1 => Ok("the selection".to_owned()),
                        _ => Ok("the user's copy".to_owned()),
                    }
                },
            },
        );
        assert_eq!(outcome, Ok("the selection".to_owned()));
        settle.finish();
        assert_eq!(
            round.peek(),
            Some(RoundWrites { pre: 7, ours: 1 }),
            "现值被改只计注入复制，恢复跳过"
        );
        assert_eq!(
            restore_log(),
            Vec::<&str>::new(),
            "用户窗口期的新拷贝不被覆盖"
        );
    }

    #[test]
    fn a_declined_snapshot_stays_idle_without_injecting() {
        let inject_calls = Cell::new(0u32);
        let monitor_calls = Rc::new(Cell::new(0u32));
        let monitor_seen = Rc::clone(&monitor_calls);
        let text_calls = Cell::new(0u32);
        let round = WatchRoundFlag::default();
        let (outcome, settle) = read_with(
            round.clone(),
            Duration::ZERO,
            FallbackBoard {
                pre_count: || 7,
                snapshot: |_| None,
                restore: recorded_restore,
                monitor: move || {
                    monitor_seen.set(monitor_seen.get() + 1);
                    Some(0u64)
                },
                inject: || {
                    inject_calls.set(inject_calls.get() + 1);
                    Ok(())
                },
                read_text: || {
                    text_calls.set(text_calls.get() + 1);
                    Ok("on the board".to_owned())
                },
            },
        );
        assert_eq!(outcome, Err(GlossError::SelectionUnavailable));
        assert_eq!(inject_calls.get(), 0, "快照放弃轮不注入");
        assert_eq!(monitor_calls.get(), 0);
        assert_eq!(text_calls.get(), 1);
        assert!(!settle.restores_on_unwind(), "放弃轮板未被触碰，无恢复收尾");
        settle.finish();
        assert_eq!(round.peek(), None, "放弃轮不进写盘归因");
        assert_eq!(restore_log(), Vec::<&str>::new());
    }

    #[test]
    fn dropping_a_settle_without_finish_restores_the_snapshot() {
        let round = WatchRoundFlag::default();
        let (outcome, settle) = read_with(
            round.clone(),
            Duration::ZERO,
            FallbackBoard {
                pre_count: || 7,
                snapshot: |_| Some(Snapshot("saved-content")),
                restore: recorded_restore,
                monitor: confirmed_monitor(),
                inject: || Ok(()),
                read_text: || Ok("the selection".to_owned()),
            },
        );
        assert_eq!(outcome, Ok("the selection".to_owned()));
        drop(settle);
        assert_eq!(
            restore_log(),
            vec!["saved-content"],
            "未显式收口时 Drop 兜底按快照恢复"
        );
        assert_eq!(round.peek(), None, "Drop 兜底不进写盘归因");
    }

    #[test]
    fn an_unavailable_monitor_declines_without_injecting() {
        let inject_calls = Cell::new(0u32);
        let monitor_calls = Rc::new(Cell::new(0u32));
        let monitor_seen = Rc::clone(&monitor_calls);
        let round = WatchRoundFlag::default();
        let (outcome, settle) = read_with(
            round.clone(),
            Duration::ZERO,
            FallbackBoard {
                pre_count: || 7,
                snapshot: |_| Some(Snapshot("saved-content")),
                restore: recorded_restore,
                monitor: move || {
                    monitor_seen.set(monitor_seen.get() + 1);
                    None
                },
                inject: || {
                    inject_calls.set(inject_calls.get() + 1);
                    Ok(())
                },
                read_text: || Ok("on the board".to_owned()),
            },
        );
        assert_eq!(outcome, Err(GlossError::SelectionUnavailable));
        assert_eq!(monitor_calls.get(), 1, "基线建立失败即放弃");
        assert_eq!(inject_calls.get(), 0);
        settle.finish();
        assert_eq!(
            round.peek(),
            Some(RoundWrites { pre: 7, ours: 0 }),
            "监视不可用按失败轮收口，不恢复"
        );
        assert_eq!(restore_log(), Vec::<&str>::new());
    }

    fn unconfirmed_round(
        round: WatchRoundFlag,
    ) -> (Result<String, GlossError>, FallbackSettle<Snapshot>) {
        read_with(
            round,
            Duration::ZERO,
            FallbackBoard {
                pre_count: || 7,
                snapshot: |_| Some(Snapshot("saved-content")),
                restore: recorded_restore,
                monitor: || Some(0),
                inject: || Ok(()),
                read_text: || Ok("on the board".to_owned()),
            },
        )
    }

    #[test]
    fn an_unconfirmed_round_stays_unrestored_without_a_claim() {
        let round = WatchRoundFlag::default();
        let (outcome, settle) = unconfirmed_round(round.clone());
        assert_eq!(outcome, Err(GlossError::SelectionUnavailable));
        settle.finish();
        assert_eq!(
            restore_log(),
            Vec::<&str>::new(),
            "an unconfirmed round leaves the board alone by default"
        );
        assert_eq!(
            round.peek(),
            Some(RoundWrites { pre: 7, ours: 0 }),
            "nothing of ours reached the board"
        );
    }

    #[test]
    fn a_claimed_board_promotes_the_unconfirmed_round_to_a_restore() {
        let round = WatchRoundFlag::default();
        let (outcome, settle) = unconfirmed_round(round.clone());
        assert_eq!(outcome, Err(GlossError::SelectionUnavailable));
        settle.restore_if(true).finish();
        assert_eq!(
            restore_log(),
            vec!["saved-content"],
            "the board still holds this round's claim: the snapshot goes back"
        );
        assert_eq!(
            round.peek(),
            Some(RoundWrites { pre: 7, ours: 1 }),
            "the restoring write is attributed to this round"
        );
    }

    #[test]
    fn restore_if_never_downgrades_a_planned_restore() {
        let round = WatchRoundFlag::default();
        let (outcome, settle) = read_with(
            round.clone(),
            Duration::ZERO,
            FallbackBoard {
                pre_count: || 7,
                snapshot: |_| Some(Snapshot("saved-content")),
                restore: recorded_restore,
                monitor: confirmed_monitor(),
                inject: || Ok(()),
                read_text: || Ok("copied".to_owned()),
            },
        );
        assert_eq!(outcome, Ok("copied".to_owned()), "the copy is confirmed");
        settle.restore_if(false).finish();
        assert_eq!(
            restore_log(),
            vec!["saved-content"],
            "a successful round still restores its snapshot after a declined \
             promotion: the flag only ever rises"
        );
    }

    #[test]
    fn a_failed_injection_skips_restore_with_zero_attribution() {
        let inject_calls = Cell::new(0u32);
        let round = WatchRoundFlag::default();
        let (outcome, settle) = read_with(
            round.clone(),
            Duration::ZERO,
            FallbackBoard {
                pre_count: || 7,
                snapshot: |_| Some(Snapshot("saved-content")),
                restore: recorded_restore,
                monitor: confirmed_monitor(),
                inject: || {
                    inject_calls.set(inject_calls.get() + 1);
                    Err(GlossError::SelectionUnavailable)
                },
                read_text: || Ok("on the board".to_owned()),
            },
        );
        assert_eq!(outcome, Err(GlossError::SelectionUnavailable));
        assert_eq!(inject_calls.get(), 1, "注入失败即弃，不重注入");
        settle.finish();
        assert_eq!(
            round.peek(),
            Some(RoundWrites { pre: 7, ours: 0 }),
            "注入失败轮不恢复、写盘归因为零"
        );
        assert_eq!(restore_log(), Vec::<&str>::new());
    }
}
