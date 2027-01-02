//! 划词手势的平台中立共享形状：拖拽释放判定状态机与监听线程脚手架只写
//! 一份，三个平台目录共用；平台侧只留事件创建与宿主运行两个闭包——创建
//! 相在当前线程建立平台监听原语并同步回报建立结果，宿主相阻塞运行到监听
//! 失效。监听脚手架的载荷类型参数化：拖选判定只吃共享按钮事件，系统
//! （Linux）Wayland 档的选区停顿提供方复用同一线程与队列脚手架并自带载
//! 荷。事件时间统一为时长（Duration），平台回调按各自时间戳粒度换算
//! （系统（macOS）为纳秒、系统（Windows）为毫秒），判定只比较时长，单位
//! 分叉不进共享层。
//!
//! 判定达标的拖选释放把按压与释放两个事件时间（毫秒）记进本模块的最近拖
//! 选时刻槽：同一平台事件时钟的消费者据此判断别的系统事件是发生在最近一
//! 次划词之前还是之后。同钟先后判定随槽供给（剪贴板哨兵的新鲜度门与主选
//! 区覆盖门各经共享谓词取用）：时间差按毫秒回绕规则比先后（同一时钟 49.7
//! 天回绕一周内的标准比较），拖选槽缺席、变化时刻缺席或两者同刻都不判
//! 旧——读不到事实不设门。跨时钟的事实不可进此判定。
//!
//! 两条谓词方向相反，口径一致：剪贴板的新鲜度门判“变化早于释放”（真=
//! 陈旧=抑制），主选区的覆盖门判“变化不早于按压再让过一个双击间隔”（真
//! =本次手势=采纳）——双击选词加拖拽扩展的首次占归属落在前半击（按压之
//! 前一个双击间隔内），余量只让到间隔为止，更早的陈旧选区仍判出界。哨兵
//! 的观察门是两者的合成：变化早于释放，或不落在本次手势的覆盖窗内，都算
//! 迟到观察（覆盖窗不会放回释放窗放行的迟到变化，只可能多抑制）；没有同
//! 钟变更计数的平台传缺席时刻，两支一并放行。

use std::fmt::Debug;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, bounded};

use gloss_core::log::{debug, info, thread, warn};
use gloss_core::model::ScreenPoint;
use gloss_core::ports::SelectionGestureSource;

const DRAG_THRESHOLD: f64 = 12.0;

const MIN_PRESS: Duration = Duration::from_millis(150);

const QUEUE_CAPACITY: usize = 256;

const PRIMARY_COVERAGE_MARGIN_MS: u32 = 400;

static LAST_DRAG_RELEASE_MS: AtomicU64 = AtomicU64::new(0);

static LAST_DRAG_PRESS_MS: AtomicU64 = AtomicU64::new(0);

pub(crate) fn last_drag_release_ms() -> Option<u64> {
    match LAST_DRAG_RELEASE_MS.load(Ordering::Relaxed) {
        0 => None,
        ms => Some(ms),
    }
}

pub(crate) fn last_drag_press_ms() -> Option<u64> {
    match LAST_DRAG_PRESS_MS.load(Ordering::Relaxed) {
        0 => None,
        ms => Some(ms),
    }
}

pub(crate) fn clipboard_image_predates_last_drag(change_ms: Option<u32>) -> bool {
    let Some(drag) = last_drag_release_ms() else {
        return false;
    };
    let Ok(drag) = u32::try_from(drag) else {
        return false;
    };
    let Some(change) = change_ms else {
        return false;
    };
    drag != 0 && drag != change && drag.wrapping_sub(change) < 1 << 31
}

pub(crate) fn primary_selection_covers_last_drag(change_ms: Option<u32>) -> bool {
    let Some(press) = last_drag_press_ms() else {
        return true;
    };
    let Ok(press) = u32::try_from(press) else {
        return true;
    };
    let Some(change) = change_ms else {
        return true;
    };
    change.wrapping_sub(press.wrapping_sub(PRIMARY_COVERAGE_MARGIN_MS)) < 1 << 31
}

pub(crate) fn clipboard_image_observation_is_stale(change_ms: Option<u32>) -> bool {
    clipboard_image_predates_last_drag(change_ms) || !primary_selection_covers_last_drag(change_ms)
}

fn record_drag_gesture(press: Duration, release: Duration) {
    LAST_DRAG_PRESS_MS.store(
        u64::try_from(press.as_millis()).unwrap_or(0),
        Ordering::Relaxed,
    );
    LAST_DRAG_RELEASE_MS.store(
        u64::try_from(release.as_millis()).unwrap_or(0),
        Ordering::Relaxed,
    );
}

#[cfg(test)]
pub(crate) fn set_last_drag_release_ms_for_test(ms: u64) {
    LAST_DRAG_RELEASE_MS.store(ms, Ordering::Relaxed);
}

#[cfg(test)]
pub(crate) fn set_last_drag_press_ms_for_test(ms: u64) {
    LAST_DRAG_PRESS_MS.store(ms, Ordering::Relaxed);
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonEvent {
    pub action: LeftButton,
    pub pos: (f64, f64),
    pub time: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftButton {
    Pressed,
    Released,
}

pub type Sink = Box<dyn Fn(ButtonEvent)>;

#[derive(Default)]
struct GestureDetector {
    press: Option<Press>,
    qualified: Option<QualifiedDrag>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Press {
    pos: (f64, f64),
    time: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct QualifiedDrag {
    press: Duration,
    release: Duration,
}

impl GestureDetector {
    fn poll(&mut self, events: &Receiver<ButtonEvent>) -> Vec<(f64, f64)> {
        let mut fired = Vec::new();
        while let Ok(event) = events.try_recv() {
            if let Some(pos) = self.feed(event) {
                fired.push(pos);
            }
        }
        if let Some(drag) = self.qualified.take() {
            record_drag_gesture(drag.press, drag.release);
        }
        fired
    }

    fn feed(&mut self, event: ButtonEvent) -> Option<(f64, f64)> {
        match (event.action, self.press) {
            (LeftButton::Pressed, _) => {
                self.press = Some(Press {
                    pos: event.pos,
                    time: event.time,
                });
                None
            }
            (LeftButton::Released, Some(start)) => {
                self.press = None;
                let dx = event.pos.0 - start.pos.0;
                let dy = event.pos.1 - start.pos.1;
                let held = event.time.saturating_sub(start.time);
                let qualified =
                    held >= MIN_PRESS && dx * dx + dy * dy > DRAG_THRESHOLD * DRAG_THRESHOLD;
                if qualified {
                    self.qualified = Some(QualifiedDrag {
                        press: start.time,
                        release: event.time,
                    });
                }
                qualified.then_some(event.pos)
            }
            (LeftButton::Released, None) => None,
        }
    }
}

pub struct MouseSource {
    events: Receiver<ButtonEvent>,
    detector: GestureDetector,
}

impl MouseSource {
    pub(crate) fn spawn_listening<C, R, H, E>(create: C, run: R) -> (Option<Self>, Arc<AtomicBool>)
    where
        C: FnOnce(Sink) -> Result<H, E> + Send + 'static,
        R: FnOnce(H) + Send + 'static,
        H: 'static,
        E: Debug + Send + 'static,
    {
        let degraded = Arc::new(AtomicBool::new(false));
        let events = spawn_tap(Arc::clone(&degraded), create, run);
        (
            events.map(|events| Self {
                events,
                detector: GestureDetector::default(),
            }),
            degraded,
        )
    }
}

impl SelectionGestureSource for MouseSource {
    fn poll(&mut self) -> Vec<ScreenPoint> {
        self.detector
            .poll(&self.events)
            .into_iter()
            .map(|(x, y)| ScreenPoint::new(x.round() as i32, y.round() as i32))
            .collect()
    }
}

pub(crate) fn spawn_tap<P, C, R, H, E>(
    degraded: Arc<AtomicBool>,
    create: C,
    run: R,
) -> Option<Receiver<P>>
where
    P: Send + 'static,
    C: FnOnce(Box<dyn Fn(P)>) -> Result<H, E> + Send + 'static,
    R: FnOnce(H) + Send + 'static,
    H: 'static,
    E: Debug + Send + 'static,
{
    let (tx, rx) = bounded(QUEUE_CAPACITY);
    let (created_tx, created_rx) = bounded::<Result<(), E>>(1);
    let spawned: Result<JoinHandle<()>, _> = std::thread::Builder::new()
        .name("gloss-mouse-tap".into())
        .spawn(move || tap_loop(tx, created_tx, degraded, create, run));
    match spawned {
        Ok(_join) => match created_rx.recv() {
            Ok(Ok(())) => Some(rx),
            Ok(Err(err)) => {
                warn!(
                    thread = thread::MOUSE_TAP,
                    error = ?err,
                    "mouse tap creation failed, selection gesture disabled"
                );
                None
            }
            Err(_) => {
                warn!(
                    thread = thread::MOUSE_TAP,
                    "mouse tap thread vanished before reporting creation"
                );
                None
            }
        },
        Err(err) => {
            warn!(
                thread = thread::MOUSE_TAP,
                error = %err,
                "failed to spawn mouse tap thread, selection gesture disabled"
            );
            None
        }
    }
}

fn tap_loop<P, C, R, H, E>(
    tx: Sender<P>,
    created_tx: Sender<Result<(), E>>,
    degraded: Arc<AtomicBool>,
    create: C,
    run: R,
) where
    P: Send + 'static,
    C: FnOnce(Box<dyn Fn(P)>) -> Result<H, E> + Send + 'static,
    R: FnOnce(H) + Send + 'static,
    H: 'static,
    E: Send + 'static,
{
    let sink: Box<dyn Fn(P)> = Box::new(move |event: P| {
        #[allow(clippy::let_underscore_must_use)]
        let _ = catch_unwind(AssertUnwindSafe(|| {
            if tx.try_send(event).is_err() {
                debug!(
                    thread = thread::MOUSE_TAP,
                    "mouse event queue full, event dropped"
                );
            }
        }));
    });
    match create(sink) {
        Ok(handle) => {
            drop(created_tx.send(Ok(())));
            run(handle);
            degraded.store(true, Ordering::Relaxed);
            info!(thread = thread::MOUSE_TAP, "mouse listener stopped");
        }
        Err(err) => {
            drop(created_tx.send(Err(err)));
        }
    }
}

#[cfg(test)]
pub(crate) static SLOT_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;
    use crossbeam_channel::unbounded;

    fn pressed(pos: (f64, f64), at: Duration) -> ButtonEvent {
        ButtonEvent {
            action: LeftButton::Pressed,
            pos,
            time: at,
        }
    }

    fn released(pos: (f64, f64), at: Duration) -> ButtonEvent {
        ButtonEvent {
            action: LeftButton::Released,
            pos,
            time: at,
        }
    }

    fn secs(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    #[test]
    fn drag_release_emits_selection() {
        let mut detector = GestureDetector::default();
        assert_eq!(detector.feed(pressed((10.0, 10.0), secs(1))), None);
        assert_eq!(
            detector.feed(released(
                (140.0, 30.0),
                secs(1) + Duration::from_millis(400)
            )),
            Some((140.0, 30.0))
        );
    }

    #[test]
    fn plain_click_and_jitter_do_not_trigger() {
        let mut detector = GestureDetector::default();
        assert_eq!(detector.feed(pressed((10.0, 10.0), secs(1))), None);
        assert_eq!(
            detector.feed(released((10.0, 10.0), secs(1) + Duration::from_millis(400))),
            None,
            "no displacement, no gesture even with a long press"
        );

        assert_eq!(detector.feed(pressed((50.0, 50.0), secs(1))), None);
        assert_eq!(
            detector.feed(released((56.0, 55.0), secs(1) + Duration::from_millis(400))),
            None,
            "jitter below threshold"
        );
    }

    #[test]
    fn flick_shorter_than_the_minimum_press_is_filtered() {
        let mut detector = GestureDetector::default();
        let press = secs(2);
        assert_eq!(detector.feed(pressed((10.0, 10.0), press)), None);
        assert_eq!(
            detector.feed(released((140.0, 30.0), press + Duration::from_millis(10))),
            None,
            "a 10ms flick with ample displacement must not fire"
        );
    }

    #[test]
    fn a_judged_drag_release_stamps_the_clock_slot_and_a_click_does_not() {
        let _guard = SLOT_LOCK.lock().unwrap();
        set_last_drag_release_ms_for_test(0);
        set_last_drag_press_ms_for_test(0);
        let (tx, rx) = unbounded();
        let mut source = MouseSource {
            events: rx,
            detector: GestureDetector::default(),
        };

        tx.send(pressed((10.0, 10.0), secs(1))).unwrap();
        tx.send(released(
            (140.0, 30.0),
            secs(1) + Duration::from_millis(400),
        ))
        .unwrap();
        assert_eq!(source.poll().len(), 1);
        assert_eq!(
            last_drag_release_ms(),
            Some(1400),
            "the qualifying release time lands in the slot in milliseconds"
        );
        assert_eq!(
            last_drag_press_ms(),
            Some(1000),
            "the gesture's own press time lands beside it"
        );

        tx.send(pressed((10.0, 10.0), secs(2))).unwrap();
        tx.send(released((10.0, 10.0), secs(2) + Duration::from_millis(400)))
            .unwrap();
        assert!(source.poll().is_empty(), "a plain click is not a gesture");
        assert_eq!(
            last_drag_release_ms(),
            Some(1400),
            "a click must not move the last-drag clock slot"
        );
        assert_eq!(
            last_drag_press_ms(),
            Some(1000),
            "a click must not move the press slot either"
        );

        set_last_drag_release_ms_for_test(0);
        set_last_drag_press_ms_for_test(0);
    }

    #[test]
    fn the_freshness_predicate_compares_same_clock_timestamps_with_wrap() {
        let _guard = SLOT_LOCK.lock().unwrap();
        set_last_drag_release_ms_for_test(0);
        assert!(
            !clipboard_image_predates_last_drag(Some(400)),
            "no drag record means no gate"
        );

        LAST_DRAG_RELEASE_MS.store(600, Ordering::Relaxed);
        assert!(
            !clipboard_image_predates_last_drag(None),
            "a missing change clock opens the gate"
        );
        assert!(
            !clipboard_image_predates_last_drag(Some(600)),
            "an equal timestamp defers to the fire"
        );
        assert!(
            clipboard_image_predates_last_drag(Some(400)),
            "a drag after the change makes the copy stale"
        );
        assert!(
            !clipboard_image_predates_last_drag(Some(700)),
            "a change after the drag is fresh"
        );
        assert!(
            clipboard_image_predates_last_drag(Some(u32::MAX - 10)),
            "the comparison wraps with the platform clock"
        );
        set_last_drag_release_ms_for_test(0);
    }

    #[test]
    fn the_primary_coverage_predicate_adopts_changes_since_the_press() {
        let _guard = SLOT_LOCK.lock().unwrap();
        set_last_drag_press_ms_for_test(0);
        assert!(
            primary_selection_covers_last_drag(None),
            "no drag record means no gate"
        );
        assert!(
            primary_selection_covers_last_drag(Some(7)),
            "a missing press clock opens the gate, the read is never declined \
             for a missing fact"
        );

        set_last_drag_press_ms_for_test(2000);
        assert!(
            primary_selection_covers_last_drag(None),
            "a missing change clock opens the gate"
        );
        assert!(
            primary_selection_covers_last_drag(Some(2000)),
            "a claim at the press itself is this gesture's selection"
        );
        assert!(
            primary_selection_covers_last_drag(Some(2500)),
            "a claim after the press is fresh"
        );
        assert!(
            primary_selection_covers_last_drag(Some(1600)),
            "a claim within the double-click margin before the press is the \
             word picked by the first click of an extend drag"
        );
        assert!(
            !primary_selection_covers_last_drag(Some(1599)),
            "a claim older than the margin reads as a stale selection"
        );
        assert!(
            !primary_selection_covers_last_drag(Some(u32::MAX - 10)),
            "the comparison wraps with the server clock"
        );
        set_last_drag_press_ms_for_test(0);
    }

    #[test]
    fn the_observation_gate_compounds_the_two_clocks() {
        let _guard = SLOT_LOCK.lock().unwrap();
        set_last_drag_release_ms_for_test(0);
        set_last_drag_press_ms_for_test(0);
        assert!(
            !clipboard_image_observation_is_stale(None),
            "absent clocks on both sides keep the gate open"
        );

        set_last_drag_release_ms_for_test(1000);
        set_last_drag_press_ms_for_test(500);
        assert!(
            clipboard_image_observation_is_stale(Some(400)),
            "a change before the gesture window is a stale observation"
        );
        assert!(
            !clipboard_image_observation_is_stale(Some(1100)),
            "a change after the release is fresh"
        );
        assert!(
            !clipboard_image_observation_is_stale(Some(1000)),
            "an equal timestamp defers to the fire"
        );
        assert!(
            clipboard_image_observation_is_stale(Some(600)),
            "a change during the drag still predates the release"
        );
        set_last_drag_release_ms_for_test(0);
        set_last_drag_press_ms_for_test(0);
    }

    #[test]
    fn press_duration_is_observed_at_the_boundary() {
        let mut detector = GestureDetector::default();
        let press = secs(3);
        assert_eq!(detector.feed(pressed((0.0, 0.0), press)), None);
        assert_eq!(
            detector.feed(released(
                (200.0, 0.0),
                press + MIN_PRESS - Duration::from_nanos(1)
            )),
            None,
            "one nanosecond short of the floor stays filtered"
        );

        let mut detector = GestureDetector::default();
        assert_eq!(detector.feed(pressed((0.0, 0.0), press)), None);
        assert_eq!(
            detector.feed(released(
                (200.0, 0.0),
                press + MIN_PRESS - Duration::from_millis(1)
            )),
            None,
            "one millisecond short of the floor stays filtered"
        );

        let mut detector = GestureDetector::default();
        assert_eq!(detector.feed(pressed((0.0, 0.0), press)), None);
        assert_eq!(
            detector.feed(released((200.0, 0.0), press + MIN_PRESS)),
            Some((200.0, 0.0)),
            "exactly the floor counts as a deliberate drag"
        );
    }

    #[test]
    fn displacement_comes_from_the_events_themselves() {
        let mut detector = GestureDetector::default();
        assert_eq!(detector.feed(pressed((100.0, 100.0), secs(1))), None);
        assert_eq!(
            detector.feed(released(
                (400.0, 100.0),
                secs(1) + Duration::from_millis(400)
            )),
            Some((400.0, 100.0)),
            "release position is the release event's own position"
        );
    }

    #[test]
    fn state_resets_after_each_gesture() {
        let mut detector = GestureDetector::default();
        assert_eq!(detector.feed(pressed((0.0, 0.0), secs(1))), None);
        assert_eq!(
            detector.feed(released((200.0, 0.0), secs(1) + Duration::from_millis(400))),
            Some((200.0, 0.0))
        );
        assert_eq!(detector.feed(pressed((500.0, 500.0), secs(1))), None);
        assert_eq!(
            detector.feed(released(
                (700.0, 500.0),
                secs(1) + Duration::from_millis(800)
            )),
            Some((700.0, 500.0))
        );
    }

    #[test]
    fn stray_events_are_ignored() {
        let mut detector = GestureDetector::default();
        assert_eq!(detector.feed(released((1.0, 1.0), secs(1))), None);
        assert_eq!(detector.feed(pressed((0.0, 0.0), secs(1))), None);
        assert_eq!(detector.feed(pressed((100.0, 100.0), secs(1))), None);
        assert_eq!(
            detector.feed(released(
                (200.0, 100.0),
                secs(1) + Duration::from_millis(400)
            )),
            Some((200.0, 100.0))
        );
    }

    #[test]
    fn poll_drains_channel_through_state_machine() {
        let _guard = SLOT_LOCK.lock().unwrap();
        set_last_drag_release_ms_for_test(0);
        set_last_drag_press_ms_for_test(0);
        let (tx, rx) = unbounded::<ButtonEvent>();
        let mut detector = GestureDetector::default();
        tx.send(pressed((0.0, 0.0), secs(1))).unwrap();
        tx.send(released((100.0, 0.0), secs(1) + Duration::from_millis(400)))
            .unwrap();
        assert_eq!(detector.poll(&rx), vec![(100.0, 0.0)]);
        assert!(detector.poll(&rx).is_empty(), "drained queue stays empty");
        set_last_drag_release_ms_for_test(0);
        set_last_drag_press_ms_for_test(0);
    }

    #[test]
    fn a_failed_creation_leaves_the_source_absent_and_the_flag_cold() {
        let (source, degraded) = MouseSource::spawn_listening(
            |_sink: Sink| -> Result<(), &'static str> { Err("synthetic failure") },
            |_handle: ()| {},
        );
        assert!(source.is_none(), "a failed creation yields no source");
        assert!(
            !degraded.load(Ordering::Relaxed),
            "startup failure must not set the mid-run flag"
        );
    }

    #[test]
    fn events_beyond_the_queue_capacity_are_dropped_without_blocking() {
        let _guard = SLOT_LOCK.lock().unwrap();
        set_last_drag_release_ms_for_test(0);
        set_last_drag_press_ms_for_test(0);
        let gestures = QUEUE_CAPACITY / 2;
        let (source, _degraded) = MouseSource::spawn_listening(
            move |sink: Sink| -> Result<(), ()> {
                for i in 0..=gestures {
                    let x = i as f64;
                    sink(pressed((x, 0.0), secs(1)));
                    sink(released(
                        (x + 100.0, 0.0),
                        secs(1) + Duration::from_millis(400),
                    ));
                }
                Ok(())
            },
            |_handle: ()| {},
        );
        let mut source = source.expect("the synthetic creation must succeed");
        assert_eq!(
            source.poll().len(),
            gestures,
            "capacity holds whole gesture pairs; the overflowing pair is dropped"
        );
        set_last_drag_release_ms_for_test(0);
        set_last_drag_press_ms_for_test(0);
        assert!(source.poll().is_empty(), "the overflow stays dropped");
    }
}
