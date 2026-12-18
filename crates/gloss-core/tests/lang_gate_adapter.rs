//! 语言门适配器的集成测试（第一层，进程内时序）：从公共判定入口
//! （lang_gate::check）驱动，锁两件事——外部区域随适配器逐类送入（行内码、
//! 围栏、公式定界区、链接目标、表格分隔行、装原文的引语、参考文献块；装汉
//! 字的引语只让繁体字形条让开），与引擎发现按规则号映射回现行类别（含通用
//! 类别承接）。断言可观察契约：违约类别集合，不碰引擎内部状态。

use gloss_core::lang_gate::{LangCategory, LangField, LangViolation, check};
use gloss_core::model::Lang;
use gloss_core::task::{OutcomeStructured, TaskInput, TaskKind, TaskOutcome};

fn word_card(phonetic: Option<&str>, examples: &[&str]) -> OutcomeStructured {
    OutcomeStructured::WordCard {
        phonetic: phonetic.map(str::to_owned),
        examples: examples.iter().map(|s| (*s).to_owned()).collect(),
    }
}

fn plain(examples: &[&str]) -> OutcomeStructured {
    OutcomeStructured::Plain {
        examples: examples.iter().map(|s| (*s).to_owned()).collect(),
    }
}

fn categories(
    kind: TaskKind,
    target: Lang,
    input: &str,
    note: &str,
    structured: OutcomeStructured,
) -> Vec<LangCategory> {
    let input = TaskInput::Text {
        text: input.to_owned(),
    };
    let outcome = TaskOutcome {
        kind,
        note: note.to_owned(),
        structured,
        degraded: false,
        lang_violations: Vec::new(),
    };
    check(kind, &target, &input, &outcome)
        .into_iter()
        .map(|violation| violation.category)
        .collect()
}

fn has(violations: &[LangCategory], category: LangCategory) -> bool {
    violations.contains(&category)
}

#[test]
fn sentence_parens_covers_cross_target_bracket_pairs() {
    let violations = categories(
        TaskKind::TranslateSentence,
        Lang::Zh,
        "hello",
        "整句译文。(Notes on it.)",
        plain(&[]),
    );
    assert!(
        has(&violations, LangCategory::SentenceInParens),
        "a halfwidth bracket interior closing on a final judges in the zh scene: {violations:?}"
    );

    let violations = categories(
        TaskKind::TranslateSentence,
        Lang::Zh,
        "hello",
        "短语级括号(Notes on it)放行。",
        plain(&[]),
    );
    assert!(
        !has(&violations, LangCategory::SentenceInParens),
        "a phrase-level halfwidth annotation without a final stays clean: {violations:?}"
    );

    let violations = categories(
        TaskKind::TranslateSentence,
        Lang::En,
        "hello",
        "The reply。（Notes here。）",
        plain(&[]),
    );
    assert!(
        has(&violations, LangCategory::SentenceInParens),
        "a fullwidth bracket interior closing on a final judges in the en scene: {violations:?}"
    );
}

#[test]
fn cross_target_bracket_interiors_stay_out_of_the_overlap_body() {
    let source = "the quick brown fox jumps over";
    let violations = categories(
        TaskKind::TranslateWord,
        Lang::Zh,
        source,
        "赤狐跃过，the quick brown fox jumps over 就在这里。",
        word_card(None, &[]),
    );
    assert!(
        has(&violations, LangCategory::SourceOverlap),
        "bare source text matches: {violations:?}"
    );

    for (open, close, kind) in [('(', ')', "halfwidth"), ('（', '）', "fullwidth")] {
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            source,
            &format!("赤狐跃过，{open}the quick brown fox jumps over{close}就在这里。"),
            word_card(None, &[]),
        );
        assert!(
            !has(&violations, LangCategory::SourceOverlap),
            "the {kind} bracket interior rides out of the overlap body: {violations:?}"
        );
    }
}

#[test]
fn markdown_regions_keep_code_fences_and_links_out_of_prose_judgment() {
    let violations = categories(
        TaskKind::ExplainCode,
        Lang::Zh,
        "fn main() {}",
        "```rust\nfn main() {}\n```\n成对围栏放行，行内 `pip install` 也放行，见 [手册](https://a.b) 一节。",
        OutcomeStructured::Code {
            examples: Vec::new(),
            code_language: None,
        },
    );
    assert!(
        !has(&violations, LangCategory::UnclosedContainer)
            && !has(&violations, LangCategory::PunctuationMismatch)
            && !has(&violations, LangCategory::ForeignRun),
        "fence, inline code and link destination ride external regions: {violations:?}"
    );
}

#[test]
fn math_regions_exempt_delimited_content_and_stray_dollars() {
    let violations = categories(
        TaskKind::TranslateSentence,
        Lang::Zh,
        "hello",
        "公式 $English words$ 与 $x$ 里的内容豁免，孤立 $ 与 $5 都放行。",
        plain(&[]),
    );
    assert!(
        !has(&violations, LangCategory::ForeignRun)
            && !has(&violations, LangCategory::PunctuationMismatch),
        "{violations:?}"
    );
}

#[test]
fn source_language_quotes_and_annotations_stay_whole_regions() {
    let violations = categories(
        TaskKind::TranslateWord,
        Lang::Zh,
        "serendipity",
        "“serendipity”（美妙事物）串行放行，直引号 \"quoted\" 同样放行。",
        word_card(None, &[]),
    );
    assert!(
        violations.is_empty(),
        "a quoted original with its annotation passes: {violations:?}"
    );
}

#[test]
fn table_separator_rows_and_reference_blocks_stay_out_of_judgment() {
    let violations = categories(
        TaskKind::ExplainCode,
        Lang::Zh,
        "fn main() {}",
        "见下表。\n|---|---|\n\n参考文献\n[1] 张三. 题名. 2024.",
        OutcomeStructured::Code {
            examples: Vec::new(),
            code_language: None,
        },
    );
    assert!(
        violations.is_empty(),
        "the separator row's dashes and the references block are external: {violations:?}"
    );
}

#[test]
fn han_quotes_yield_only_the_traditional_glyph_rule() {
    let violations = categories(
        TaskKind::TranslateWord,
        Lang::Zh,
        "gloss",
        "疏证引“這是古籍原文”为据。",
        word_card(None, &[]),
    );
    assert!(
        !has(&violations, LangCategory::TraditionalChar),
        "a han quote yields the traditional rule: {violations:?}"
    );

    let violations = categories(
        TaskKind::TranslateWord,
        Lang::Zh,
        "gloss",
        "這是繁體字。",
        word_card(None, &[]),
    );
    assert!(has(&violations, LangCategory::TraditionalChar));
}
fn assert_family(note: &str, structured: OutcomeStructured, category: LangCategory) {
    let violations = categories(TaskKind::TranslateWord, Lang::Zh, "gloss", note, structured);
    assert!(
        has(&violations, category),
        "{category:?} mapping broke: {note} -> {violations:?}"
    );
}

#[test]
fn footnote_definition_lines_stay_out_of_punctuation_judgment() {
    let violations = categories(
        TaskKind::ExplainCode,
        Lang::Zh,
        "fn main() {}",
        "结论见正文。[^1]\n\n[^1]: 参见手册（2024 版）。",
        OutcomeStructured::Code {
            examples: Vec::new(),
            code_language: None,
        },
    );
    assert!(
        !has(&violations, LangCategory::PunctuationMismatch)
            && !has(&violations, LangCategory::NormRule),
        "the definition line's halfwidth colon rides an external region: {violations:?}"
    );
}

#[test]
fn rule_families_map_back_to_registered_categories() {
    assert_family(
        "版本3发布。",
        word_card(None, &[]),
        LangCategory::MissingSpace,
    );
    assert_family(
        "组内混杂（中文 english 都有）要判。",
        word_card(None, &[]),
        LangCategory::ContainerMixing,
    );
    let violations = categories(
        TaskKind::TranslateSentence,
        Lang::Zh,
        "hello there",
        "整句进括号（hello there。）要判。",
        plain(&[]),
    );
    assert!(
        has(&violations, LangCategory::SentenceInParens),
        "C2-031 → 括注成句: {violations:?}"
    );
}

#[test]
fn numeral_and_norm_findings_carry_the_generic_category() {
    let violations = categories(
        TaskKind::TranslateWord,
        Lang::Zh,
        "gloss",
        "样本量10—20～30份。",
        word_card(None, &[]),
    );
    assert!(
        has(&violations, LangCategory::NormRule),
        "数字组映射不进现行类别，落通用类别: {violations:?}"
    );
}

#[test]
fn phonetic_field_checks_the_charset_only() {
    let violations = categories(
        TaskKind::TranslateWord,
        Lang::Zh,
        "gloss",
        "义释。",
        word_card(Some("汉字出界"), &[]),
    );
    assert!(
        has(&violations, LangCategory::PhoneticCharset),
        "{violations:?}"
    );

    let violations = categories(
        TaskKind::TranslateWord,
        Lang::Zh,
        "gloss",
        "义释。",
        word_card(Some("/ɡlɒs/"), &[]),
    );
    assert!(!has(&violations, LangCategory::PhoneticCharset));
}

#[test]
fn field_positions_survive_the_adapter_dispatch() {
    let input = TaskInput::Text {
        text: "serendipity".to_owned(),
    };
    let outcome = TaskOutcome {
        kind: TaskKind::TranslateWord,
        note: "干净释义。".to_owned(),
        structured: word_card(None, &["english 裸段混进来了。"]),
        degraded: false,
        lang_violations: Vec::new(),
    };
    let violations = check(TaskKind::TranslateWord, &Lang::Zh, &input, &outcome);
    assert!(
        violations.contains(&LangViolation::new(
            LangField::Example(0),
            LangCategory::ForeignRun
        )),
        "example fields are dispatched through the adapter: {violations:?}"
    );
    assert!(
        !violations
            .iter()
            .any(|violation| violation.field == LangField::Note),
        "a clean note stays clean: {violations:?}"
    );
}
