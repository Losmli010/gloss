//! 无障碍总线（AT-SPI）读选区（系统（Linux））：取词主路的焦点元素读取。
//!
//! 读流程按方案 5.4 落地：先校验上次命中的对象引用（一次状态查询），命中
//! 直接取文本；未命中才问 X11 要活动窗口进程号，锁定活动应用——与总线对
//! 端进程号对表（自身进程跳过，进程号查不到视作对不上）——再在其树下做深
//! 度优先的有界遍历找焦点元素：调用次数与墙钟都设上限，取子兜底的逐个索
//! 引查询同受计费门约束，超出预算判读不到；命中后取选区起止偏移（起止相
//! 等与无选中清单一样视作无选区），按偏移取文本，长度不超过共享层的选区
//! 字节上限，超限不取不存。遍历对取子失败的子枝按枝出局（留痕后从其余子
//! 枝继续，全部枝失败仍归读取不可用），状态查询失败的节点按枯枝跳过；墙
//! 钟窗口取共享读等待预算减去单次调用时限，总线地址解析与连接建立并入同
//! 一墙钟（截止时刻取固定上限与剩余墙钟的较小者），预算末尾的一次调用满
//! 时限耗尽，整体仍落在共享读等待预算内（T10：读等待预算对绑定侧单源开
//! 放）。
//! 协议面答复失败（接口缺席、总线对端拒绝等）与预算裁剪一样如实上抛读取
//! 不可用，组合通道据此落兜底；空选区按既有空选区语义上抛。
//!
//! 系统（Linux）不接激活闸门：唤醒应答取假、无唤醒闭包（组合通道的装配
//! 形状与另两个平台一致），权限拒绝语义不存在，读不到即落兜底。连接按线
//! 线程缓存住协议底座（dbus/atspi），读取器只持上次命中的对象引用，读取
//! 在平台事件线程上单线程读写；构造零系统调用。与另两个平台的主路读取器
//! 形状对齐：构造加读取两个公开项。
//!
//! 第一层测试不需要真总线与真显示服务：协议底座的进程内假树提供活动应用
//! 匹配、焦点命中与选区答复，预算行为用自定的预算实例压出，墙钟口径由常
//! 量判定锁定（计时断言不进普通测试）。

use std::time::{Duration, Instant};

use gloss_core::log::{debug, thread};
use gloss_core::model::GlossError;
use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;

use crate::common::composite::READ_WAIT_BUDGET;
use crate::common::image::MAX_SELECTION_BYTES;
use crate::linux::dbus::atspi as protocol;
use crate::linux::x11;

const TRAVERSAL_CALLS: u32 = 256;
const TRAVERSAL_WALL: Duration = READ_WAIT_BUDGET.saturating_sub(protocol::METHOD_TIMEOUT);

#[derive(Debug, Default, Clone)]
pub struct AtspiReader {
    hit: Option<protocol::Node>,
}

impl AtspiReader {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn read(&mut self) -> Result<String, GlossError> {
        read_on(self, None, active_window_process_id, Budget::fresh())
    }
}

pub(crate) fn read_on(
    reader: &mut AtspiReader,
    builder: Option<Builder<'static>>,
    mut active: impl FnMut() -> Option<u32>,
    mut budget: Budget,
) -> Result<String, GlossError> {
    let deadline = budget.connect_deadline();
    let outcome = shape(protocol::with_bus(builder, deadline, |connection| {
        read_with_bus(connection, reader, &mut active, &mut budget)
    }));
    match &outcome {
        Ok(text) => debug!(
            thread = thread::EVENT,
            chars = text.chars().count(),
            "selected text acquired"
        ),
        Err(GlossError::SelectionEmpty) => debug!(
            thread = thread::EVENT,
            "focused element reports an empty selection"
        ),
        Err(GlossError::SelectionUnavailable) => debug!(
            thread = thread::EVENT,
            "atspi selection read unavailable, the composite channel falls back"
        ),
        Err(err) => debug!(
            thread = thread::EVENT,
            error = %err,
            "atspi selection read failed"
        ),
    }
    outcome
}

fn shape(outcome: Result<String, GlossError>) -> Result<String, GlossError> {
    match outcome {
        Err(err @ GlossError::Config(_)) => {
            debug!(thread = thread::EVENT, error = %err, "atspi selection read failed");
            Err(GlossError::SelectionUnavailable)
        }
        outcome => outcome,
    }
}

fn active_window_process_id() -> Option<u32> {
    let connection = x11::connect().ok()?;
    x11::active_window_process_id(&connection).ok()?
}

fn read_with_bus(
    connection: &Connection,
    reader: &mut AtspiReader,
    active: &mut dyn FnMut() -> Option<u32>,
    budget: &mut Budget,
) -> Result<String, GlossError> {
    if let Some(hit) = reader.hit.clone()
        && budget.charge()
    {
        match protocol::states(connection, &hit) {
            Ok(bits) if bits & protocol::FOCUSED_STATE != 0 => {
                return read_text(connection, &hit, budget);
            }
            _ => reader.hit = None,
        }
    }
    let Some(process_id) = active() else {
        return Err(unavailable("no active window process id"));
    };
    let Some(application) = find_application(connection, process_id, budget)? else {
        return Err(unavailable("no application matches the active window"));
    };
    let Some(focused) = find_focused(connection, application, budget)? else {
        return Err(unavailable("no focused element within the budget"));
    };
    reader.hit = Some(focused.clone());
    read_text(connection, &focused, budget)
}

fn find_application(
    connection: &Connection,
    process_id: u32,
    budget: &mut Budget,
) -> Result<Option<protocol::Node>, GlossError> {
    if !budget.charge() {
        return Ok(None);
    }
    let desktop = protocol::desktop();
    let own = std::process::id();
    for application in protocol::children(connection, &desktop, &mut || budget.charge())? {
        if !budget.charge() {
            return Ok(None);
        }
        match protocol::process_id(connection, &application.bus)? {
            Some(pid) if pid == own => continue,
            Some(pid) if pid == process_id => return Ok(Some(application)),
            _ => {}
        }
    }
    Ok(None)
}

fn find_focused(
    connection: &Connection,
    root: protocol::Node,
    budget: &mut Budget,
) -> Result<Option<protocol::Node>, GlossError> {
    let mut pending = vec![(root, true)];
    while let Some((node, top)) = pending.pop() {
        if !budget.open() {
            return Ok(None);
        }
        if !budget.charge() {
            return Ok(None);
        }
        let Ok(bits) = protocol::states(connection, &node) else {
            continue;
        };
        if bits & protocol::FOCUSED_STATE != 0 {
            return Ok(Some(node));
        }
        if bits & protocol::SHOWING_STATE == 0 && !top {
            continue;
        }
        if !budget.charge() {
            return Ok(None);
        }
        match protocol::children(connection, &node, &mut || budget.charge()) {
            Ok(mut children) => {
                children.reverse();
                pending.extend(children.into_iter().map(|child| (child, false)));
            }
            Err(err) => {
                debug!(
                    thread = thread::EVENT,
                    error = %err,
                    "child branch skipped, the traversal continues elsewhere"
                );
            }
        }
    }
    Ok(None)
}

fn read_text(
    connection: &Connection,
    node: &protocol::Node,
    budget: &mut Budget,
) -> Result<String, GlossError> {
    if !budget.charge() {
        return Err(unavailable("budget spent before the selection queries"));
    }
    let selections = protocol::selection_count(connection, node)?;
    if selections <= 0 {
        return Err(GlossError::SelectionEmpty);
    }
    if !budget.charge() {
        return Err(unavailable("budget spent before the range query"));
    }
    let (start, end) = protocol::selection_range(connection, node)?;
    if start == end {
        return Err(GlossError::SelectionEmpty);
    }
    let (start, end) = (start.min(end), start.max(end));
    if (end - start) as usize > MAX_SELECTION_BYTES {
        return Err(unavailable("selection withheld over the size ceiling"));
    }
    if !budget.charge() {
        return Err(unavailable("budget spent before the text query"));
    }
    let text = protocol::text(connection, node, start, end)?;
    if text.len() > MAX_SELECTION_BYTES {
        return Err(unavailable("selection withheld over the size ceiling"));
    }
    Ok(text)
}

fn unavailable(cause: &'static str) -> GlossError {
    debug!(
        thread = thread::EVENT,
        cause, "atspi selection read unavailable"
    );
    GlossError::SelectionUnavailable
}

pub(crate) struct Budget {
    calls: u32,
    deadline: Instant,
}

impl Budget {
    fn fresh() -> Self {
        Self {
            calls: TRAVERSAL_CALLS,
            deadline: Instant::now() + TRAVERSAL_WALL,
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

    fn pay(&mut self) -> bool {
        if self.calls == 0 {
            return false;
        }
        self.calls -= 1;
        true
    }

    fn charge(&mut self) -> bool {
        self.open() && self.pay()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::time::{Duration, Instant};

    use gloss_core::model::GlossError;

    use super::{AtspiReader, Budget, read_on};
    use crate::linux::dbus::atspi::fake::{self, Node as FakeNode, Overflow, Tree, serve};

    const WORDS: &str = "words";

    fn selecting_node(range: (i32, i32), text: &str) -> FakeNode {
        FakeNode::new().showing().focusing().selecting(range, text)
    }

    fn tree(text_node: FakeNode, pids: HashMap<String, u32>, denied: &[&str]) -> Tree {
        serve(
            vec![
                (
                    fake::DESKTOP,
                    FakeNode::new().showing().childing(fake::APP_ROOT),
                ),
                (
                    fake::APP_ROOT,
                    FakeNode::new().showing().childing(fake::FRAME),
                ),
                (
                    fake::FRAME,
                    FakeNode::new().showing().childing(fake::TEXT_NODE),
                ),
                (fake::TEXT_NODE, text_node),
            ],
            pids,
            denied,
        )
    }

    fn matched_tree(text_node: FakeNode) -> Tree {
        tree(
            text_node,
            HashMap::from([(fake::APP_BUS.to_owned(), 7_u32)]),
            &[],
        )
    }

    fn read(reader: &mut AtspiReader, tree: &Tree) -> Result<String, GlossError> {
        read_on(
            reader,
            Some(tree.builder()),
            || Some(7),
            Budget {
                calls: super::TRAVERSAL_CALLS,
                deadline: Instant::now() + Duration::from_secs(3600),
            },
        )
    }

    #[test]
    fn a_selected_range_is_read_from_the_focused_element() {
        let tree = matched_tree(selecting_node((2, 7), WORDS));
        let mut reader = AtspiReader::new();
        assert_eq!(read(&mut reader, &tree), Ok(WORDS.to_owned()));
        assert_eq!(tree.counts.ids(), 1, "exactly one process id lookup");
    }

    #[test]
    fn a_repeated_read_validates_the_last_hit_with_a_single_state_query() {
        let tree = matched_tree(selecting_node((2, 7), WORDS));
        let mut reader = AtspiReader::new();
        assert_eq!(read(&mut reader, &tree), Ok(WORDS.to_owned()));
        let after_first = (
            tree.counts.states(),
            tree.counts.batch() + tree.counts.index(),
            tree.counts.texts(),
            tree.counts.ids(),
        );
        assert_eq!(read(&mut reader, &tree), Ok(WORDS.to_owned()));
        assert_eq!(tree.counts.states() - after_first.0, 1, "one state query");
        assert_eq!(
            tree.counts.batch() + tree.counts.index() - after_first.1,
            0,
            "no traversal calls on the cached hit"
        );
        assert_eq!(tree.counts.texts() - after_first.2, 3, "the text trio");
        assert_eq!(tree.counts.ids() - after_first.3, 0, "no id lookups");
    }

    #[test]
    fn a_collapsed_range_reports_selection_empty() {
        let tree = matched_tree(selecting_node((3, 3), WORDS));
        let mut reader = AtspiReader::new();
        assert_eq!(
            read(&mut reader, &tree),
            Err(GlossError::SelectionEmpty),
            "equal offsets are a zero-length selection"
        );
    }

    #[test]
    fn a_focused_element_without_selections_reports_selection_empty() {
        let tree = matched_tree(FakeNode::new().showing().focusing());
        let mut reader = AtspiReader::new();
        assert_eq!(
            read(&mut reader, &tree),
            Err(GlossError::SelectionEmpty),
            "no selection entry at all is the same empty selection semantics"
        );
    }

    #[test]
    fn a_selection_over_the_byte_ceiling_is_withheld_without_a_text_query() {
        let tree = matched_tree(selecting_node((0, 300_000), ""));
        let mut reader = AtspiReader::new();
        assert_eq!(
            read(&mut reader, &tree),
            Err(GlossError::SelectionUnavailable)
        );
        assert_eq!(
            tree.counts.texts(),
            2,
            "the selection count and range answer, the text query never fires"
        );
    }

    #[test]
    fn an_absent_active_window_answers_unavailable_without_bus_traffic() {
        let tree = matched_tree(selecting_node((0, 5), WORDS));
        let mut reader = AtspiReader::new();
        let outcome = read_on(&mut reader, Some(tree.builder()), || None, Budget::fresh());
        assert_eq!(outcome, Err(GlossError::SelectionUnavailable));
        assert_eq!(
            tree.counts.traffic(),
            0,
            "no protocol calls without an active window"
        );
    }

    #[test]
    fn an_active_window_without_an_application_reports_unavailable() {
        let tree = matched_tree(selecting_node((0, 5), WORDS));
        let mut reader = AtspiReader::new();
        let outcome = read_on(
            &mut reader,
            Some(tree.builder()),
            || Some(41),
            Budget::fresh(),
        );
        assert_eq!(outcome, Err(GlossError::SelectionUnavailable));
    }

    #[test]
    fn a_denied_process_lookup_leaves_the_application_unmatched() {
        let tree = tree(
            selecting_node((0, 5), WORDS),
            HashMap::from([(fake::APP_BUS.to_owned(), 7_u32)]),
            &[fake::APP_BUS],
        );
        let mut reader = AtspiReader::new();
        assert_eq!(
            read(&mut reader, &tree),
            Err(GlossError::SelectionUnavailable),
            "a confined lookup denial reads as an unmatched application"
        );
    }

    #[test]
    fn a_tree_without_a_focused_element_reports_unavailable() {
        let tree = matched_tree(
            FakeNode::new()
                .showing()
                .wordless()
                .selecting((0, 5), WORDS),
        );
        let mut reader = AtspiReader::new();
        assert_eq!(
            read(&mut reader, &tree),
            Err(GlossError::SelectionUnavailable)
        );
    }

    #[test]
    fn a_focused_element_without_the_text_interface_reports_unavailable() {
        let tree = matched_tree(FakeNode::new().showing().focusing().plain());
        let mut reader = AtspiReader::new();
        assert_eq!(
            read(&mut reader, &tree),
            Err(GlossError::SelectionUnavailable)
        );
        assert!(
            tree.counts.traffic() > 0,
            "the failure comes from the missing interface, not from skipping the read"
        );
    }

    #[test]
    fn a_failing_branch_is_skipped_and_the_traversal_still_finds_the_focus() {
        let tree = serve(
            vec![
                (
                    fake::DESKTOP,
                    FakeNode::new().showing().childing(fake::APP_ROOT),
                ),
                (
                    fake::APP_ROOT,
                    FakeNode::new()
                        .showing()
                        .childing("/org/example/app/dead")
                        .childing(fake::FRAME),
                ),
                (
                    "/org/example/app/dead",
                    FakeNode::new()
                        .showing()
                        .without_batch()
                        .overflowing(Overflow::Errors),
                ),
                (
                    fake::FRAME,
                    FakeNode::new().showing().childing(fake::TEXT_NODE),
                ),
                (fake::TEXT_NODE, selecting_node((0, 5), WORDS)),
            ],
            HashMap::from([(fake::APP_BUS.to_owned(), 7_u32)]),
            &[],
        );
        let mut reader = AtspiReader::new();
        assert_eq!(
            read(&mut reader, &tree),
            Ok(WORDS.to_owned()),
            "a failing child branch ends itself, not the whole traversal"
        );
        assert!(
            tree.counts.index() > 0,
            "the failing branch went through the per-index fallback before being skipped"
        );
    }

    #[test]
    fn the_cached_hit_never_pays_for_the_active_window_lookup() {
        let tree = matched_tree(selecting_node((2, 7), WORDS));
        let mut reader = AtspiReader::new();
        let mut lookups = 0_usize;
        let budget = || Budget {
            calls: super::TRAVERSAL_CALLS,
            deadline: Instant::now() + Duration::from_secs(3600),
        };
        let first = read_on(
            &mut reader,
            Some(tree.builder()),
            || {
                lookups += 1;
                Some(7)
            },
            budget(),
        );
        assert_eq!(first, Ok(WORDS.to_owned()));
        let second = read_on(
            &mut reader,
            Some(tree.builder()),
            || {
                lookups += 1;
                Some(7)
            },
            budget(),
        );
        assert_eq!(second, Ok(WORDS.to_owned()));
        assert_eq!(
            lookups, 1,
            "the cached hit answers from the state query without asking X11"
        );
    }

    #[test]
    fn a_stale_hit_is_dropped_and_the_read_still_relocates_the_focus() {
        let focused = matched_tree(selecting_node((0, 5), WORDS));
        let mut reader = AtspiReader::new();
        assert_eq!(read(&mut reader, &focused), Ok(WORDS.to_owned()));
        let silent = tree(
            FakeNode::new()
                .showing()
                .wordless()
                .selecting((0, 5), WORDS),
            HashMap::from([(fake::APP_BUS.to_owned(), 7_u32)]),
            &[],
        );
        assert_eq!(
            read(&mut reader, &silent),
            Err(GlossError::SelectionUnavailable),
            "the cached path no longer holds the focus"
        );
        let traversals_before = focused.counts.batch() + focused.counts.index();
        assert_eq!(read(&mut reader, &focused), Ok(WORDS.to_owned()));
        assert!(
            focused.counts.batch() + focused.counts.index() > traversals_before,
            "the invalidation sent the reader back to the traversal"
        );
    }

    #[test]
    fn the_traversal_stops_at_the_call_budget() {
        let tree = matched_tree(selecting_node((0, 5), WORDS));
        let mut reader = AtspiReader::new();
        let outcome = read_on(
            &mut reader,
            Some(tree.builder()),
            || Some(7),
            Budget {
                calls: 1,
                deadline: Instant::now() + Duration::from_secs(3600),
            },
        );
        assert_eq!(outcome, Err(GlossError::SelectionUnavailable));
        assert_eq!(
            tree.counts.traffic(),
            1,
            "the one permitted call bounds the whole locate"
        );
    }

    #[test]
    fn an_expired_budget_answers_without_any_calls() {
        let tree = matched_tree(selecting_node((0, 5), WORDS));
        let mut reader = AtspiReader::new();
        let outcome = read_on(
            &mut reader,
            Some(tree.builder()),
            || Some(7),
            Budget {
                calls: 999,
                deadline: Instant::now() - Duration::from_secs(1),
            },
        );
        assert_eq!(outcome, Err(GlossError::SelectionUnavailable));
        assert_eq!(
            tree.counts.traffic(),
            0,
            "an expired wall clock spends nothing"
        );
    }

    #[test]
    fn the_connect_deadline_stays_within_the_read_wall_and_the_fixed_cap() {
        let budget = Budget::fresh();
        let deadline = budget.connect_deadline();
        assert!(
            deadline <= budget.deadline,
            "establishment shares the read wall clock and never extends past it"
        );
        assert!(
            deadline <= Instant::now() + crate::linux::dbus::atspi::CONNECT_TIMEOUT,
            "the fixed cap bounds the establishment wait"
        );
    }

    #[test]
    fn the_read_window_plus_one_call_stays_within_the_shared_read_budget() {
        assert!(
            super::TRAVERSAL_WALL + crate::linux::dbus::atspi::METHOD_TIMEOUT
                <= crate::common::composite::READ_WAIT_BUDGET,
            "the worst read (a budget-edge call at full method timeout) stays inside \
             the shared read wait budget"
        );
        assert!(
            super::TRAVERSAL_CALLS > 0 && !super::TRAVERSAL_WALL.is_zero(),
            "both budget halves are positive"
        );
    }
}
