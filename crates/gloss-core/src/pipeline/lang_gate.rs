//! 输出语言体例门禁的适配层：格式契约模块通过后的第二道内容契约。字段分
//! 派后逐字段调规范引擎（gloss-plumb）判定：解析回复产引擎输入，外部区域
//! 随适配器逐类送入，引擎的发现按规则号映射回现行违约类别（数字组等映射
//! 不进现有类别的规则落通用类别）；音标字段只查字符集（音
//! 标档只启字符集一条规则）；任务契约类违约（禁标记、括注成句、原文重合、
//! 围栏反引号奇偶）恒对修正前的回复判定——先判后修的顺序不得颠倒（机械
//! 通道开启后先修正会把括注成句遮住）。机械通道随档案门槛开启（工作包
//! 5.1）：逐字段先闭环落地机械修正，再对终稿审计出剩余诊断，规范形回复文
//! 本随运行产出交付，桥侧优先取它做完成态解析（设计 6.2）；门槛改回“不自
//! 动改”即整体关闭，回滚是数据变更。嵌入包损坏或引擎运行失败整体让位（不
//! 判不改）并留警告（设计 6.2 失败模式表）；违约进语言修复轮，预算耗尽落
//! 降级标识。判定器是纯函数：不读配置、不碰网络、不识别源语言，只消费任
//! 务输入做重合比对。旧判定器住旧判定模块（legacy），由金样旗标与差分运行
//! 器调用，本批不删。逐字段的审计记录（发现、跨度、外部区域、拼接视图）住
//! 审计模块，判定入口与修复轮共用一次审计的两样产出；机械通道与规范形重
//! 建住机械通道模块。

mod audit;
mod body;
mod char_map;
mod containers;
mod document;
mod legacy;
mod mechanical;
mod overlap;
mod simplified;
mod tables;
mod violation;

#[cfg(test)]
mod tests_fixtures;

pub use legacy::legacy_check;
pub use violation::{LangCategory, LangField, LangViolation};

#[cfg(test)]
pub(crate) use audit::FieldAudit;
pub(crate) use audit::{ReplyAudit, audit_reply};

use std::sync::OnceLock;

use gloss_plumb::engine::{Engine, TargetLang};

use crate::log::{thread, warn};
use crate::model::Lang;
use crate::task::{TaskInput, TaskKind, TaskOutcome};

pub fn check(
    kind: TaskKind,
    target: &Lang,
    input: &TaskInput,
    outcome: &TaskOutcome,
) -> Vec<LangViolation> {
    audit::audit_reply(kind, target, input, outcome).violations
}

pub fn check_rule_ids(
    kind: TaskKind,
    target: &Lang,
    input: &TaskInput,
    outcome: &TaskOutcome,
) -> Vec<String> {
    let audit = audit::audit_reply(kind, target, input, outcome);
    let mut ids: Vec<String> = audit
        .fields
        .iter()
        .flat_map(|field| field.findings.iter())
        .map(|finding| finding.rule.as_str().to_owned())
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

fn engine() -> Option<&'static Engine<'static>> {
    static ENGINE: OnceLock<Option<Engine<'static>>> = OnceLock::new();
    ENGINE
        .get_or_init(|| match gloss_plumb::pack::embedded() {
            Ok(pack) => Some(Engine::new(pack.rules(), pack.profiles(), pack.sheets())),
            Err(error) => {
                warn!(
                    thread = thread::TOKIO,
                    error = %error,
                    "language gate embedded pack failed to load, the gate yields \
                     without judgments"
                );
                None
            }
        })
        .as_ref()
}

fn target_lang(target: &Lang) -> TargetLang {
    match target {
        Lang::Zh => TargetLang::Zh,
        Lang::En => TargetLang::En,
    }
}

pub(crate) fn category_of(rule: &str) -> LangCategory {
    let family = rule.split('.').next().unwrap_or(rule);
    match family {
        "CUS-901" => LangCategory::MarkdownForbidden,
        "CUS-902" => LangCategory::SentenceInParens,
        "CUS-903" => LangCategory::SourceOverlap,
        "CUS-904" => LangCategory::UnclosedContainer,
        "C1-014" | "C1-015" | "C5-030" | "C5-034" | "C5-035" | "CUS-002" => {
            LangCategory::ForeignRun
        }
        "C1-021" | "C1-022" | "CUS-003" => LangCategory::MissingSpace,
        "C1-026" => LangCategory::TraditionalChar,
        "C2-024" | "C2-025" | "C2-028" | "C2-029" | "C2-059" | "CUS-010" => {
            LangCategory::UnclosedContainer
        }
        "C2-031" => LangCategory::SentenceInParens,
        "C1-023" | "C1-024" | "C1-025" | "C1-027" | "C1-028" => LangCategory::NormRule,
        "CUS-004" => LangCategory::EmojiForbidden,
        "CUS-005" => LangCategory::ContainerMixing,
        "CUS-009" => LangCategory::PhoneticCharset,
        "C5-002" | "C5-003" | "C5-004" | "C5-013" | "C5-014" | "C5-015" | "C5-018" | "C5-019"
        | "C5-020" | "C5-021" | "C5-022" | "C5-023" | "C5-024" | "C5-029" | "C5-031" | "C5-032"
        | "C5-033" => LangCategory::NormRule,
        "C5-005" | "C5-006" | "C5-007" | "C5-008" | "C5-009" | "C5-010" | "C5-011" | "C5-012"
        | "C5-016" | "C5-017" | "C5-025" | "C5-026" | "C5-027" | "C5-028" | "C5-036"
        | "CUS-001" => LangCategory::PunctuationMismatch,
        "C1-001" | "C1-002" | "C1-003" | "C1-004" | "C1-005" | "C1-006" | "C1-007" | "C1-008"
        | "C1-009" | "C1-010" | "C1-011" | "C1-012" | "C1-013" | "C1-016" | "C1-017" | "C1-018"
        | "C1-019" | "C1-020" => LangCategory::PunctuationMismatch,
        _ if family.starts_with("C2-") => LangCategory::PunctuationMismatch,
        _ => LangCategory::NormRule,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Lang;
    use crate::task::OutcomeStructured;

    use super::tests_fixtures::{has, outcome, plain, text_input, word_card};

    fn categories(
        kind: TaskKind,
        target: Lang,
        input: &str,
        note: &str,
        structured: OutcomeStructured,
    ) -> Vec<LangCategory> {
        check(
            kind,
            &target,
            &text_input(input),
            &outcome(kind, note, structured),
        )
        .into_iter()
        .map(|violation| violation.category)
        .collect()
    }

    #[test]
    fn bare_latin_flags_and_source_regions_hold_originals() {
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "serendipity",
            "小写外文词 english 混进来了。",
            word_card(None, &[]),
        );
        assert!(has(&violations, LangCategory::ForeignRun));

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "protected",
            "受保护的（protected）的释义。",
            word_card(None, &[]),
        );
        assert!(
            !has(&violations, LangCategory::ForeignRun),
            "a parenthesized term rides the annotation region: {violations:?}"
        );

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "serendipity",
            "“serendipity”（美妙事物）串行放行。",
            word_card(None, &[]),
        );
        assert!(
            violations.is_empty(),
            "a quoted original with its annotation passes: {violations:?}"
        );

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "serendipity",
            "直引号 \"quoted\" 同样放行。",
            word_card(None, &[]),
        );
        assert!(
            !has(&violations, LangCategory::ForeignRun),
            "a straight-quoted original is a region: {violations:?}"
        );
    }

    #[test]
    fn registered_terms_and_pangu_follow_the_legacy_face() {
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "只输出一个 JSON 对象。",
            word_card(None, &[]),
        );
        assert!(
            !has(&violations, LangCategory::ForeignRun)
                && !has(&violations, LangCategory::MissingSpace),
            "a registered bare term with pangu spaces stays legal: {violations:?}"
        );

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "只输出一个JSON对象。",
            word_card(None, &[]),
        );
        assert!(
            has(&violations, LangCategory::MissingSpace),
            "adjacency moves to the spacing rule: {violations:?}"
        );
    }

    #[test]
    fn traditional_flags_outside_and_yields_inside_han_quotes() {
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "這是繁體字。",
            word_card(None, &[]),
        );
        assert!(has(&violations, LangCategory::TraditionalChar));

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "疏证引“這是古籍原文”为据。",
            word_card(None, &[]),
        );
        assert!(
            !has(&violations, LangCategory::TraditionalChar),
            "a han quote yields the traditional-glyph rule: {violations:?}"
        );
    }

    #[test]
    fn math_regions_exempt_their_content_and_punctuation() {
        let violations = categories(
            TaskKind::TranslateSentence,
            Lang::Zh,
            "hello",
            "公式 $English words$ 与 $x$ 里的内容豁免。",
            plain(&[]),
        );
        assert!(
            !has(&violations, LangCategory::ForeignRun)
                && !has(&violations, LangCategory::PunctuationMismatch),
            "{violations:?}"
        );

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "参见（详见 $O(n \\log n)$ 一节）。",
            word_card(None, &[]),
        );
        assert!(
            !has(&violations, LangCategory::ContainerMixing),
            "a formula keeps its paren single-language: {violations:?}"
        );

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "孤立 $ 与 $5 都放行。",
            word_card(None, &[]),
        );
        assert!(
            !has(&violations, LangCategory::PunctuationMismatch),
            "stray dollars are masked on their own: {violations:?}"
        );
    }

    #[test]
    fn markdown_and_code_regions_follow_the_task_policy() {
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "**重点**，english在这里。",
            word_card(None, &[]),
        );
        assert!(
            has(&violations, LangCategory::MarkdownForbidden)
                && has(&violations, LangCategory::ForeignRun),
            "markup syntax flags on plain tasks and the latin run still judges: {violations:?}"
        );

        let violations = categories(
            TaskKind::ExplainCode,
            Lang::Zh,
            "fn main() {}",
            "```rust\nfn main() {}\n```\n成对围栏放行，行内 `code` 也放行。",
            OutcomeStructured::Code {
                examples: Vec::new(),
                code_language: None,
            },
        );
        assert!(
            !has(&violations, LangCategory::UnclosedContainer)
                && !has(&violations, LangCategory::PunctuationMismatch),
            "fenced code regions on markup tasks: {violations:?}"
        );
    }

    #[test]
    fn sentence_parens_still_flag_on_the_raw_reply() {
        let violations = categories(
            TaskKind::TranslateSentence,
            Lang::Zh,
            "hello there",
            "整句进括号（hello there。）要判。",
            plain(&[]),
        );
        assert!(has(&violations, LangCategory::SentenceInParens));

        let violations = categories(
            TaskKind::TranslateSentence,
            Lang::Zh,
            "hello there",
            "短语级括注（hello there）放行。",
            plain(&[]),
        );
        assert!(!has(&violations, LangCategory::SentenceInParens));
    }

    #[test]
    fn task_contract_violations_judge_the_prenormalization_reply() {
        let violations = categories(
            TaskKind::TranslateSentence,
            Lang::Zh,
            "hello there",
            "整句进括号（hello there。）要判。",
            plain(&[]),
        );
        assert!(
            has(&violations, LangCategory::SentenceInParens),
            "the contract verdict never waits for the engine's normalization: {violations:?}"
        );
    }

    #[test]
    fn source_overlap_uses_the_region_stripped_body() {
        let input = "The quick brown fox jumps over the lazy dog near the riverbank";
        let violations = categories(
            TaskKind::TranslateSentence,
            Lang::Zh,
            input,
            &format!("整段照抄要判：{input}"),
            plain(&[]),
        );
        assert!(has(&violations, LangCategory::SourceOverlap));

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "serendipity",
            "术语回标（serendipity）低于阈值放行。",
            word_card(None, &[]),
        );
        assert!(!has(&violations, LangCategory::SourceOverlap));
    }

    #[test]
    fn phonetic_field_checks_the_charset_only() {
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "义释。",
            word_card(Some("/ɡlɒs/"), &[]),
        );
        assert!(!has(&violations, LangCategory::PhoneticCharset));

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "义释。",
            word_card(Some("汉字出界"), &[]),
        );
        assert!(has(&violations, LangCategory::PhoneticCharset));

        let violations = categories(
            TaskKind::TranslateSentence,
            Lang::Zh,
            "hello",
            "译文。",
            plain(&[]),
        );
        assert!(
            !has(&violations, LangCategory::PhoneticCharset),
            "non-word kinds have no phonetic field"
        );
    }

    #[test]
    fn rule_families_map_back_to_the_legacy_categories() {
        assert_eq!(
            category_of("C1-007.character.comma-halfwidth"),
            LangCategory::PunctuationMismatch
        );
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "「」在中文正文里全禁。",
            word_card(None, &[]),
        );
        assert!(has(&violations, LangCategory::PunctuationMismatch));

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "好评👍再见了。",
            word_card(None, &[]),
        );
        assert!(has(&violations, LangCategory::EmojiForbidden));

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "组内混用（中文 english 不行）要判。",
            word_card(None, &[]),
        );
        assert!(has(&violations, LangCategory::ContainerMixing));

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "版本3发布。",
            word_card(None, &[]),
        );
        assert!(has(&violations, LangCategory::MissingSpace));

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "日语残段テスト混进来了。",
            word_card(None, &[]),
        );
        assert!(has(&violations, LangCategory::ForeignRun));
    }

    #[test]
    fn a_b_level_fixable_hit_is_mechanically_fixed() {
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "中文正文里的,英文逗号。",
            word_card(None, &[]),
        );
        assert!(
            violations.is_empty(),
            "a B-level fixable hit is mechanically fixed, no diagnostic rides: {violations:?}"
        );
    }

    #[test]
    fn numeral_and_norm_rules_fall_into_the_generic_category() {
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "样本量10—20～30份。",
            word_card(None, &[]),
        );
        assert!(
            has(&violations, LangCategory::NormRule),
            "a report-only numeral rule carries the generic category: {violations:?}"
        );
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "8月8日在08年。",
            word_card(None, &[]),
        );
        assert!(
            !has(&violations, LangCategory::NormRule),
            "the fixable numeral hit is mechanically fixed: {violations:?}"
        );
    }

    #[test]
    fn unknown_rules_degrade_to_the_generic_category() {
        assert_eq!(
            category_of("C3-019.numeral.time-dot-separator"),
            LangCategory::NormRule
        );
        assert_eq!(
            category_of("CUS-006.custom.gloss-anchor"),
            LangCategory::NormRule
        );
        assert_eq!(category_of("Z9-999.unknown.rule"), LangCategory::NormRule);
        assert_eq!(
            category_of("C2-029.punctuation.bracket-unclosed"),
            LangCategory::UnclosedContainer
        );
    }
}
