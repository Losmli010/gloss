//! 输出语言体例门禁的适配层：格式契约模块通过后的第二道内容契约。字段分
//! 派后逐字段调规范引擎（gloss-plumb）判定：解析回复产引擎输入，外部区域
//! 随适配器逐类送入，引擎的发现按规则号映射回现行违约类别（数字组等映射
//! 不进现有类别的规则落通用类别）；音标字段只查字符集（音
//! 标档只启字符集一条规则）；任务契约类违约（禁标记、括注成句、原文重合、
//! 围栏反引号奇偶）在本件对修正前的回复判定——此批机械通道关闭，引擎只审
//! 不改，修正前后同一份文本；机械通道开启（工作包 5.1）后本顺序不得颠倒。
//! 嵌入包损坏或引擎运行失败整体让位（不判不改）并留警告（设计 6.2 失败模
//! 式表）；违约进语言修复轮，预算耗尽落降级标识。判定器是纯函数：不读配
//! 置、不碰网络、不识别源语言，只消费任务输入做重合比对。旧判定器住旧判定
//! 模块（legacy），由金样旗标与差分运行器调用，本批不删。

mod body;
mod char_map;
mod containers;
mod document;
mod legacy;
mod overlap;
mod simplified;
mod tables;
mod violation;

#[cfg(test)]
mod tests_fixtures;

pub use legacy::legacy_check;
pub use violation::{LangCategory, LangField, LangViolation};

use std::sync::OnceLock;

use gloss_plumb::engine::{Engine, Field, Selection, TargetLang};

use crate::log::{thread, warn};
use crate::model::Lang;
use crate::task::{OutcomeStructured, TaskInput, TaskKind, TaskOutcome};

use tables::{LangPolicy, TaskPolicy};

pub fn check(
    kind: TaskKind,
    target: &Lang,
    input: &TaskInput,
    outcome: &TaskOutcome,
) -> Vec<LangViolation> {
    let mut violations = Vec::new();
    let mut bodies: Vec<(LangField, String)> = Vec::new();
    let lang = tables::lang_policy(target);
    let task = tables::task_policy(kind);
    scan_field(
        kind,
        target,
        &lang,
        &task,
        LangField::Note,
        &outcome.note,
        &mut violations,
        &mut bodies,
    );
    for (index, example) in outcome.structured.examples().iter().enumerate() {
        scan_field(
            kind,
            target,
            &lang,
            &task,
            LangField::Example(index),
            example,
            &mut violations,
            &mut bodies,
        );
    }
    if let OutcomeStructured::WordCard {
        phonetic: Some(phonetic),
        ..
    } = &outcome.structured
    {
        check_phonetic(target, phonetic, &mut violations);
    }
    if let TaskInput::Text { text } = input {
        overlap::check_overlap(text, &bodies, &mut violations);
    }
    violations.sort_unstable();
    violations.dedup();
    violations
}

#[allow(clippy::too_many_arguments)]
fn scan_field(
    kind: TaskKind,
    target: &Lang,
    lang: &LangPolicy,
    task: &TaskPolicy,
    field: LangField,
    raw: &str,
    violations: &mut Vec<LangViolation>,
    bodies: &mut Vec<(LangField, String)>,
) {
    let document = document::parse_field(task.markdown_allowed, task.quote_container, target, raw);
    let chars: Vec<char> = raw.chars().collect();
    if document.markdown_forbidden {
        violations.push(LangViolation::new(field, LangCategory::MarkdownForbidden));
    }
    if document::odd_markdown_pairs(task.markdown_allowed, raw) {
        violations.push(LangViolation::new(field, LangCategory::UnclosedContainer));
    }
    audit_field(field, kind, target, raw, &document, violations);
    let scan = container_scan(lang, task, &chars, &document);
    let contents: Vec<(usize, usize)> = scan
        .containers
        .iter()
        .map(|container| (container.open + 1, container.close - 1))
        .collect();
    if kind == TaskKind::TranslateSentence {
        sentence_parens(field, &chars, &scan, &document, violations);
    }
    bodies.push((
        field,
        overlap_body(lang, task, &chars, &document, &contents),
    ));
}

#[allow(
    clippy::too_many_arguments,
    reason = "适配层的字段审计面：字段位、任务、目标语言、原文、区域收集与产物一次交齐"
)]
fn audit_field(
    field: LangField,
    kind: TaskKind,
    target: &Lang,
    raw: &str,
    document: &document::FieldDocument,
    violations: &mut Vec<LangViolation>,
) {
    let Some(engine) = engine() else {
        return;
    };
    let profile_id = tables::profile_id(kind, target);
    let Some(profile) = engine.profile(profile_id) else {
        warn!(
            thread = thread::TOKIO,
            profile = profile_id,
            "language gate profile is missing from the embedded pack, the field yields"
        );
        return;
    };
    let field_view = Field::with_opaque(raw, &document.external).unwrap_or_else(|error| {
        warn!(
            thread = thread::TOKIO,
            error = %error,
            "language gate regions are ill-formed, the field yields"
        );
        Field::plain(raw)
    });
    let sel = Selection::field(target_lang(target), &profile.enabled, &profile.advised);
    match engine.audit(&field_view, &sel) {
        Ok(findings) => {
            for finding in findings {
                violations.push(LangViolation::new(
                    field,
                    category_of(finding.rule().as_str()),
                ));
            }
        }
        Err(error) => warn!(
            thread = thread::TOKIO,
            error = %error,
            "language gate engine audit failed, the field yields without judgments"
        ),
    }
}

fn check_phonetic(target: &Lang, phonetic: &str, violations: &mut Vec<LangViolation>) {
    let Some(engine) = engine() else {
        return;
    };
    let Some(profile) = engine.profile(tables::PHONETIC_PROFILE) else {
        warn!(
            thread = thread::TOKIO,
            profile = tables::PHONETIC_PROFILE,
            "language gate phonetic profile is missing from the embedded pack, the field yields"
        );
        return;
    };
    let sel = Selection::field(target_lang(target), &profile.enabled, &profile.advised);
    match engine.audit(&Field::plain(phonetic), &sel) {
        Ok(findings) if !findings.is_empty() => violations.push(LangViolation::new(
            LangField::Phonetic,
            LangCategory::PhoneticCharset,
        )),
        Ok(_) => {}
        Err(error) => warn!(
            thread = thread::TOKIO,
            error = %error,
            "language gate phonetic audit failed, the field yields without judgments"
        ),
    }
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

fn sentence_parens(
    field: LangField,
    chars: &[char],
    scan: &containers::Scan,
    document: &document::FieldDocument,
    violations: &mut Vec<LangViolation>,
) {
    for container in scan.containers.iter().filter(|c| !c.is_quote) {
        let direct = containers::subtract_math(
            &containers::direct_ranges(&scan.containers, container),
            &document.math,
        );
        containers::check_sentence_parens(field, chars, &direct, violations);
    }
}

fn overlap_body(
    lang: &LangPolicy,
    task: &TaskPolicy,
    chars: &[char],
    document: &document::FieldDocument,
    contents: &[(usize, usize)],
) -> String {
    let mut masked: Vec<(usize, usize)> = contents.to_vec();
    masked.extend(document.external.iter().copied());
    let ranges = body::body_ranges(chars.len(), &document.math, &masked);
    let body = body::BodyCheck {
        lang,
        task,
        field: LangField::Note,
        chars,
        ranges: &ranges,
    };
    let mut out = String::new();
    for &(start, end) in &ranges {
        for &c in chars.iter().take(end).skip(start) {
            if body.is_delimiter(c) {
                continue;
            }
            out.push(c);
        }
    }
    out
}

fn container_scan(
    lang: &LangPolicy,
    task: &TaskPolicy,
    chars: &[char],
    document: &document::FieldDocument,
) -> containers::Scan {
    let mask = document::mask_of(chars.len(), &document.external);
    containers::scan_containers(chars, &mask, lang, task.quote_container)
}

fn category_of(rule: &str) -> LangCategory {
    let family = rule.split('.').next().unwrap_or(rule);
    match family {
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
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "中文正文里的,英文逗号。",
            word_card(None, &[]),
        );
        assert!(has(&violations, LangCategory::PunctuationMismatch));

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
    fn numeral_and_norm_rules_fall_into_the_generic_category() {
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "8月8日在08年。",
            word_card(None, &[]),
        );
        assert!(
            has(&violations, LangCategory::NormRule),
            "numeral rules carry the generic category: {violations:?}"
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
