//! 修复轮会话组装与降级批注行：三段修复轮（任务、分类、语言）共用一份
//! 骨架（头、行、尾），任务与分类段的行是违约级或细节措辞行；语言段的行
//! 清单由修复件的请求构造聚合（同字段同规则并一行、位置并列升序、按严重
//! 度再按位置排序、封顶交回截断标记），本模块只做框架措辞与对话重拼：行
//! 嵌进框架，位置词按字段渲染，动作措辞取发现自带的引导，引导缺席回落规
//! 则名册的规则名，再回落类别名，三层都缺就落“位置：规则号”短行。回指句
//! 只指称上一条回复的身份。
//!
//! 语言降级的界面批注行与本区同源：公开的批注行清单函数用同一份违约清单
//! 渲染批注行，只换注入的词——位置词是界面文案，规则槽取规则名册（来源规
//! 则号随违约携带，缺号回落类别名册），行式用批注行模板，超限附注册表截
//! 断注；注册表缺席或查键未中得空清单，由界面回落泛化文案。批注行只描述
//! 字段位置与规则，不引回复原文。人机两册在此分道：修复轮的行给模型，批
//! 注行给人，行式与聚合保持单一事实源。

use gloss_plumb::repair::{RepairRequest, RepairRow};

use super::{ChatMessage, PromptRegistry, render_template};
use crate::lang_gate::{LangField, LangViolation, ReplyAudit};
use crate::model::Locale;
use crate::schema::{FormatDetail, Violation};
use crate::wordings;

impl PromptRegistry {
    pub fn render_repair(
        &self,
        locale: Locale,
        violation: Violation,
        detail: Option<FormatDetail>,
    ) -> String {
        let key = detail
            .map(FormatDetail::key)
            .unwrap_or_else(|| violation.key());
        let frame = wordings::frame(locale);
        let row = repair_row(frame, wordings::format_row(locale, key), violation);
        match frame {
            Some(frame) => repair_instruction(frame, &[row], false),
            None => row,
        }
    }

    pub(crate) fn render_language_repair(
        &self,
        locale: Locale,
        audit: &ReplyAudit,
        request: &RepairRequest<'_>,
    ) -> String {
        let frame = wordings::frame(locale);
        let rows: Vec<String> = request
            .rows
            .iter()
            .map(|row| language_row(locale, frame, audit, row))
            .collect();
        let Some(frame) = frame else {
            return rows.join("\n");
        };
        let mut instruction = String::new();
        instruction.push_str(frame.back_reference.trim_end());
        instruction.push('\n');
        instruction.push_str(&repair_instruction(frame, &rows, request.truncated));
        instruction
    }
}

pub(crate) fn repair_conversation(
    base: &[ChatMessage],
    bad: &str,
    instruction: String,
) -> Vec<ChatMessage> {
    let mut messages = Vec::with_capacity(base.len() + 2);
    messages.extend_from_slice(base);
    messages.push(ChatMessage::assistant(bad));
    messages.push(ChatMessage::user(instruction));
    messages
}

fn repair_instruction(frame: &wordings::FrameWording, rows: &[String], truncated: bool) -> String {
    let mut out = String::new();
    out.push_str(frame.header.trim_end());
    for row in rows {
        out.push('\n');
        out.push_str(row);
    }
    if truncated {
        out.push('\n');
        out.push_str(frame.truncated_note.trim_end());
    }
    out.push('\n');
    out.push_str(frame.closing.trim_end());
    out
}

fn repair_row(
    frame: Option<&wordings::FrameWording>,
    wording: Option<&wordings::RowWording>,
    violation: Violation,
) -> String {
    let Some((frame, wording)) = frame.zip(wording) else {
        return violation.to_string();
    };
    render_template(
        &frame.row,
        &[
            ("position", wording.position.as_str()),
            ("rule", violation.key()),
            ("action", wording.action.as_str()),
        ],
    )
}

fn language_row(
    locale: Locale,
    frame: Option<&wordings::FrameWording>,
    audit: &ReplyAudit,
    row: &RepairRow<'_>,
) -> String {
    let position = audit
        .field_at(row.field)
        .map(|field| lang_position(locale, field))
        .unwrap_or_else(|| "reply".to_owned());
    let rule = row.rule.as_str();
    let Some(frame) = frame else {
        return format!("{position}: {rule}");
    };
    let Some(action) = row_action(locale, row) else {
        return format!("{position}: {rule}");
    };
    render_template(
        &frame.row,
        &[
            ("position", position.as_str()),
            ("rule", rule),
            ("action", action.as_str()),
        ],
    )
}

fn row_action(locale: Locale, row: &RepairRow<'_>) -> Option<String> {
    row.action
        .map(str::to_owned)
        .or_else(|| rule_wording(locale, row.rule.as_str()))
        .or_else(|| {
            wordings::violation_name(
                locale,
                crate::lang_gate::category_of(row.rule.as_str()).rule_id(),
            )
            .map(str::to_owned)
        })
}

fn rule_wording(locale: Locale, rule: &str) -> Option<String> {
    let key = rule.to_lowercase().replace('.', "_");
    wordings::rule_name(locale, &key).map(str::to_owned)
}

fn lang_position(locale: Locale, field: LangField) -> String {
    match field {
        LangField::Note => "note".to_owned(),
        LangField::Phonetic => "phonetic".to_owned(),
        LangField::Example(index) => {
            let joined = (index + 1).to_string();
            match example_position_wording(locale, 1, &joined) {
                Some(position) => format!("examples {position}"),
                None => format!("examples[{index}]"),
            }
        }
    }
}

fn example_position_wording(locale: Locale, count: usize, joined: &str) -> Option<String> {
    let position = wordings::example_position(locale)?;
    let template = if count == 1 {
        position.single.as_str()
    } else {
        position.plural.as_str()
    };
    Some(render_template(template, &[("joined", joined)]))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViolationPositions {
    pub note: String,
    pub phonetic: String,
    pub example: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViolationBrief {
    pub rows: Vec<String>,
    pub truncated: bool,
}

pub fn violation_briefs(
    locale: Locale,
    positions: &ViolationPositions,
    violations: &[LangViolation],
    cap: usize,
) -> ViolationBrief {
    let empty = ViolationBrief {
        rows: Vec::new(),
        truncated: false,
    };
    let Some(frame) = wordings::frame(locale) else {
        return empty;
    };
    let mut rows = Vec::new();
    let mut truncated = false;
    for violation in violations {
        if rows.len() == cap {
            truncated = true;
            break;
        }
        let Some(row) = violation_row(locale, frame, positions, violation) else {
            return empty;
        };
        rows.push(row);
    }
    if truncated {
        rows.push(frame.truncated_note.trim_end().to_owned());
    }
    ViolationBrief { rows, truncated }
}

fn violation_row(
    locale: Locale,
    frame: &wordings::FrameWording,
    positions: &ViolationPositions,
    violation: &LangViolation,
) -> Option<String> {
    let rule = wordings::violation_name(locale, violation.category.rule_id()).map(str::to_owned)?;
    let position = match violation.field {
        LangField::Note => positions.note.clone(),
        LangField::Phonetic => positions.phonetic.clone(),
        LangField::Example(index) => positions.example.replace("{{n}}", &(index + 1).to_string()),
    };
    Some(render_template(
        &frame.brief_row,
        &[("position", position.as_str()), ("rule", rule.as_str())],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prompt::Role;

    use gloss_plumb::core::ids::RuleId;
    use gloss_plumb::core::span::Span;
    use gloss_plumb::core::weight::Severity;
    use gloss_plumb::repair::{RequestItem, build_request};

    const ROW_CAP: usize = 12;

    fn brief_positions(locale: Locale) -> super::ViolationPositions {
        match locale {
            Locale::Zh => super::ViolationPositions {
                note: "注".into(),
                phonetic: "音标".into(),
                example: "疏·例句 {{n}}".into(),
            },
            Locale::En => super::ViolationPositions {
                note: "NOTE".into(),
                phonetic: "Phonetics".into(),
                example: "EXP item {{n}}".into(),
            },
        }
    }

    fn rule_id(raw: &str) -> RuleId {
        RuleId::parse(raw).unwrap_or_else(|error| panic!("fixture rule id must parse: {error}"))
    }

    fn span(start: usize, end: usize) -> Span {
        Span::new(start, end).unwrap_or_else(|error| panic!("fixture span must be valid: {error}"))
    }

    fn audit_with(fields: &[(LangField, &str)]) -> ReplyAudit {
        let fields = fields
            .iter()
            .map(|(field, raw)| crate::lang_gate::FieldAudit {
                field: *field,
                chars: raw.chars().collect(),
                external: Vec::new(),
                findings: Vec::new(),
                body: String::new(),
                fixed: None,
            })
            .collect();
        ReplyAudit::render_fixture(fields)
    }

    fn item<'a>(
        field: usize,
        rule: &'a RuleId,
        start: usize,
        end: usize,
        action: Option<&'a str>,
    ) -> RequestItem<'a> {
        RequestItem {
            field,
            rule,
            span: span(start, end),
            severity: Severity::Warning,
            action,
        }
    }

    fn instruction_for(locale: Locale, audit: &ReplyAudit, items: &[RequestItem<'_>]) -> String {
        let request = build_request(items, ROW_CAP);
        PromptRegistry::new().render_language_repair(locale, audit, &request)
    }

    fn instruction_rows(instruction: &str) -> Vec<String> {
        instruction
            .lines()
            .skip_while(|line| !line.contains("违约清单如下"))
            .skip(1)
            .take_while(|line| !line.contains("请逐条修正后") && !line.contains("其余为同类违约"))
            .map(str::to_owned)
            .collect()
    }

    fn row_rule_slot(row: &str) -> Option<(String, String)> {
        let (position, rest) = row.split_once('：')?;
        Some((position.to_owned(), rest.split("——").next()?.to_owned()))
    }

    fn row_action_segment(row: &str) -> String {
        row.split_once('：')
            .expect("row carries the separator")
            .1
            .split("——")
            .nth(1)
            .unwrap_or_default()
            .to_owned()
    }

    #[test]
    fn repair_instruction_renders_without_leftover_placeholders() {
        let registry = PromptRegistry::new();
        let details = [
            None,
            Some(FormatDetail::Fenced),
            Some(FormatDetail::NotAnObject),
            Some(FormatDetail::Truncated),
            Some(FormatDetail::NoteKeyMissing),
            Some(FormatDetail::NoteNotString),
        ];
        for locale in [Locale::Zh, Locale::En] {
            for violation in [
                Violation::EmptyReply,
                Violation::NotJson,
                Violation::MissingNote,
                Violation::KindNotAllowed,
            ] {
                for detail in details {
                    let instruction = registry.render_repair(locale, violation, detail);
                    assert!(
                        !instruction.contains("{{"),
                        "{locale:?} x {violation:?} x {detail:?} leaves a placeholder: \
                         {instruction}"
                    );
                    assert!(
                        !instruction.is_empty(),
                        "{locale:?} x {violation:?} x {detail:?}: the wording keeps the \
                         instruction non-empty"
                    );
                    assert!(
                        instruction.to_lowercase().contains("json"),
                        "{locale:?} x {violation:?} x {detail:?}: the repair prompt must \
                         mention json (the endpoint's JSON-mode gate reads it): {instruction}"
                    );
                }
            }
        }
    }

    const DETAIL_WORDING_CASES: [(FormatDetail, &str, &str, &str, &str); 5] = [
        (
            FormatDetail::Fenced,
            "回复被代码围栏包裹",
            "去掉围栏",
            "wrapped in a code fence",
            "Remove the fence",
        ),
        (
            FormatDetail::NotAnObject,
            "不是对象",
            "改为以花括号开头结尾的单个对象",
            "not an object",
            "single object",
        ),
        (
            FormatDetail::Truncated,
            "对象未闭合",
            "精简内容后完整输出",
            "not closed",
            "Trim the content",
        ),
        (
            FormatDetail::NoteKeyMissing,
            "缺少 `note` 键",
            "补上 `note` 键",
            "missing the `note` key",
            "Add the `note` key",
        ),
        (
            FormatDetail::NoteNotString,
            "不是非空字符串",
            "改为非空字符串",
            "non-empty string",
            "non-empty string",
        ),
    ];

    #[test]
    fn repair_instruction_composes_the_detail_wording_onto_the_skeleton() {
        let registry = PromptRegistry::new();
        for locale in [Locale::Zh, Locale::En] {
            for (detail, zh_position, zh_action, en_position, en_action) in DETAIL_WORDING_CASES {
                let instruction = registry.render_repair(locale, Violation::NotJson, Some(detail));
                let (needle, action) = match locale {
                    Locale::Zh => (zh_position, zh_action),
                    Locale::En => (en_position, en_action),
                };
                assert!(
                    instruction.contains(needle) && instruction.contains(action),
                    "{locale:?} x {detail:?}: the detail position and action ride the \
                     instruction: {instruction}"
                );
                assert!(
                    instruction.contains("NotJson"),
                    "{locale:?} x {detail:?}: the row names the violated rule id: \
                     {instruction}"
                );
                for marker in ["MARKER", "{\"note\":\"", "选区原文"] {
                    assert!(
                        !instruction.contains(marker),
                        "{locale:?} x {detail:?}: the detail wording carries structural \
                         facts only, never reply content ({marker}): {instruction}"
                    );
                }
            }
        }
    }

    #[test]
    fn repair_instruction_without_detail_rides_the_violation_level_row() {
        let registry = PromptRegistry::new();
        for locale in [Locale::Zh, Locale::En] {
            let prose = registry.render_repair(Locale::Zh, Violation::NotJson, None);
            assert!(
                prose.contains("回复不是裸 JSON 对象：NotJson——"),
                "the violation-level row carries position, rule id and action: {prose}"
            );
            let en = registry.render_repair(Locale::En, Violation::NotJson, None);
            assert!(
                en.contains("not a bare JSON object: NotJson — "),
                "the violation-level row carries position, rule id and action: {en}"
            );
            for violation in [Violation::EmptyReply, Violation::KindNotAllowed] {
                let instruction = registry.render_repair(locale, violation, None);
                assert!(
                    instruction.contains(violation.key()),
                    "{locale:?} x {violation:?}: every violation maps into the instruction: \
                     {instruction}"
                );
                assert!(
                    !instruction.contains("{{"),
                    "{locale:?} x {violation:?}: no leftover placeholders: {instruction}"
                );
            }
        }
        let zh = registry.render_repair(Locale::Zh, Violation::KindNotAllowed, None);
        assert!(
            !zh.contains("{\"kind\"") && !zh.contains("{\"note\""),
            "the repair instruction no longer quotes a contract schema line: {zh}"
        );
    }

    #[test]
    fn repair_row_falls_back_to_the_display_wording_when_the_registry_is_missing() {
        let violation = Violation::NotJson;
        assert_eq!(
            repair_row(None, None, violation),
            violation.to_string(),
            "without the frame the row degrades to the fixed violation wording"
        );
        let frame = crate::wordings::frame(Locale::Zh).expect("the embedded registry parses");
        assert_eq!(
            repair_row(Some(frame), None, violation),
            violation.to_string(),
            "a missing wording key degrades to the fixed violation wording"
        );
    }

    #[test]
    fn language_repair_instruction_carries_the_row_list_only() {
        let audit = audit_with(&[(LangField::Note, "占位文本"), (LangField::Example(0), "例")]);
        let spacing = rule_id("CUS-003.custom.pangu");
        let foreign = rule_id("C5-034.mixed.bare-latin-annotate");
        let items = [
            item(0, &spacing, 2, 3, Some("补一个半角空格")),
            item(1, &foreign, 0, 2, Some("只留单一语言")),
        ];
        for locale in [Locale::Zh, Locale::En] {
            let instruction = instruction_for(locale, &audit, &items);
            assert!(
                !instruction.contains("{{"),
                "{locale:?} leaves a placeholder: {instruction}"
            );
            assert!(
                instruction.contains("CUS-003.custom.pangu")
                    && instruction.contains("C5-034.mixed.bare-latin-annotate"),
                "every rule id rides the list: {instruction}"
            );
            assert!(
                !instruction.contains("占位文本") && !instruction.contains("例）"),
                "the instruction carries positions and rule ids, never reply text: \
                 {instruction}"
            );
            assert!(
                instruction.to_lowercase().contains("json"),
                "the language repair prompt must mention json (the endpoint's JSON-mode gate \
                 reads it): {instruction}"
            );
        }
        let zh = instruction_for(Locale::Zh, &audit, &items);
        assert!(
            zh.starts_with("你在上一条回复中的输出即反例。"),
            "the back reference names the previous reply's identity only: {zh}"
        );
        let rows = instruction_rows(&zh);
        assert_eq!(rows.len(), 2, "distinct rules keep their own rows: {zh}");
        assert!(
            rows[0].starts_with("examples 第 1 条：C5-034.mixed.bare-latin-annotate——")
                && rows[1].starts_with("note：CUS-003.custom.pangu——"),
            "rows sort by first position and carry field, rule id, action: {zh}"
        );
        let en = instruction_for(Locale::En, &audit, &items);
        assert!(
            en.starts_with("The output in your previous reply is the counterexample.")
                && en.contains("examples item 1: C5-034.mixed.bare-latin-annotate — "),
            "the en back reference and localized position hold: {en}"
        );
    }

    #[test]
    fn language_repair_merges_same_field_and_rule_into_one_row() {
        let audit = audit_with(&[(LangField::Note, "占位文本")]);
        let spacing = rule_id("CUS-003.custom.pangu");
        let foreign = rule_id("C5-034.mixed.bare-latin-annotate");
        let items = [
            item(0, &spacing, 2, 3, Some("补空格")),
            item(0, &spacing, 7, 8, Some("补空格")),
            item(0, &spacing, 2, 3, Some("补空格")),
            item(0, &foreign, 0, 1, Some("单一语言")),
        ];
        let zh = instruction_for(Locale::Zh, &audit, &items);
        let rows = instruction_rows(&zh);
        assert_eq!(
            rows.len(),
            2,
            "same-field same-rule hits merge into one row, other rules keep theirs: {zh}"
        );
        assert_eq!(
            rows.iter()
                .filter(|row| row.contains("CUS-003.custom.pangu"))
                .count(),
            1,
            "the merged spacing row appears once: {zh}"
        );
    }

    #[test]
    fn language_repair_sorts_rows_by_severity_then_first_position() {
        let audit = audit_with(&[(LangField::Note, "占位文本")]);
        let spacing = rule_id("CUS-003.custom.pangu");
        let quote = rule_id("C2-022.punctuation.quote-straight");
        let early = RequestItem {
            field: 0,
            rule: &spacing,
            span: span(2, 3),
            severity: Severity::Warning,
            action: Some("补空格"),
        };
        let late = RequestItem {
            field: 0,
            rule: &spacing,
            span: span(9, 10),
            severity: Severity::Warning,
            action: Some("补空格"),
        };
        let error_quote = RequestItem {
            field: 0,
            rule: &quote,
            span: span(4, 5),
            severity: Severity::Error,
            action: Some("按语境改引号"),
        };
        let zh = instruction_for(Locale::Zh, &audit, &[early, late, error_quote]);
        let rows = instruction_rows(&zh);
        assert_eq!(rows.len(), 2, "{zh}");
        assert!(
            rows[0].contains("C2-022.punctuation.quote-straight"),
            "the error-severity row leads: {zh}"
        );
        assert!(
            rows[1].contains("CUS-003.custom.pangu"),
            "the warning row follows: {zh}"
        );
    }

    #[test]
    fn language_repair_falls_back_to_rule_names_then_category_names() {
        let audit = audit_with(&[(LangField::Note, "占位文本")]);
        let guided = rule_id("CUS-003.custom.pangu");
        let named = rule_id("C3-001.numeral.measure-arabic");
        let guided_items = [item(0, &guided, 2, 3, Some("补一个半角空格"))];
        let guided_row = {
            let request = build_request(&guided_items, ROW_CAP);
            PromptRegistry::new().render_language_repair(Locale::Zh, &audit, &request)
        };
        assert!(
            guided_row.contains("补一个半角空格"),
            "the guide action rides verbatim: {guided_row}"
        );
        let named_items = [item(0, &named, 2, 3, None)];
        let named_row = {
            let request = build_request(&named_items, ROW_CAP);
            PromptRegistry::new().render_language_repair(Locale::Zh, &audit, &request)
        };
        assert!(
            named_row.contains("计量数值的汉字数字应采用阿拉伯数字"),
            "a guideless rule falls back to the registry rule name: {named_row}"
        );
        assert!(
            !named_row.contains("{{"),
            "no placeholder survives the fallback: {named_row}"
        );
    }

    #[test]
    fn language_repair_degrades_to_position_and_rule_lines_without_the_registry() {
        let audit = audit_with(&[(LangField::Note, "占位文本")]);
        let spacing = rule_id("CUS-003.custom.pangu");
        let items = [item(0, &spacing, 2, 3, Some("补空格"))];
        let request = build_request(&items, ROW_CAP);
        let lines: Vec<String> = request
            .rows
            .iter()
            .map(|row| super::language_row(Locale::Zh, None, &audit, row))
            .collect();
        assert_eq!(
            lines,
            vec!["note: CUS-003.custom.pangu".to_owned()],
            "without the frame each row degrades to the position and rule id line"
        );
    }

    #[test]
    fn language_repair_caps_rows_and_appends_the_truncated_note() {
        let audit = audit_with(&[(LangField::Note, "占位文本")]);
        let rules: Vec<RuleId> = [
            "C1-007.character.comma-halfwidth",
            "C1-008.character.period-halfwidth",
            "C1-009.character.semicolon-halfwidth",
            "C1-010.character.colon-halfwidth",
            "C1-011.character.question-halfwidth",
            "C1-012.character.exclamation-halfwidth",
            "C1-013.character.parenthesis-halfwidth",
            "C1-017.character.tilde-halfwidth",
            "C1-018.character.ellipsis-halfwidth",
            "C1-019.character.double-hyphen",
            "C1-020.character.nbsp",
            "C1-023.character.compat-chars",
            "C1-024.character.kokuji-gukja",
        ]
        .iter()
        .map(|raw| rule_id(raw))
        .collect();
        let items: Vec<RequestItem<'_>> = rules
            .iter()
            .enumerate()
            .map(|(index, rule)| item(0, rule, index, index + 1, None))
            .collect();
        let zh = instruction_for(Locale::Zh, &audit, &items);
        let rows = instruction_rows(&zh);
        assert_eq!(
            rows.len(),
            ROW_CAP,
            "the list caps at the budget after aggregation: {zh}"
        );
        assert!(
            zh.contains("其余为同类违约，一并修正。"),
            "the truncated note rides the capped list: {zh}"
        );
    }

    #[test]
    fn language_repair_within_the_cap_carries_no_truncated_note() {
        let audit = audit_with(&[(LangField::Note, "占位文本")]);
        let spacing = rule_id("CUS-003.custom.pangu");
        let foreign = rule_id("C5-034.mixed.bare-latin-annotate");
        let items = [
            item(0, &spacing, 2, 3, Some("补空格")),
            item(0, &foreign, 0, 1, Some("单一语言")),
        ];
        let zh = instruction_for(Locale::Zh, &audit, &items);
        assert!(
            !zh.contains("其余为同类违约"),
            "a list within the cap carries no truncated note: {zh}"
        );
    }

    #[test]
    fn language_repair_rows_cover_the_legacy_rendering_item_by_item() {
        let audit = audit_with(&[
            (LangField::Note, "占位文本"),
            (LangField::Phonetic, "音标"),
            (LangField::Example(0), "例一"),
            (LangField::Example(1), "例二"),
        ]);
        let spacing = rule_id("CUS-003.custom.pangu");
        let foreign = rule_id("C5-034.mixed.bare-latin-annotate");
        let quote = rule_id("C2-022.punctuation.quote-straight");
        let items = [
            item(0, &spacing, 2, 3, Some("补空格")),
            item(0, &spacing, 5, 6, Some("补空格")),
            item(0, &foreign, 0, 1, Some("单一语言")),
            item(2, &foreign, 0, 1, Some("单一语言")),
            item(3, &foreign, 0, 1, Some("单一语言")),
            item(1, &quote, 0, 1, Some("按语境改")),
        ];
        let zh = instruction_for(Locale::Zh, &audit, &items);
        let rows = instruction_rows(&zh);
        let covered: Vec<(String, String)> =
            rows.iter().filter_map(|row| row_rule_slot(row)).collect();
        let legacy = [
            ("note", "MissingSpace"),
            ("note", "ForeignRun"),
            ("phonetic", "PunctuationMismatch"),
            ("examples 第 1 条", "ForeignRun"),
            ("examples 第 2 条", "ForeignRun"),
        ];
        for (position, category) in legacy {
            let covered_here = covered.iter().any(|(new_position, new_rule)| {
                new_position == position
                    && crate::lang_gate::category_of(new_rule).rule_id() == category
            });
            assert!(
                covered_here,
                "the legacy row {position}:{category} must be covered by the new rows \
                 ({covered:?}): {zh}"
            );
        }
        for row in &rows {
            let action = row_action_segment(row);
            assert!(
                !action.trim().is_empty(),
                "every row resolves an action (guide, rule name or category name): {row}"
            );
        }
    }

    #[test]
    fn violation_briefs_render_human_position_and_rule_names_on_the_shared_row() {
        let violations = [
            LangViolation::new(
                LangField::Note,
                crate::lang_gate::LangCategory::MissingSpace,
            ),
            LangViolation::new(
                LangField::Example(1),
                crate::lang_gate::LangCategory::ForeignRun,
            ),
            LangViolation::new(
                LangField::Example(4),
                crate::lang_gate::LangCategory::ForeignRun,
            ),
        ];
        let zh = super::violation_briefs(Locale::Zh, &brief_positions(Locale::Zh), &violations, 12);
        assert!(
            zh.rows[0].starts_with("注：缺空格"),
            "the rule slot rides the category short name: {:?}",
            zh.rows
        );
        assert!(
            zh.rows[1].starts_with("疏·例句 2：夹外文"),
            "the example position fills the placeholder with its index: {:?}",
            zh.rows
        );
        assert_eq!(
            zh.rows.len(),
            3,
            "one row per field and category: {:?}",
            zh.rows
        );
        assert!(!zh.truncated);

        let en = super::violation_briefs(Locale::En, &brief_positions(Locale::En), &violations, 12);
        assert!(
            en.rows[0].starts_with("NOTE: spacing"),
            "the human rule name rides the en registry: {:?}",
            en.rows
        );
        assert!(
            en.rows[1].starts_with("EXP item 2: foreign text"),
            "merged indices ride the localized position: {:?}",
            en.rows
        );
    }

    #[test]
    fn violation_briefs_carry_structural_facts_only_without_leftover_placeholders() {
        let violations = [
            LangViolation::new(LangField::Note, crate::lang_gate::LangCategory::ForeignRun),
            LangViolation::new(
                LangField::Phonetic,
                crate::lang_gate::LangCategory::PhoneticCharset,
            ),
            LangViolation::new(
                LangField::Example(0),
                crate::lang_gate::LangCategory::TraditionalChar,
            ),
        ];
        for locale in [Locale::Zh, Locale::En] {
            let briefs = super::violation_briefs(locale, &brief_positions(locale), &violations, 12);
            assert_eq!(briefs.rows.len(), 3, "{locale:?}");
            for row in &briefs.rows {
                assert!(
                    !row.contains("{{"),
                    "{locale:?}: no placeholder survives the render: {row}"
                );
                for marker in ["MARKER", "中文word", "{\"note\""] {
                    assert!(
                        !row.contains(marker),
                        "{locale:?}: the brief carries positions and rule names only, never \
                         reply content ({marker}): {row}"
                    );
                }
            }
        }
    }

    #[test]
    fn violation_briefs_cap_rows_and_append_the_truncated_note() {
        let violations: Vec<LangViolation> = [
            crate::lang_gate::LangCategory::ForeignRun,
            crate::lang_gate::LangCategory::TraditionalChar,
            crate::lang_gate::LangCategory::PunctuationMismatch,
            crate::lang_gate::LangCategory::MissingSpace,
            crate::lang_gate::LangCategory::EmojiForbidden,
            crate::lang_gate::LangCategory::MarkdownForbidden,
        ]
        .into_iter()
        .map(|category| LangViolation::new(LangField::Note, category))
        .collect();
        let zh = super::violation_briefs(Locale::Zh, &brief_positions(Locale::Zh), &violations, 5);
        assert_eq!(
            zh.rows.len(),
            6,
            "the cap holds five rows and the truncated note rides as the last row: {:?}",
            zh.rows
        );
        assert!(zh.truncated);
        assert_eq!(
            zh.rows[5], "其余为同类违约，一并修正。",
            "the truncated note is the registry wording, not a ui copy: {:?}",
            zh.rows
        );

        let within =
            super::violation_briefs(Locale::Zh, &brief_positions(Locale::Zh), &violations, 12);
        assert_eq!(
            within.rows.len(),
            6,
            "a list within the cap carries every row without the note: {:?}",
            within.rows
        );
        assert!(!within.truncated);
    }

    #[test]
    fn violation_briefs_of_an_empty_list_stay_empty_without_a_truncated_note() {
        let briefs = super::violation_briefs(Locale::Zh, &brief_positions(Locale::Zh), &[], 5);
        assert!(briefs.rows.is_empty());
        assert!(!briefs.truncated);
    }

    #[test]
    fn repair_conversation_replays_the_history_with_the_bad_reply() {
        use super::repair_conversation;

        let base = vec![ChatMessage::system("契约"), ChatMessage::user("gloss 原文")];
        let repaired = repair_conversation(&base, "上一轮的坏回复", "纠错指令".to_owned());
        let roles: Vec<Role> = repaired.iter().map(|m| m.role).collect();
        assert_eq!(
            roles,
            [Role::System, Role::User, Role::Assistant, Role::User],
            "[system][user 原文][assistant 坏回复][user 纠错指令]"
        );
        assert_eq!(repaired[0], base[0], "the system prompt rides verbatim");
        assert_eq!(
            repaired[1], base[1],
            "the original user turn rides verbatim"
        );
        assert_eq!(
            repaired[2],
            ChatMessage::assistant("上一轮的坏回复"),
            "the bad reply rides as history"
        );
    }
}
