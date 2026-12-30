//! 选区停顿触发源：系统（Linux）Wayland 档的绑定。订阅无障碍总线的选区
//! 变更事件，同一来源停顿满静默窗口后触发一次，产出浮层锚点坐标。
//!
//! 流程按方案 5.3 与先行实测（S4）落定：事件载荷不带选区起止（两个整数
//! 为零、数据为空串），来源只凭信号的连接名与对象路径识别；收到即记录来
//! 源与时刻，并按连接名查总线对端进程号——进程号按连接名缓存，每条连接
//! 至多查询一次，查不到的连接视作外部来源；进程号顺路喂给场景探针的来源
//! 记录入口（移植方案 5.7：Wayland 档的前台应用取最近一次选区事件的来源
//! 应用，由监听线程把来源的进程名与是否自身写进共享槽，探针只读），自身
//! 连接的事件记槽不触发；拖选中的事件洪峰靠“同源只留最后一次”合并，监
//! 听线程只做事件搬运与来源记录（照搬共享按钮事件的回调形状），停顿合并
//! 与触发判定在平台事件线程的轮询侧完成——与拖选判定的轮询形状对齐，监
//! 听线程与事件线程就此隔离。
//! 停顿满静默窗口（250 毫秒，先行实测有余量）后按序取选中数、起止偏移与
//! 文本：零选区、起止相等、超共享选区字节上限或空文本都视作折叠点击或退
//! 化选区，不触发；锚点只取来源控件的外接矩形右下角，字符外接矩形在新版
//! 控件工具包取不到（先行实测），控件矩形是唯一可用锚点，不做控件到顶层
//! 窗口的上溯；矩形取不到不触发并记一条日志（多显示器与分数缩放下的锚点
//! 失配走同一条缝）。每次触发至多四次总线调用（取选中数、取选区、取文
//! 本、取控件矩形），外加按连接名查进程号一次（缓存后复用），整体墙钟对
//! 齐共享读等待预算（预算常量单源开放，本模块不另设同义值）。
//!
//! 监听线程复用共享监听脚手架（common/gesture）的监听装配入口
//! （spawn_tap）：线程名、有界队列、恐慌屏障、降级标志与创建相同步握手
//! 零改动，载荷为本模块的停顿事件（来源加时刻）。连接、登记与信号解码收
//! 口无障碍协议底座（dbus/atspi）；总线缺席或订阅失败时提供方如实缺席并
//! 留警告痕，降级标志保持冷——启动失败与运行中失效的语义随脚手架（运行
//! 中失效，即总线断开，才异步置位标志）。
//!
//! 第一层测试不需要真总线：停顿合并与触发判定是纯逻辑（合成时刻驱动，计
//! 时断言不进普通测试）；自身过滤用注入的进程号解析闭包压出；来源记录用
//! 注入的记录闭包压出（生产接线写场景探针的共享槽，测试收进信道断言，全
//! 局槽位不出现在任何测试断言里）；订阅端到端架在进程内假树上，假服务按
//! 实测信号形状广播选区事件，锚点行为以协议调用计数与假矩形锁定。

use std::collections::HashMap;
use std::sync::{Arc, atomic::AtomicBool};
use std::time::{Duration, Instant};

use crossbeam_channel::Receiver;
use gloss_core::log::{thread, warn};
use gloss_core::model::{GlossError, ScreenPoint};
use gloss_core::ports::SelectionGestureSource;
use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;

use crate::common::composite::READ_WAIT_BUDGET;
use crate::common::gesture::spawn_tap;
use crate::common::image::MAX_SELECTION_BYTES;
use crate::linux::dbus::atspi as protocol;
use crate::linux::scene;

const SILENCE_WINDOW: Duration = Duration::from_millis(250);

const FIRE_WALL: Duration = READ_WAIT_BUDGET.saturating_sub(protocol::METHOD_TIMEOUT);

#[derive(Debug)]
pub(super) struct PauseEvent {
    source: protocol::Node,
    at: Instant,
}

pub(super) struct PauseSource {
    events: Receiver<PauseEvent>,
    detector: PauseDetector,
}

impl PauseSource {
    pub(super) fn spawn() -> (Option<Self>, Arc<AtomicBool>) {
        Self::spawn_on(None)
    }

    fn spawn_on(builder: Option<Builder<'static>>) -> (Option<Self>, Arc<AtomicBool>) {
        Self::spawn_on_with(builder, Box::new(scene::record_source_app))
    }

    fn spawn_on_with(
        builder: Option<Builder<'static>>,
        scene: SceneRecorder,
    ) -> (Option<Self>, Arc<AtomicBool>) {
        let degraded = Arc::new(AtomicBool::new(false));
        let events = spawn_tap(
            Arc::clone(&degraded),
            |sink| created_with(builder, sink, scene),
            run,
        );
        let source = events.map(|events| Self {
            events,
            detector: PauseDetector::default(),
        });
        (source, degraded)
    }

    #[cfg(test)]
    pub(super) fn from_receiver(events: Receiver<PauseEvent>) -> Self {
        Self {
            events,
            detector: PauseDetector::default(),
        }
    }

    #[cfg(test)]
    fn events(&self) -> &Receiver<PauseEvent> {
        &self.events
    }
}

impl SelectionGestureSource for PauseSource {
    fn poll(&mut self) -> Vec<ScreenPoint> {
        self.poll_with(Instant::now(), fire)
    }
}

impl PauseSource {
    fn poll_with(
        &mut self,
        now: Instant,
        fire: impl FnMut(protocol::Node) -> Option<ScreenPoint>,
    ) -> Vec<ScreenPoint> {
        while let Ok(event) = self.events.try_recv() {
            self.detector.offer(event);
        }
        self.detector
            .due(now)
            .into_iter()
            .filter_map(fire)
            .collect()
    }
}

#[derive(Debug, Default)]
struct PauseDetector {
    pending: Vec<(protocol::Node, Instant)>,
}

impl PauseDetector {
    fn offer(&mut self, event: PauseEvent) {
        match self
            .pending
            .iter_mut()
            .find(|(source, _)| *source == event.source)
        {
            Some(slot) => slot.1 = event.at,
            None => self.pending.push((event.source, event.at)),
        }
    }

    fn due(&mut self, now: Instant) -> Vec<protocol::Node> {
        let mut due: Vec<(Instant, protocol::Node)> = Vec::new();
        self.pending.retain(|(source, at)| {
            if now.saturating_duration_since(*at) >= SILENCE_WINDOW {
                due.push((*at, source.clone()));
                false
            } else {
                true
            }
        });
        due.sort();
        due.into_iter().map(|(_, source)| source).collect()
    }
}

struct ListenHandle {
    subscription: protocol::Subscription,
    sink: Box<dyn Fn(PauseEvent)>,
    own: OwnFilter,
    scene: SceneRecorder,
}

type SceneRecorder = Box<dyn Fn(Option<u32>, bool) + Send>;

fn created_with(
    builder: Option<Builder<'static>>,
    sink: Box<dyn Fn(PauseEvent)>,
    scene: SceneRecorder,
) -> Result<ListenHandle, GlossError> {
    let subscription = protocol::subscribe_selection(builder)?;
    let connection = subscription.connection().clone();
    Ok(ListenHandle {
        own: OwnFilter::with_resolver(std::process::id(), move |bus| {
            protocol::process_id(&connection, bus).unwrap_or(None)
        }),
        subscription,
        sink,
        scene,
    })
}

fn run(mut handle: ListenHandle) {
    loop {
        match handle.subscription.next() {
            Some(protocol::SelectionSignal::From(source)) => {
                let (pid, is_own) = handle.own.resolve(&source.bus);
                (handle.scene)(pid, is_own);
                if is_own {
                    continue;
                }
                (handle.sink)(PauseEvent {
                    source,
                    at: Instant::now(),
                });
            }
            Some(protocol::SelectionSignal::Ignored) => {}
            None => break,
        }
    }
}

type ResolvePid = Box<dyn FnMut(&str) -> Option<u32> + Send>;

struct OwnFilter {
    own: u32,
    by_bus: HashMap<String, Option<u32>>,
    resolve: ResolvePid,
}

impl OwnFilter {
    fn with_resolver(own: u32, resolve: impl FnMut(&str) -> Option<u32> + Send + 'static) -> Self {
        Self {
            own,
            by_bus: HashMap::new(),
            resolve: Box::new(resolve),
        }
    }

    fn resolve(&mut self, bus: &str) -> (Option<u32>, bool) {
        let process = self
            .by_bus
            .entry(bus.to_owned())
            .or_insert_with(|| (self.resolve)(bus));
        (*process, *process == Some(self.own))
    }
}

struct FireBudget {
    deadline: Instant,
}

impl FireBudget {
    fn fresh() -> Self {
        Self {
            deadline: Instant::now() + FIRE_WALL,
        }
    }

    fn connect_deadline(&self) -> Instant {
        let cap = Instant::now() + protocol::CONNECT_TIMEOUT;
        if cap < self.deadline {
            cap
        } else {
            self.deadline
        }
    }

    fn open(&self) -> bool {
        Instant::now() < self.deadline
    }
}

fn fire(source: protocol::Node) -> Option<ScreenPoint> {
    fire_on(None, source)
}

fn fire_on(builder: Option<Builder<'static>>, source: protocol::Node) -> Option<ScreenPoint> {
    let budget = FireBudget::fresh();
    let deadline = budget.connect_deadline();
    match protocol::with_bus(builder, deadline, |connection| {
        anchor(connection, &source, &budget)
    }) {
        Ok(Some(point)) => Some(point),
        Ok(None) => None,
        Err(err) => {
            warn!(
                thread = thread::EVENT,
                error = %err,
                "selection pause anchor unavailable, no trigger"
            );
            None
        }
    }
}

fn anchor(
    connection: &Connection,
    source: &protocol::Node,
    budget: &FireBudget,
) -> Result<Option<ScreenPoint>, GlossError> {
    if !budget.open() {
        return Ok(None);
    }
    if protocol::selection_count(connection, source)? <= 0 {
        return Ok(None);
    }
    if !budget.open() {
        return Ok(None);
    }
    let (start, end) = protocol::selection_range(connection, source)?;
    if start == end {
        return Ok(None);
    }
    let (start, end) = (start.min(end), start.max(end));
    if (end - start) as usize > MAX_SELECTION_BYTES {
        return Ok(None);
    }
    if !budget.open() {
        return Ok(None);
    }
    if protocol::text(connection, source, start, end)?.is_empty() {
        return Ok(None);
    }
    if !budget.open() {
        return Ok(None);
    }
    let (x, y, width, height) = protocol::extents(connection, source)?;
    Ok(Some(ScreenPoint::new(x + width, y + height)))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use crossbeam_channel::{Receiver, unbounded};
    use gloss_core::log::capture;
    use zbus::zvariant::Value;

    use super::protocol::fake::{self, Node as FakeNode, Tree};
    use super::*;

    const SOURCE_PATH: &str = fake::TEXT_NODE;

    fn pause(bus: &str, path: &str, at: Instant) -> PauseEvent {
        PauseEvent {
            source: protocol::Node::new(bus, path),
            at,
        }
    }

    fn base() -> Instant {
        Instant::now()
    }

    fn point(x: i32, y: i32) -> Option<ScreenPoint> {
        Some(ScreenPoint::new(x, y))
    }

    #[test]
    fn the_same_source_keeps_only_the_latest_arrival() {
        let start = base();
        let mut detector = PauseDetector::default();
        detector.offer(pause(":1.1", SOURCE_PATH, start));
        detector.offer(pause(
            ":1.1",
            SOURCE_PATH,
            start + Duration::from_millis(50),
        ));
        assert!(
            detector
                .due(start + SILENCE_WINDOW - Duration::from_millis(1))
                .is_empty(),
            "the first arrival was replaced, the window restarts at the latest"
        );
        assert_eq!(
            detector.due(start + Duration::from_millis(50) + SILENCE_WINDOW),
            vec![protocol::Node::new(":1.1", SOURCE_PATH)],
            "the merged source fires exactly once at its latest silence"
        );
        assert!(
            detector
                .due(start + Duration::from_millis(50) + SILENCE_WINDOW + Duration::from_secs(1))
                .is_empty(),
            "a fired slot is consumed, it never fires twice"
        );
    }

    #[test]
    fn independent_sources_pause_and_fire_in_arrival_order() {
        let start = base();
        let mut detector = PauseDetector::default();
        detector.offer(pause(":1.1", SOURCE_PATH, start));
        detector.offer(pause(
            ":1.2",
            "/other/path",
            start + Duration::from_millis(40),
        ));
        assert_eq!(
            detector.due(start + SILENCE_WINDOW + Duration::from_millis(10)),
            vec![protocol::Node::new(":1.1", SOURCE_PATH)],
            "only the first source went silent, the second stays armed"
        );
        assert_eq!(
            detector.due(start + Duration::from_millis(40) + SILENCE_WINDOW),
            vec![protocol::Node::new(":1.2", "/other/path")],
            "each source owns its own pause window"
        );
        assert!(
            detector.due(start + Duration::from_secs(60)).is_empty(),
            "both slots consumed"
        );
    }

    #[test]
    fn poll_returns_anchors_for_due_sources_only() {
        let start = base();
        let (sender, receiver) = unbounded();
        let mut source = PauseSource::from_receiver(receiver);
        sender
            .send(pause(":1.1", SOURCE_PATH, start))
            .expect("queue the due source");
        sender
            .send(pause(
                ":1.2",
                SOURCE_PATH,
                start + Duration::from_millis(40),
            ))
            .expect("queue the young source");
        let mut fired = Vec::new();
        let anchors =
            source.poll_with(start + SILENCE_WINDOW + Duration::from_millis(10), |node| {
                fired.push(node);
                point(7, 9)
            });
        assert_eq!(
            anchors,
            vec![ScreenPoint::new(7, 9)],
            "exactly the due source turns into an anchor"
        );
        assert_eq!(
            fired,
            vec![protocol::Node::new(":1.1", SOURCE_PATH)],
            "the young source stays armed for the next poll"
        );
        let mut settled = Vec::new();
        let anchors =
            source.poll_with(start + Duration::from_millis(40) + SILENCE_WINDOW, |node| {
                settled.push(node);
                point(8, 8)
            });
        assert_eq!(
            anchors,
            vec![ScreenPoint::new(8, 8)],
            "the second source fires once its own window elapses"
        );
        assert_eq!(settled, vec![protocol::Node::new(":1.2", SOURCE_PATH)]);
        assert!(
            source
                .poll_with(start + Duration::from_secs(60), |_| None)
                .is_empty(),
            "the drained queue polls to nothing"
        );
    }

    fn resolver(map: HashMap<String, Option<u32>>) -> OwnFilter {
        OwnFilter::with_resolver(4242, move |bus| map.get(bus).copied().flatten())
    }

    fn sceneless() -> SceneRecorder {
        Box::new(|_, _| {})
    }

    fn scene_recorder() -> (SceneRecorder, Receiver<(Option<u32>, bool)>) {
        let (sender, receiver) = unbounded();
        (
            Box::new(move |pid, is_self| {
                if sender.send((pid, is_self)).is_err() {
                    warn!(
                        thread = thread::MOUSE_TAP,
                        "the scene record receiver is gone, the record is dropped"
                    );
                }
            }),
            receiver,
        )
    }

    #[test]
    fn a_connection_matching_the_own_process_resolves_as_own() {
        let mut filter = resolver(HashMap::from([(":1.1".to_owned(), Some(4242))]));
        assert!(
            filter.resolve(":1.1").1,
            "the connection that owns this process must be flagged own"
        );
    }

    #[test]
    fn the_process_id_lookup_is_cached_per_connection() {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = Arc::clone(&calls);
        let mut filter = OwnFilter::with_resolver(4242, move |bus| {
            if bus == ":1.1" {
                counter.fetch_add(1, Ordering::Relaxed);
                Some(7)
            } else {
                None
            }
        });
        assert!(!filter.resolve(":1.1").1, "a foreign connection passes");
        assert!(
            !filter.resolve(":1.1").1,
            "the same connection passes again"
        );
        assert_eq!(
            calls.load(Ordering::Relaxed),
            1,
            "the pid query runs once per connection name, never per event"
        );
    }

    #[test]
    fn an_unresolvable_connection_is_treated_as_foreign() {
        let mut filter = resolver(HashMap::from([(":1.9".to_owned(), None)]));
        let (pid, is_own) = filter.resolve(":1.9");
        assert_eq!(pid, None, "no pid leaves the scene record without a name");
        assert!(
            !is_own,
            "a pid that cannot be resolved must never be mistaken for this process"
        );
    }

    fn selecting_tree(range: (i32, i32), text: &str, rect: Option<(i32, i32, i32, i32)>) -> Tree {
        let mut node = FakeNode::new().selecting(range, text);
        if let Some(rect) = rect {
            node = node.extents(rect);
        }
        fake::serve(vec![(SOURCE_PATH, node)], HashMap::new(), &[])
    }

    fn anchor_of(tree: &Tree) -> Option<ScreenPoint> {
        fire_on(
            Some(tree.builder()),
            protocol::Node::new(fake::APP_BUS, SOURCE_PATH),
        )
    }

    #[test]
    fn a_due_pause_fires_the_control_rect_anchor() {
        let tree = selecting_tree((2, 7), "words", Some((10, 20, 300, 40)));
        assert_eq!(
            anchor_of(&tree),
            Some(ScreenPoint::new(310, 60)),
            "the anchor is the control rect's bottom right corner"
        );
        assert_eq!(tree.counts.texts(), 3, "count, range and text, in order");
        assert_eq!(tree.counts.extents(), 1, "one control rect query");
    }

    #[test]
    fn a_folded_click_is_filtered_by_the_selection_trio() {
        let tree = selecting_tree((3, 3), "words", Some((10, 20, 300, 40)));
        assert_eq!(
            anchor_of(&tree),
            None,
            "equal offsets are a folded click, no trigger"
        );
        assert_eq!(tree.counts.texts(), 2, "the text query never fires");
        assert_eq!(tree.counts.extents(), 0, "no anchor query without a range");
    }

    #[test]
    fn a_zero_selection_reports_no_trigger() {
        let tree = fake::serve(
            vec![(SOURCE_PATH, FakeNode::new().extents((10, 20, 300, 40)))],
            HashMap::new(),
            &[],
        );
        assert_eq!(
            anchor_of(&tree),
            None,
            "a source without selection entries never triggers"
        );
        assert_eq!(tree.counts.texts(), 1, "only the count query fires");
        assert_eq!(tree.counts.extents(), 0);
    }

    #[test]
    fn an_over_ceiling_range_never_queries_the_text() {
        let tree = selecting_tree((0, 300_000), "", Some((10, 20, 300, 40)));
        assert_eq!(
            anchor_of(&tree),
            None,
            "a selection over the shared byte ceiling is withheld"
        );
        assert_eq!(tree.counts.texts(), 2, "the text query never fires");
    }

    #[test]
    fn an_empty_text_selection_does_not_fire() {
        let tree = selecting_tree((0, 5), "", Some((10, 20, 300, 40)));
        assert_eq!(
            anchor_of(&tree),
            None,
            "empty text is a degenerate selection"
        );
        assert_eq!(tree.counts.extents(), 0, "no anchor without text");
    }

    #[test]
    fn a_missing_control_rect_leaves_a_trace_and_no_trigger() {
        let tree = selecting_tree((2, 7), "words", None);
        let text = capture(|| {
            assert_eq!(
                anchor_of(&tree),
                None,
                "no control rect means no anchor and no trigger"
            );
        });
        assert_eq!(tree.counts.extents(), 0);
        assert!(
            text.contains("anchor unavailable"),
            "the missing rect must leave a trace: {text}"
        );
    }

    fn wait_until(tree: &Tree, calls: usize) {
        for _ in 0..200 {
            if tree.counts.ids() >= calls {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("the subscription never processed the signal");
    }

    fn emit_from(server: &zbus::blocking::Connection, sender: Option<&str>) {
        let builder = zbus::message::Message::signal(
            SOURCE_PATH,
            protocol::EVENT_INTERFACE,
            protocol::EVENT_MEMBER,
        )
        .expect("signal builder");
        let builder = match sender {
            Some(bus) => builder.sender(bus).expect("stamped sender connection"),
            None => builder,
        };
        let message = builder
            .build(&("", 0_i32, 0_i32, Value::from("")))
            .expect("signal message");
        server.send(&message).expect("send the broadcast");
    }

    fn await_event(source: &PauseSource) -> PauseEvent {
        source
            .events()
            .recv_timeout(Duration::from_secs(5))
            .expect("the pause event reaches the queue")
    }

    #[test]
    fn a_broadcast_selection_change_reaches_the_queue_with_its_source() {
        let tree = selecting_tree((2, 7), "words", Some((10, 20, 300, 40)));
        let (builder, server) = tree.serve();
        let (source, degraded) = PauseSource::spawn_on_with(Some(builder), sceneless());
        let source = source.expect("the subscription over the fake bus succeeds");
        assert!(
            !degraded.load(Ordering::Relaxed),
            "a healthy subscription keeps the flag cold"
        );
        let server = server.recv().expect("fake bus server connection");
        emit_from(&server, Some(":1.7"));
        wait_until(&tree, 1);
        let event = await_event(&source);
        assert_eq!(
            (event.source.bus.as_str(), event.source.path.as_str()),
            (":1.7", SOURCE_PATH),
            "the pause event carries the source reference"
        );
    }

    #[test]
    fn the_own_process_is_dropped_at_receipt_and_cached_per_connection() {
        let tree = fake::serve(
            vec![(SOURCE_PATH, FakeNode::new().selecting((2, 7), "words"))],
            HashMap::from([
                (":1.7".to_owned(), std::process::id()),
                (":1.9".to_owned(), 7),
            ]),
            &[],
        );
        let (builder, server) = tree.serve();
        let (source, _degraded) = PauseSource::spawn_on_with(Some(builder), sceneless());
        let source = source.expect("the subscription over the fake bus succeeds");
        let server = server.recv().expect("fake bus server connection");
        emit_from(&server, Some(":1.7"));
        emit_from(&server, Some(":1.7"));
        emit_from(&server, Some(":1.9"));
        let event = await_event(&source);
        assert_eq!(
            event.source.bus, ":1.9",
            "the listener consumes in order, so a queued foreign event proves both own \
             events were already consumed"
        );
        assert_eq!(
            tree.counts.ids(),
            2,
            "one query for the own connection plus one for the foreign one; without the \
             cache the repeated own event would pay a second query"
        );
        assert!(
            source.events().try_recv().is_err(),
            "the own process events must be dropped at receipt, never queued"
        );
    }

    #[test]
    fn a_selection_event_records_its_source_app_for_the_scene_probe() {
        let tree = fake::serve(
            vec![(SOURCE_PATH, FakeNode::new())],
            HashMap::from([(":1.9".to_owned(), 7)]),
            &[],
        );
        let (builder, server) = tree.serve();
        let (scene, records) = scene_recorder();
        let (_source, _degraded) = PauseSource::spawn_on_with(Some(builder), scene);
        let server = server.recv().expect("fake bus server connection");
        emit_from(&server, Some(":1.9"));
        let (pid, is_self) = records
            .recv_timeout(Duration::from_secs(5))
            .expect("the source app reaches the scene record");
        assert_eq!(
            pid,
            Some(7),
            "the connection's pid feeds the scene record for the process name lookup"
        );
        assert!(
            !is_self,
            "a foreign connection is never recorded as the app itself"
        );
    }

    #[test]
    fn an_own_connection_event_records_self_but_never_reaches_the_queue() {
        let own = std::process::id();
        let tree = fake::serve(
            vec![(SOURCE_PATH, FakeNode::new())],
            HashMap::from([(":1.7".to_owned(), own)]),
            &[],
        );
        let (builder, server) = tree.serve();
        let (scene, records) = scene_recorder();
        let (source, _degraded) = PauseSource::spawn_on_with(Some(builder), scene);
        let source = source.expect("the subscription over the fake bus succeeds");
        let server = server.recv().expect("fake bus server connection");
        emit_from(&server, Some(":1.7"));
        let (pid, is_self) = records
            .recv_timeout(Duration::from_secs(5))
            .expect("an own event still feeds the scene record");
        assert_eq!(pid, Some(own), "the own connection's pid feeds the record");
        assert!(
            is_self,
            "the scene record carries whether the source is the app itself"
        );
        assert!(
            source.events().try_recv().is_err(),
            "an own event only updates the scene record, it never triggers"
        );
    }

    #[test]
    fn an_unresolvable_source_records_no_pid_for_the_scene_probe() {
        let tree = fake::serve(vec![(SOURCE_PATH, FakeNode::new())], HashMap::new(), &[]);
        let (builder, server) = tree.serve();
        let (scene, records) = scene_recorder();
        let (_source, _degraded) = PauseSource::spawn_on_with(Some(builder), scene);
        let server = server.recv().expect("fake bus server connection");
        emit_from(&server, Some(":1.8"));
        let (pid, is_self) = records
            .recv_timeout(Duration::from_secs(5))
            .expect("the record entry still fires without a resolvable pid");
        assert_eq!(
            pid, None,
            "an unresolvable connection records no pid, the slot clears"
        );
        assert!(
            !is_self,
            "a connection without a resolvable pid stays foreign by rule"
        );
    }

    #[test]
    fn a_signal_without_a_source_connection_never_reaches_the_queue() {
        let tree = selecting_tree((2, 7), "words", Some((10, 20, 300, 40)));
        let (builder, server) = tree.serve();
        let (source, _degraded) = PauseSource::spawn_on_with(Some(builder), sceneless());
        let source = source.expect("the subscription over the fake bus succeeds");
        let server = server.recv().expect("fake bus server connection");
        emit_from(&server, None);
        emit_from(&server, Some(":1.7"));
        wait_until(&tree, 1);
        let event = await_event(&source);
        assert_eq!(
            event.source.bus, ":1.7",
            "only the stamped signal passes; the sender-less one goes first on the same \
             ordered connection and must be dropped"
        );
        assert!(
            source.events().try_recv().is_err(),
            "the sender-less signal never reaches the queue"
        );
    }

    #[test]
    fn a_dead_a11y_bus_leaves_the_source_absent_with_a_cold_flag() {
        let (stream, peer) = std::os::unix::net::UnixStream::pair().expect("socket pair");
        drop(peer);
        let text = capture(|| {
            let (source, degraded) = PauseSource::spawn_on_with(
                Some(
                    zbus::blocking::connection::Builder::async_io_unix_stream(stream)
                        .p2p()
                        .method_timeout(Duration::from_secs(10)),
                ),
                sceneless(),
            );
            assert!(source.is_none(), "a dead bus yields no trigger source");
            assert!(
                !degraded.load(Ordering::Relaxed),
                "a startup failure keeps the mid-run flag cold"
            );
        });
        assert!(
            text.contains("mouse tap creation failed"),
            "the absent provider must leave a warning trace: {text}"
        );
    }
}
