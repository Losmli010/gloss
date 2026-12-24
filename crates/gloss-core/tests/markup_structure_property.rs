//! 结构不变性质（设计 8.3，工作包 5.2）的持续集成测试（第一层，进程内）：
//! 标记语言字段经机械通道闭环之后，标题、列表、表格、代码与链接的骨架与闭
//! 环前相同。样本由块模板与违例注入组合而成：结构块（标题、两级列表、表格、
//! 围栏、行内码、链接、着重、脚注、引文、段落）任取二到五块拼一份文档，每
//! 块的行文槽按违例库轮换植入机械可修的标点问题，经任务服务公共入口（分类
//! 应答加任务应答两段脚本）走真实适配器与嵌入包全量闭环，取交付的规范形回
//! 复逐字段比对骨架。骨架由解析器的结构事件独立重写（文档要素计令牌，行文
//! 不计），前后令牌序列逐位相同即骨架未动；对照的判据与适配器同层不同式，
//! 互为印证。附带一条非空洞对照：违例文档必须真的落了修正（规范形在产），
//! 横切只报规则（表格竖线、引文记号等）留给语义修复轮，属生产行为，验收
//! 只对机械产物（规范形）比对骨架；规范形缺席即原样交付，骨架天然相同。判
//! 例正文不进断言输出，点名只带块名与字段名。

use std::sync::Arc;
use std::sync::OnceLock;

use gloss_core::engine::{AiTaskService, RunOutput};
use gloss_core::ports::{AiEngine, TaskChunk};
use gloss_core::schema;
use gloss_core::task::{OutcomeStructured, TaskInput, TaskKind};
use proptest::prelude::*;
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag};

mod stubs;
use stubs::engine::MockEngine;

const VIOLATIONS: [&str; 6] = [
    "开始,继续",
    "步骤:如下",
    "备注;已阅",
    "完毕。。然后",
    "真的?然后",
    "太好了!然后",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Block {
    Heading,
    Paragraph,
    UnorderedList,
    OrderedList,
    Table,
    Fence,
    InlineCode,
    LinkPara,
    Emphasis,
    Footnote,
    Quote,
}

fn block() -> impl Strategy<Value = Block> {
    prop_oneof![
        2 => Just(Block::Heading),
        2 => Just(Block::Paragraph),
        2 => Just(Block::UnorderedList),
        2 => Just(Block::OrderedList),
        2 => Just(Block::Table),
        1 => Just(Block::Fence),
        2 => Just(Block::InlineCode),
        2 => Just(Block::LinkPara),
        2 => Just(Block::Emphasis),
        1 => Just(Block::Footnote),
        1 => Just(Block::Quote),
    ]
}

#[allow(clippy::indexing_slicing, reason = "下标经取模落在库长内")]
fn render(block: Block, slot: usize, ordinal: usize) -> String {
    let wrong = VIOLATIONS[slot % VIOLATIONS.len()];
    match block {
        Block::Heading => format!("## 标题一{wrong}收束\n\n"),
        Block::Paragraph => format!("这一段讲{wrong}下文继续。\n\n"),
        Block::UnorderedList => {
            format!("- 首项，开头。\n- 次项带{wrong}收尾。\n  - 子项，内层。\n\n")
        }
        Block::OrderedList => format!("1. 第一，起步。\n2. 第二带{wrong}走完。\n\n"),
        Block::Table => format!("| 列甲 | 列乙 |\n|---|---|\n| 单元{wrong}收尾 | 数据 |\n\n"),
        Block::Fence => format!("```text\nplain sample {ordinal}\n```\n\n"),
        Block::InlineCode => format!("先跑 `make all`，{wrong}再看输出。\n\n"),
        Block::LinkPara => format!(
            "见 [手册{wrong}说明](https://a.b/c{ordinal}) 与 <https://auto.example/{ordinal}> 一节。\n\n"
        ),
        Block::Emphasis => format!("这是 *着重* 与 **加重** 的一段{wrong}收束。\n\n"),
        Block::Footnote => format!("结论有据[^n{ordinal}]。\n\n[^n{ordinal}]: 出处{wrong}已阅\n\n"),
        Block::Quote => format!("> 引文首行{wrong}结束。\n\n"),
    }
}

fn document(blocks: &[Block], slots: &[usize]) -> String {
    blocks
        .iter()
        .enumerate()
        .map(|(ordinal, block)| render(*block, slots.get(ordinal).copied().unwrap_or(0), ordinal))
        .collect()
}

fn skeleton(text: &str) -> Vec<(&'static str, String)> {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_FOOTNOTES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    let mut out = Vec::new();
    for event in Parser::new_ext(text, options) {
        match event {
            Event::Start(tag) => match tag {
                Tag::Heading { level, .. } => out.push(("heading", format!("{level:?}"))),
                Tag::List(start) => out.push(("list", format!("{start:?}"))),
                Tag::Item => out.push(("item", String::new())),
                Tag::Table(aligns) => out.push(("table", format!("{aligns:?}"))),
                Tag::TableHead => out.push(("table_head", String::new())),
                Tag::TableRow => out.push(("table_row", String::new())),
                Tag::CodeBlock(kind) => out.push(("code", code_kind_token(&kind))),
                Tag::Link {
                    link_type,
                    dest_url,
                    ..
                } => {
                    out.push(("link", format!("{link_type:?}|{dest_url}")));
                }
                Tag::Image {
                    link_type,
                    dest_url,
                    ..
                } => {
                    out.push(("image", format!("{link_type:?}|{dest_url}")));
                }
                Tag::Emphasis => out.push(("emphasis", String::new())),
                Tag::Strong => out.push(("strong", String::new())),
                Tag::Strikethrough => out.push(("strikethrough", String::new())),
                Tag::FootnoteDefinition(label) => {
                    out.push(("footnote_def", label.to_string()));
                }
                Tag::BlockQuote(kind) => out.push(("blockquote", format!("{kind:?}"))),
                _ => {}
            },
            Event::FootnoteReference(label) => {
                out.push(("footnote_ref", label.to_string()));
            }
            Event::TaskListMarker(done) => out.push(("task", format!("{done:?}"))),
            Event::Rule => out.push(("rule", String::new())),
            _ => {}
        }
    }
    out
}

fn code_kind_token(kind: &CodeBlockKind<'_>) -> String {
    match kind {
        CodeBlockKind::Indented => "indented".to_owned(),
        CodeBlockKind::Fenced(info) => format!("fenced|{info}"),
    }
}

#[allow(clippy::expect_used)]
fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("测试运行时必须能建")
    })
}

#[allow(clippy::panic, clippy::expect_used)]
fn run_reply(doc: &str) -> (RunOutput, usize) {
    let reply = format!(
        r#"{{"note":{},"structured":{{"examples":[]}}}}"#,
        json_str(doc)
    );
    let engine = MockEngine::new().with_script_queue(vec![
        vec![Ok(TaskChunk::Delta(
            r#"{"probabilities":{"ExplainCode":1}}"#.to_owned(),
        ))],
        vec![Ok(TaskChunk::Delta(reply))],
    ]);
    let calls_at = engine.call_count();
    let service = AiTaskService::new(Arc::new(engine.clone()) as Arc<dyn AiEngine>);
    let input = TaskInput::Text {
        text: "code sample input".to_owned(),
    };
    let output = runtime()
        .block_on(service.run(input, Default::default(), |_| {}, |_| {}, |_| {}))
        .expect("脚本化任务必须能跑");
    let calls = engine.call_count() - calls_at;
    (output, calls)
}

fn json_str(text: &str) -> String {
    assert!(
        !text.contains('"') && !text.contains('\\'),
        "模板面保证除换行外无需转义"
    );
    format!("\"{}\"", text.replace('\n', "\\n"))
}

#[allow(clippy::panic, clippy::expect_used)]
fn fields_match(output: &RunOutput) {
    let raw = output.raw.clone();
    let delivered = output.normalized.clone().unwrap_or(raw.clone());
    let (raw_note, raw_structured) =
        schema::validate_task(TaskKind::ExplainCode, &raw).expect("原始回复必须过输出契约");
    let (delivered_note, delivered_structured) =
        schema::validate_task(TaskKind::ExplainCode, &delivered).expect("交付回复必须过输出契约");
    let mut fields: Vec<(&str, &str, &str, &str)> = vec![("note", &raw_note, "", &delivered_note)];
    let (
        OutcomeStructured::Code {
            examples: raw_examples,
            ..
        },
        OutcomeStructured::Code {
            examples: delivered_examples,
            ..
        },
    ) = (&raw_structured, &delivered_structured)
    else {
        panic!("ExplainCode 的结构面必须是代码形");
    };
    for (before, after) in raw_examples.iter().zip(delivered_examples.iter()) {
        fields.push(("example", before.as_str(), "example", after.as_str()));
    }
    assert_eq!(
        raw_examples.len(),
        delivered_examples.len(),
        "例句条数不得增删"
    );
    for (field, before, _mid, after) in fields {
        assert_eq!(
            skeleton(before),
            skeleton(after),
            "结构不变被破：字段 {field} 的骨架在闭环后改变"
        );
    }
}

proptest! {
    #[test]
    fn markup_structure_survives_the_mechanical_closed_loop(
        blocks in prop::collection::vec(block(), 2..6),
        slots in prop::collection::vec(0usize..VIOLATIONS.len(), 5),
    ) {
        let doc = document(&blocks, &slots);
        let (output, _calls) = run_reply(&doc);
        fields_match(&output);
    }
}

#[test]
#[allow(clippy::panic, clippy::expect_used)]
fn a_violation_document_lands_a_fix_and_keeps_its_skeleton() {
    let doc = document(
        &[
            Block::Paragraph,
            Block::Table,
            Block::Heading,
            Block::UnorderedList,
        ],
        &[0, 2, 4, 1],
    );
    let (output, _calls) = run_reply(&doc);
    assert!(
        output.normalized.is_some(),
        "违例文档必须真的落了修正，骨架比对才非空洞"
    );
    fields_match(&output);
}
