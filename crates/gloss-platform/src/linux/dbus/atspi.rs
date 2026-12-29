//! 无障碍总线协议底座（系统（Linux））：总线地址解析、线程缓存连接、
//! 无障碍协议（AT-SPI）的对象面调用与选区变更事件的订阅。
//!
//! 只懂协议：地址取环境变量（AT_SPI_BUS_ADDRESS），缺席或为空则向会话总
//! 线的地址接口（org.a11y.Bus）询问；连接按线程缓存，成功的读取留存连接，失
//! 败即作废、下次读取重连，地址解析只在缓存未命中时进行；方法调用设单次
//! 时限（METHOD_TIMEOUT），连接建立设期限（CONNECT_TIMEOUT）并同读取线程
//! 单飞：悬挂对端在飞期间后续建立快速失败，滞留面至多一条派生线程（连
//! 其套接字与总线库内部线程），对端回活或进程结束前滞留。对象引用（总线名加对象路径）、调用名、状态位编码、总线
//! 对端进程号查询与文本接口的调用形状都收口本模块，取材绑定（selection）
//! 只做流程装配。旧版无障碍实现没有批量取子接口（GetChildren）时按索引
//! 逐个取子兜底，逐子经调用计费门约束，越界空引用是枚举终点、错误答复如
//! 实上抛（由绑定按枝处理）。读取在平台事件线程上调用。
//! 选区变更事件的订阅同样收口本模块：向登记处（org.a11y.atspi.Registry）
//! 登记事件名一次并挂一条信号匹配规则，事件按先行实测形状广播（两个整数
//! 为零、数据为空串，选区起止不在载荷里），解码只取发送方连接名与对象路
//! 径，形态不合（缺发送方或缺路径）的信号按忽略处理；登记失败留警告痕、
//! 匹配规则照挂。控件外接矩形（Component.GetExtents）按屏幕坐标系取整矩
//! 形，是选区停顿锚点的唯一来源（先行实测：字符外接矩形取不到）。
//!
//! 第一层测试不需要真总线：假服务架在进程内套接字对（UnixStream）上，经
//! 点对点连接对接，测试装置见文件尾的假树装置（fake），旧式与批式两
//! 种取子答复形态都可编排，假树还可按实测信号形状广播选区事件。

use std::cell::RefCell;
use std::env;
use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use gloss_core::log::{debug, thread, warn};
use gloss_core::model::GlossError;
use zbus::Address;
use zbus::MatchRule;
use zbus::blocking::Connection;
use zbus::blocking::MessageIterator;
use zbus::blocking::Proxy;
use zbus::blocking::connection::Builder;
use zbus::message::Type;
use zbus::zvariant::OwnedObjectPath;

pub(crate) const METHOD_TIMEOUT: Duration = Duration::from_millis(100);
pub(crate) const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
pub(crate) const FOCUSED_STATE: u64 = 1 << 12;
pub(crate) const SHOWING_STATE: u64 = 1 << 25;

const BUS_ADDRESS_ENV: &str = "AT_SPI_BUS_ADDRESS";
const ADDRESS_BUS_NAME: &str = "org.a11y.Bus";
const ADDRESS_PATH: &str = "/org/a11y/bus";
const ADDRESS_INTERFACE: &str = "org.a11y.Bus";
const ADDRESS_METHOD: &str = "GetAddress";
const REGISTRY_BUS_NAME: &str = "org.a11y.atspi.Registry";
const DESKTOP_PATH: &str = "/org/a11y/atspi/accessible/root";
const NULL_PATH: &str = "/org/a11y/atspi/null";
const ACCESSIBLE_INTERFACE: &str = "org.a11y.atspi.Accessible";
const TEXT_INTERFACE: &str = "org.a11y.atspi.Text";
const DAEMON_BUS_NAME: &str = "org.freedesktop.DBus";
const DAEMON_PATH: &str = "/org/freedesktop/DBus";
const DAEMON_INTERFACE: &str = "org.freedesktop.DBus";
const PROCESS_ID_METHOD: &str = "GetConnectionUnixProcessID";
const MAX_CHILDREN_PER_NODE: usize = 256;
const SELECTION_EVENT: &str = "object:text-selection-changed";
pub(crate) const EVENT_INTERFACE: &str = "org.a11y.atspi.Event.Object";
pub(crate) const EVENT_MEMBER: &str = "TextSelectionChanged";
const REGISTRY_EVENT_PATH: &str = "/org/a11y/atspi/registry";
const REGISTRY_INTERFACE: &str = "org.a11y.atspi.Registry";
const REGISTER_METHOD: &str = "RegisterEvent";
const COMPONENT_INTERFACE: &str = "org.a11y.atspi.Component";
const EXTENTS_METHOD: &str = "GetExtents";
const SCREEN_COORDINATES: i32 = 0;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Node {
    pub(crate) bus: String,
    pub(crate) path: String,
}

impl Node {
    pub(crate) fn new(bus: &str, path: &str) -> Self {
        Self {
            bus: bus.to_owned(),
            path: path.to_owned(),
        }
    }
}

pub(crate) fn desktop() -> Node {
    Node::new(REGISTRY_BUS_NAME, DESKTOP_PATH)
}

fn builder_within(deadline: Instant) -> Option<Builder<'static>> {
    match env::var(BUS_ADDRESS_ENV) {
        Ok(address) if !address.is_empty() => address_builder(&address),
        _ => address_builder(&ask_session_bus(deadline)?),
    }
}

fn ask_session_bus(deadline: Instant) -> Option<String> {
    let builder = Builder::session().ok()?.method_timeout(METHOD_TIMEOUT);
    let connection = connect(builder, deadline).ok()?;
    let proxy = Proxy::new(
        &connection,
        ADDRESS_BUS_NAME,
        ADDRESS_PATH,
        ADDRESS_INTERFACE,
    )
    .ok()?;
    let address: String = proxy.call(ADDRESS_METHOD, &()).ok()?;
    (!address.is_empty()).then_some(address)
}

fn address_builder(address: &str) -> Option<Builder<'static>> {
    let address = Address::from_str(address).ok()?;
    let builder = Builder::address(address).ok()?;
    Some(builder.method_timeout(METHOD_TIMEOUT))
}

pub(crate) fn with_bus<T>(
    builder: Option<Builder<'static>>,
    deadline: Instant,
    read: impl FnOnce(&Connection) -> Result<T, GlossError>,
) -> Result<T, GlossError> {
    BUS.with(|slot| {
        let mut slot = slot.borrow_mut();
        match builder {
            Some(builder) => read(&connect(builder, deadline)?),
            None => {
                let connection = match slot.take() {
                    Some(connection) => connection,
                    None => connect(required_builder(deadline)?, deadline)?,
                };
                let outcome = read(&connection);
                if outcome.is_ok() {
                    *slot = Some(connection);
                }
                outcome
            }
        }
    })
}

fn required_builder(deadline: Instant) -> Result<Builder<'static>, GlossError> {
    builder_within(deadline)
        .ok_or_else(|| GlossError::Config("atspi: bus address unresolved".to_owned()))
}

fn connect(builder: Builder<'static>, deadline: Instant) -> Result<Connection, GlossError> {
    let settled = CONNECT_IN_FLIGHT.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|gate| !gate.load(Ordering::SeqCst))
    });
    if settled == Some(false) {
        return Err(GlossError::Config(
            "atspi bus connect already in flight".to_owned(),
        ));
    }
    let gate = Arc::new(AtomicBool::new(true));
    let (sender, receiver) = std::sync::mpsc::channel();
    let spawned = {
        let gate = Arc::clone(&gate);
        std::thread::Builder::new()
            .name("gloss-atspi-connect".into())
            .spawn(move || {
                let outcome = builder
                    .build()
                    .map_err(|err| GlossError::Config(format!("atspi bus connect: {err}")));
                gate.store(false, Ordering::SeqCst);
                drop(sender.send(outcome));
            })
    };
    CONNECT_IN_FLIGHT.with(|slot| {
        *slot.borrow_mut() = Some(Arc::clone(&gate));
    });
    if let Err(err) = spawned {
        gate.store(false, Ordering::SeqCst);
        return Err(GlossError::Config(format!("atspi connect thread: {err}")));
    }
    match receiver.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        Ok(outcome) => outcome,
        Err(_) => Err(GlossError::Config(
            "atspi bus connect exceeded the deadline".to_owned(),
        )),
    }
}

fn proxy<'a>(
    connection: &'a Connection,
    bus: &str,
    path: &str,
    interface: &str,
) -> Result<Proxy<'a>, GlossError> {
    Proxy::new(
        connection,
        bus.to_owned(),
        path.to_owned(),
        interface.to_owned(),
    )
    .map_err(|err| GlossError::Config(format!("atspi proxy: {err}")))
}

pub(crate) fn states(connection: &Connection, node: &Node) -> Result<u64, GlossError> {
    let words: Vec<u32> = proxy(connection, &node.bus, &node.path, ACCESSIBLE_INTERFACE)?
        .call("GetState", &())
        .map_err(|err| GlossError::Config(format!("atspi get state: {err}")))?;
    Ok(words
        .iter()
        .take(2)
        .enumerate()
        .fold(0u64, |bits, (word, value)| {
            bits | (u64::from(*value) << (word * 32))
        }))
}

pub(crate) fn process_id(connection: &Connection, bus: &str) -> Result<Option<u32>, GlossError> {
    let reply: Result<u32, _> = proxy(connection, DAEMON_BUS_NAME, DAEMON_PATH, DAEMON_INTERFACE)?
        .call(PROCESS_ID_METHOD, &bus);
    Ok(reply.ok())
}

pub(crate) fn children(
    connection: &Connection,
    node: &Node,
    charge: &mut dyn FnMut() -> bool,
) -> Result<Vec<Node>, GlossError> {
    match batch_children(connection, node) {
        Ok(children) => Ok(children),
        Err(err) if is_unknown_member(&err) => index_children(connection, node, charge),
        Err(err) => Err(err),
    }
}

fn is_unknown_member(err: &GlossError) -> bool {
    matches!(err, GlossError::Config(payload) if payload.contains("UnknownMethod"))
}

fn batch_children(connection: &Connection, node: &Node) -> Result<Vec<Node>, GlossError> {
    let reply: Vec<(String, OwnedObjectPath)> =
        proxy(connection, &node.bus, &node.path, ACCESSIBLE_INTERFACE)?
            .call("GetChildren", &())
            .map_err(|err| GlossError::Config(format!("atspi get children: {err}")))?;
    Ok(reply
        .into_iter()
        .filter(|(_, path)| path.as_str() != NULL_PATH)
        .map(|(bus, path)| Node::new(&bus, path.as_str()))
        .collect())
}

fn index_children(
    connection: &Connection,
    node: &Node,
    charge: &mut dyn FnMut() -> bool,
) -> Result<Vec<Node>, GlossError> {
    let accessible = proxy(connection, &node.bus, &node.path, ACCESSIBLE_INTERFACE)?;
    let mut children = Vec::new();
    for index in 0..MAX_CHILDREN_PER_NODE {
        if !charge() {
            return Err(GlossError::SelectionUnavailable);
        }
        let reply: Result<(String, OwnedObjectPath), _> =
            accessible.call("GetChildAtIndex", &(index as i32));
        let (bus, path) = reply
            .map_err(|err| GlossError::Config(format!("atspi child at index {index}: {err}")))?;
        if path.as_str() == NULL_PATH {
            break;
        }
        children.push(Node::new(&bus, path.as_str()));
    }
    Ok(children)
}

pub(crate) fn selection_count(connection: &Connection, node: &Node) -> Result<i32, GlossError> {
    proxy(connection, &node.bus, &node.path, TEXT_INTERFACE)?
        .call("GetNSelections", &())
        .map_err(|err| GlossError::Config(format!("atspi get n selections: {err}")))
}

pub(crate) fn selection_range(
    connection: &Connection,
    node: &Node,
) -> Result<(i32, i32), GlossError> {
    proxy(connection, &node.bus, &node.path, TEXT_INTERFACE)?
        .call("GetSelection", &(0_i32))
        .map_err(|err| GlossError::Config(format!("atspi get selection: {err}")))
}

pub(crate) fn text(
    connection: &Connection,
    node: &Node,
    start: i32,
    end: i32,
) -> Result<String, GlossError> {
    proxy(connection, &node.bus, &node.path, TEXT_INTERFACE)?
        .call("GetText", &(start, end))
        .map_err(|err| GlossError::Config(format!("atspi get text: {err}")))
}

pub(crate) fn extents(
    connection: &Connection,
    node: &Node,
) -> Result<(i32, i32, i32, i32), GlossError> {
    proxy(connection, &node.bus, &node.path, COMPONENT_INTERFACE)?
        .call(EXTENTS_METHOD, &SCREEN_COORDINATES)
        .map_err(|err| GlossError::Config(format!("atspi get extents: {err}")))
}

#[derive(Debug, PartialEq)]
pub(crate) enum SelectionSignal {
    From(Node),
    Ignored,
}

#[derive(Debug)]
pub(crate) struct Subscription {
    connection: Connection,
    signals: MessageIterator,
}

pub(crate) fn subscribe_selection(
    builder: Option<Builder<'static>>,
) -> Result<Subscription, GlossError> {
    let deadline = Instant::now() + CONNECT_TIMEOUT;
    let connection = match builder {
        Some(builder) => connect(builder, deadline)?,
        None => connect(required_builder(deadline)?, deadline)?,
    };
    register_event(&connection);
    let signals = MessageIterator::for_match_rule(selection_rule()?, &connection, None)
        .map_err(|err| GlossError::Config(format!("atspi selection subscribe: {err}")))?;
    Ok(Subscription {
        connection,
        signals,
    })
}

fn selection_rule() -> Result<MatchRule<'static>, GlossError> {
    MatchRule::builder()
        .msg_type(Type::Signal)
        .interface(EVENT_INTERFACE)
        .and_then(|rule| rule.member(EVENT_MEMBER))
        .map(|rule| rule.build())
        .map_err(|err| GlossError::Config(format!("atspi selection match rule: {err}")))
}

fn register_event(connection: &Connection) {
    let outcome = proxy(
        connection,
        REGISTRY_BUS_NAME,
        REGISTRY_EVENT_PATH,
        REGISTRY_INTERFACE,
    )
    .and_then(|registry| {
        let registered: zbus::Result<()> = registry.call(REGISTER_METHOD, &SELECTION_EVENT);
        registered.map_err(|err| GlossError::Config(format!("atspi registry register: {err}")))
    });
    if let Err(err) = outcome {
        warn!(
            thread = thread::MOUSE_TAP,
            error = %err,
            "selection event registration at the atspi registry failed, keeping the match rule only"
        );
    }
}

impl Subscription {
    pub(crate) fn connection(&self) -> &Connection {
        &self.connection
    }

    pub(crate) fn next(&mut self) -> Option<SelectionSignal> {
        let message = match self.signals.next()? {
            Ok(message) => message,
            Err(err) => {
                debug!(
                    thread = thread::MOUSE_TAP,
                    error = %err,
                    "selection signal dropped"
                );
                return Some(SelectionSignal::Ignored);
            }
        };
        let header = message.header();
        let (sender, path) = match (header.sender(), header.path()) {
            (Some(sender), Some(path)) => (sender.as_str(), path.as_str()),
            _ => return Some(SelectionSignal::Ignored),
        };
        Some(SelectionSignal::From(Node::new(sender, path)))
    }
}

thread_local! {
    static BUS: RefCell<Option<Connection>> = const { RefCell::new(None) };
    static CONNECT_IN_FLIGHT: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use gloss_core::model::GlossError;
    use zbus::zvariant::Value;

    use super::SelectionSignal;
    use super::fake::{Node as FakeNode, Overflow, serve};

    fn always() -> bool {
        true
    }

    fn text_tree(node: FakeNode) -> super::fake::Tree {
        serve(vec![(super::fake::TEXT_NODE, node)], HashMap::new(), &[])
    }

    fn broadcast(server: &zbus::blocking::Connection, path: &str, stamped: bool) {
        let builder =
            zbus::message::Message::signal(path, super::EVENT_INTERFACE, super::EVENT_MEMBER)
                .expect("signal builder");
        let builder = if stamped {
            builder.sender(":1.7").expect("stamped sender connection")
        } else {
            builder
        };
        let message = builder
            .build(&("", 0_i32, 0_i32, Value::from("")))
            .expect("signal message");
        server.send(&message).expect("send the broadcast");
    }

    #[test]
    fn children_fall_back_to_per_index_queries_without_batch_support() {
        let tree = serve(
            vec![(
                "/org/example/root",
                FakeNode::new()
                    .without_batch()
                    .overflowing(Overflow::Errors)
                    .childing("/org/example/root/a")
                    .childing("/org/example/root/b"),
            )],
            HashMap::new(),
            &[],
        );
        let connection = tree.connect().expect("fake bus connection");
        let outcome = super::children(
            &connection,
            &super::Node::new("app.gloss.test", "/org/example/root"),
            &mut always,
        );
        assert!(
            outcome.is_err(),
            "an error reply is not a complete child list; it is distinguished from the \
             null-path end and surfaced instead of silently truncating"
        );
        assert_eq!(
            tree.counts.index(),
            3,
            "both children were queried before the out-of-range error ended the loop"
        );
    }

    #[test]
    fn the_index_fallback_charges_each_child_query_and_stops_at_a_closed_gate() {
        let tree = serve(
            vec![(
                "/org/example/root",
                FakeNode::new()
                    .without_batch()
                    .overflowing(Overflow::NullPath)
                    .childing("/org/example/root/a")
                    .childing("/org/example/root/b")
                    .childing("/org/example/root/c"),
            )],
            HashMap::new(),
            &[],
        );
        let connection = tree.connect().expect("fake bus connection");
        let mut permitted = 2_usize;
        let outcome = super::children(
            &connection,
            &super::Node::new("app.gloss.test", "/org/example/root"),
            &mut || {
                if permitted == 0 {
                    return false;
                }
                permitted -= 1;
                true
            },
        );
        assert_eq!(
            outcome,
            Err(GlossError::SelectionUnavailable),
            "a closed charge gate ends the enumeration without pretending completeness"
        );
        assert_eq!(
            tree.counts.index(),
            2,
            "each child query pays the gate before it fires"
        );
    }

    #[test]
    fn a_null_child_reference_ends_the_per_index_enumeration() {
        let tree = serve(
            vec![(
                "/org/example/root",
                FakeNode::new()
                    .without_batch()
                    .overflowing(Overflow::NullPath)
                    .childing("/org/example/root/a")
                    .childing("/org/example/root/b"),
            )],
            HashMap::new(),
            &[],
        );
        let connection = tree.connect().expect("fake bus connection");
        let children = super::children(
            &connection,
            &super::Node::new("app.gloss.test", "/org/example/root"),
            &mut always,
        )
        .expect("children via per index queries");
        assert_eq!(
            children,
            vec![
                super::Node::new("app.gloss.test", "/org/example/root/a"),
                super::Node::new("app.gloss.test", "/org/example/root/b"),
            ],
            "the atk adaptor returns the null path past the last child"
        );
    }

    #[test]
    fn the_batch_reply_drops_null_references_and_keeps_children_in_order() {
        let tree = serve(
            vec![(
                "/org/example/root",
                FakeNode::new()
                    .childing("/org/example/root/a")
                    .null_childing()
                    .childing("/org/example/root/b"),
            )],
            HashMap::new(),
            &[],
        );
        let connection = tree.connect().expect("fake bus connection");
        let children = super::children(
            &connection,
            &super::Node::new("app.gloss.test", "/org/example/root"),
            &mut always,
        )
        .expect("children via the batch reply");
        assert_eq!(
            children,
            vec![
                super::Node::new("app.gloss.test", "/org/example/root/a"),
                super::Node::new("app.gloss.test", "/org/example/root/b"),
            ],
            "null references inside the batch reply are not children"
        );
    }

    #[test]
    fn the_selection_event_shape_matches_the_measured_broadcast() {
        assert_eq!(
            super::SELECTION_EVENT,
            "object:text-selection-changed",
            "the registry hears the selection change event name"
        );
        assert_eq!(
            super::EVENT_INTERFACE,
            "org.a11y.atspi.Event.Object",
            "the broadcast rides the object event interface"
        );
        assert_eq!(
            super::EVENT_MEMBER,
            "TextSelectionChanged",
            "the broadcast member is the selection change signal"
        );
    }

    #[test]
    fn the_subscription_registers_once_at_the_registry() {
        let tree = text_tree(FakeNode::new());
        let subscription = super::subscribe_selection(Some(tree.builder()))
            .expect("subscription over the fake bus");
        drop(subscription);
        assert_eq!(
            tree.counts.registers(),
            1,
            "the registry hears the event exactly once per subscription"
        );
    }

    #[test]
    fn a_broadcast_selection_change_decodes_to_the_source_reference() {
        let tree = text_tree(FakeNode::new().selecting((2, 7), "words"));
        let (builder, server) = tree.serve();
        let mut subscription =
            super::subscribe_selection(Some(builder)).expect("subscription over the fake bus");
        let server = server.recv().expect("fake bus server connection");
        broadcast(&server, super::fake::TEXT_NODE, true);
        match subscription
            .next()
            .expect("the signal reaches the subscription")
        {
            SelectionSignal::From(node) => {
                assert_eq!(node.bus, ":1.7", "the sender connection names the source");
                assert_eq!(node.path, super::fake::TEXT_NODE, "the path is the source");
            }
            SelectionSignal::Ignored => {
                panic!("a shaped signal must decode to a source reference")
            }
        }
    }

    #[test]
    fn a_signal_without_a_source_connection_is_ignored() {
        let tree = text_tree(FakeNode::new().selecting((2, 7), "words"));
        let (builder, server) = tree.serve();
        let mut subscription =
            super::subscribe_selection(Some(builder)).expect("subscription over the fake bus");
        let server = server.recv().expect("fake bus server connection");
        broadcast(&server, super::fake::TEXT_NODE, false);
        assert_eq!(
            subscription.next(),
            Some(SelectionSignal::Ignored),
            "a signal without a sender has no source to attribute, it is dropped"
        );
    }
}

#[cfg(test)]
pub(crate) mod fake {
    use std::collections::HashMap;
    use std::os::unix::net::UnixStream;
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::Duration;

    use zbus::Guid;
    use zbus::blocking::Connection;
    use zbus::blocking::connection::Builder;
    use zbus::zvariant::OwnedObjectPath;

    pub(crate) const DESKTOP: &str = super::DESKTOP_PATH;
    pub(crate) const APP_BUS: &str = "app.gloss.test";
    pub(crate) const APP_ROOT: &str = "/org/example/app";
    pub(crate) const FRAME: &str = "/org/example/app/frame";
    pub(crate) const TEXT_NODE: &str = "/org/example/app/text";
    pub(crate) const FOCUSED_WORDS: u32 = 1 << 12;
    pub(crate) const SHOWING_WORDS: u32 = 1 << 25;

    #[derive(Clone, Copy)]
    pub(crate) enum Overflow {
        Errors,
        NullPath,
    }

    pub(crate) struct Counts {
        states: std::sync::atomic::AtomicUsize,
        batch: std::sync::atomic::AtomicUsize,
        index: std::sync::atomic::AtomicUsize,
        texts: std::sync::atomic::AtomicUsize,
        ids: std::sync::atomic::AtomicUsize,
        extents: std::sync::atomic::AtomicUsize,
        registers: std::sync::atomic::AtomicUsize,
    }

    impl Counts {
        fn new() -> Self {
            Self {
                states: Default::default(),
                batch: Default::default(),
                index: Default::default(),
                texts: Default::default(),
                ids: Default::default(),
                extents: Default::default(),
                registers: Default::default(),
            }
        }

        pub(crate) fn states(&self) -> usize {
            self.states.load(std::sync::atomic::Ordering::Relaxed)
        }

        pub(crate) fn batch(&self) -> usize {
            self.batch.load(std::sync::atomic::Ordering::Relaxed)
        }

        pub(crate) fn index(&self) -> usize {
            self.index.load(std::sync::atomic::Ordering::Relaxed)
        }

        pub(crate) fn texts(&self) -> usize {
            self.texts.load(std::sync::atomic::Ordering::Relaxed)
        }

        pub(crate) fn ids(&self) -> usize {
            self.ids.load(std::sync::atomic::Ordering::Relaxed)
        }

        pub(crate) fn extents(&self) -> usize {
            self.extents.load(std::sync::atomic::Ordering::Relaxed)
        }

        pub(crate) fn registers(&self) -> usize {
            self.registers.load(std::sync::atomic::Ordering::Relaxed)
        }

        pub(crate) fn traffic(&self) -> usize {
            self.states()
                + self.batch()
                + self.index()
                + self.texts()
                + self.ids()
                + self.extents()
                + self.registers()
        }
    }

    pub(crate) struct Node {
        children: Vec<(String, String)>,
        nulls: usize,
        batch: bool,
        overflow: Overflow,
        words: [u32; 2],
        textual: bool,
        selections: i32,
        range: (i32, i32),
        text: String,
        extents: Option<(i32, i32, i32, i32)>,
    }

    impl Node {
        pub(crate) fn new() -> Self {
            Self {
                children: Vec::new(),
                nulls: 0,
                batch: true,
                overflow: Overflow::Errors,
                words: [0, 0],
                textual: true,
                selections: 0,
                range: (0, 0),
                text: String::new(),
                extents: None,
            }
        }

        pub(crate) fn childing(mut self, path: &str) -> Self {
            self.children.push((APP_BUS.to_owned(), path.to_owned()));
            self
        }

        pub(crate) fn null_childing(mut self) -> Self {
            self.nulls += 1;
            self
        }

        pub(crate) fn without_batch(mut self) -> Self {
            self.batch = false;
            self
        }

        pub(crate) fn overflowing(mut self, overflow: Overflow) -> Self {
            self.overflow = overflow;
            self
        }

        pub(crate) fn showing(mut self) -> Self {
            self.words[0] |= SHOWING_WORDS;
            self
        }

        pub(crate) fn focusing(mut self) -> Self {
            self.words[0] |= FOCUSED_WORDS;
            self
        }

        pub(crate) fn wordless(mut self) -> Self {
            self.words = [0, 0];
            self
        }

        pub(crate) fn plain(mut self) -> Self {
            self.textual = false;
            self
        }

        pub(crate) fn selecting(mut self, range: (i32, i32), text: &str) -> Self {
            self.selections = 1;
            self.range = range;
            self.text = text.to_owned();
            self
        }

        pub(crate) fn extents(mut self, rect: (i32, i32, i32, i32)) -> Self {
            self.extents = Some(rect);
            self
        }
    }

    #[derive(Clone)]
    struct Shared {
        nodes: Arc<Vec<(String, Arc<Node>)>>,
        pids: Arc<Mutex<HashMap<String, u32>>>,
        denied: Arc<Vec<String>>,
        servers: Arc<Mutex<Vec<Connection>>>,
    }

    fn serve_node<'a>(
        server: Builder<'a>,
        path: &'a str,
        node: &Arc<Node>,
        counts: &Arc<Counts>,
    ) -> Builder<'a> {
        let server = server
            .serve_at(
                path,
                Accessible {
                    node: Arc::clone(node),
                    counts: Arc::clone(counts),
                },
            )
            .expect("serve the fake accessible interface");
        let server = if node.textual {
            server
                .serve_at(
                    path,
                    Text {
                        node: Arc::clone(node),
                        counts: Arc::clone(counts),
                    },
                )
                .expect("serve the fake text interface")
        } else {
            server
        };
        if let Some(rect) = node.extents {
            return server
                .serve_at(
                    path,
                    Component {
                        rect,
                        counts: Arc::clone(counts),
                    },
                )
                .expect("serve the fake component interface");
        }
        server
    }

    impl Shared {
        fn serve(&self, stream: UnixStream, counts: &Arc<Counts>) -> Connection {
            let mut server = Builder::async_io_unix_stream(stream)
                .server(Guid::generate())
                .expect("fake server builder")
                .p2p();
            for (path, node) in self.nodes.iter() {
                server = serve_node(server, path, node, counts);
            }
            server = server
                .serve_at(
                    super::DAEMON_PATH,
                    Daemon {
                        pids: Arc::clone(&self.pids),
                        denied: Arc::clone(&self.denied),
                        counts: Arc::clone(counts),
                    },
                )
                .expect("serve the fake daemon interface");
            server = server
                .serve_at(
                    super::REGISTRY_EVENT_PATH,
                    Registry {
                        counts: Arc::clone(counts),
                    },
                )
                .expect("serve the fake registry interface");
            let connection = server.build().expect("fake bus server connection");
            self.servers
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(connection.clone());
            connection
        }
    }

    pub(crate) struct Tree {
        shared: Shared,
        pub(crate) counts: Arc<Counts>,
    }

    pub(crate) fn serve(
        nodes: Vec<(&'static str, Node)>,
        pids: HashMap<String, u32>,
        denied: &[&str],
    ) -> Tree {
        Tree {
            shared: Shared {
                nodes: Arc::new(
                    nodes
                        .into_iter()
                        .map(|(path, node)| (path.to_owned(), Arc::new(node)))
                        .collect(),
                ),
                pids: Arc::new(Mutex::new(pids)),
                denied: Arc::new(denied.iter().map(|name| (*name).to_owned()).collect()),
                servers: Arc::new(Mutex::new(Vec::new())),
            },
            counts: Arc::new(Counts::new()),
        }
    }

    impl Tree {
        pub(crate) fn builder(&self) -> Builder<'static> {
            self.serve().0
        }

        pub(crate) fn serve(&self) -> (Builder<'static>, std::sync::mpsc::Receiver<Connection>) {
            let (server_stream, client_stream) = UnixStream::pair().expect("socket pair");
            let shared = self.shared.clone();
            let counts = Arc::clone(&self.counts);
            let (sender, receiver) = std::sync::mpsc::channel();
            let _spawned = std::thread::Builder::new()
                .name("fake-atspi-server".into())
                .spawn(move || {
                    let connection = shared.serve(server_stream, &counts);
                    #[allow(clippy::let_underscore_must_use)]
                    let _ = sender.send(connection);
                })
                .expect("fake bus server thread");
            (
                Builder::async_io_unix_stream(client_stream)
                    .p2p()
                    .method_timeout(Duration::from_secs(10)),
                receiver,
            )
        }

        pub(crate) fn connect(&self) -> zbus::Result<Connection> {
            self.builder().build()
        }
    }

    struct Accessible {
        node: Arc<Node>,
        counts: Arc<Counts>,
    }

    #[zbus::interface(name = "org.a11y.atspi.Accessible")]
    impl Accessible {
        fn get_children(&self) -> zbus::fdo::Result<Vec<(String, OwnedObjectPath)>> {
            self.counts
                .batch
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if !self.node.batch {
                return Err(zbus::fdo::Error::UnknownMethod(
                    "GetChildren is not served by this adaptor".into(),
                ));
            }
            Ok(self
                .node
                .children
                .iter()
                .map(|(bus, path)| {
                    (
                        bus.clone(),
                        OwnedObjectPath::try_from(path.as_str()).expect("fake child object path"),
                    )
                })
                .chain((0..self.node.nulls).map(|_| {
                    (
                        String::new(),
                        OwnedObjectPath::try_from(super::NULL_PATH)
                            .expect("the null child object path"),
                    )
                }))
                .collect())
        }

        fn get_child_at_index(&self, index: i32) -> zbus::fdo::Result<(String, OwnedObjectPath)> {
            self.counts
                .index
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let slot = usize::try_from(index)
                .ok()
                .and_then(|slot| self.node.children.get(slot));
            let Some((bus, path)) = slot else {
                return match self.node.overflow {
                    Overflow::Errors => Err(zbus::fdo::Error::Failed(
                        "index out of range on this adaptor".into(),
                    )),
                    Overflow::NullPath => Ok((
                        String::new(),
                        OwnedObjectPath::try_from(super::NULL_PATH).expect("the null object path"),
                    )),
                };
            };
            Ok((
                bus.clone(),
                OwnedObjectPath::try_from(path.as_str()).expect("fake child object path"),
            ))
        }

        fn get_state(&self) -> Vec<u32> {
            self.counts
                .states
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.node.words.to_vec()
        }
    }

    struct Text {
        node: Arc<Node>,
        counts: Arc<Counts>,
    }

    #[zbus::interface(name = "org.a11y.atspi.Text")]
    impl Text {
        fn get_n_selections(&self) -> i32 {
            self.counts
                .texts
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.node.selections
        }

        fn get_selection(&self, _selection_num: i32) -> (i32, i32) {
            self.counts
                .texts
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.node.range
        }

        fn get_text(&self, _start: i32, _end: i32) -> String {
            self.counts
                .texts
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.node.text.clone()
        }
    }

    struct Daemon {
        pids: Arc<Mutex<HashMap<String, u32>>>,
        denied: Arc<Vec<String>>,
        counts: Arc<Counts>,
    }

    #[zbus::interface(name = "org.freedesktop.DBus")]
    impl Daemon {
        #[zbus(name = "GetConnectionUnixProcessID")]
        fn process_id(&self, name: &str) -> zbus::fdo::Result<u32> {
            self.counts
                .ids
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if self.denied.iter().any(|denied| denied == name) {
                return Err(zbus::fdo::Error::AccessDenied(
                    "mediated by the confinement policy".into(),
                ));
            }
            self.pids
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get(name)
                .copied()
                .ok_or_else(|| zbus::fdo::Error::Failed("no such connection on this bus".into()))
        }
    }

    struct Component {
        rect: (i32, i32, i32, i32),
        counts: Arc<Counts>,
    }

    #[zbus::interface(name = "org.a11y.atspi.Component")]
    impl Component {
        fn get_extents(&self, _coordinate_type: i32) -> (i32, i32, i32, i32) {
            self.counts
                .extents
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.rect
        }
    }

    struct Registry {
        counts: Arc<Counts>,
    }

    #[zbus::interface(name = "org.a11y.atspi.Registry")]
    impl Registry {
        fn register_event(&self, _event: &str) {
            self.counts
                .registers
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }

        fn deregister_event(&self, _event: &str) {}
    }
}
