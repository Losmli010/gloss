//! 旧判定器（迁移期对拍参照，工作包 4.2 起退出现役）：生产判定由本目录根
//! 的适配器承担后，切换前的判定器原样保留——评测门禁的金样旗标与差分
//! 运行器仍走本件，证明旧判定器在迁移期没被动过，新旧对拍拿它当参照；
//! 对拍入口走本件的旧判定入口（legacy_check）。判定是纯函数：不读配置、不碰
//! 网络、不识别源语言，只消费任务输入做重合比对。删除时点随脚手架清单
//! （工作包 6.5，旧判定模块与旧数据文件一并删除）；本件自有的剥离式字段
//! 流与掩码也只服务旧判定器。

use crate::model::Lang;
use crate::task::{OutcomeStructured, TaskInput, TaskKind, TaskOutcome};

use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd};

use super::document;
use super::tables::{LangPolicy, TaskPolicy};
use super::violation::{LangCategory, LangField, LangViolation};
use super::{body, containers, overlap, simplified, tables};

pub fn legacy_check(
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
        && !phonetic.chars().all(tables::is_phonetic_char)
    {
        violations.push(LangViolation::new(
            LangField::Phonetic,
            LangCategory::PhoneticCharset,
        ));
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
    lang: &LangPolicy,
    task: &TaskPolicy,
    field: LangField,
    raw: &str,
    violations: &mut Vec<LangViolation>,
    bodies: &mut Vec<(LangField, String)>,
) {
    let parsed = parse_field(task.markdown_allowed, raw);
    if parsed.markdown_forbidden {
        violations.push(LangViolation::new(field, LangCategory::MarkdownForbidden));
    }
    let joined = &parsed.text;
    let math = document::math_ranges(&joined.chars, &joined.node, &[]);
    let math_mask = span_mask(joined.chars.len(), &math, &[]);
    let scan = containers::scan_containers(&joined.chars, &math_mask, lang, task.quote_container);
    if scan.unclosed || document::odd_markdown_pairs(task.markdown_allowed, raw) {
        violations.push(LangViolation::new(field, LangCategory::UnclosedContainer));
    }
    let contents: Vec<(usize, usize)> = scan
        .containers
        .iter()
        .map(|container| (container.open + 1, container.close - 1))
        .collect();
    let ranges = body::body_ranges(joined.chars.len(), &math, &contents);
    let body = body::BodyCheck {
        lang,
        task,
        field,
        chars: &joined.chars,
        ranges: &ranges,
    };
    body.run(violations);
    if lang.simplified {
        let mut han_ranges = ranges.clone();
        han_ranges.extend(
            scan.containers
                .iter()
                .filter(|container| !container.is_quote)
                .map(|container| (container.open + 1, container.close - 1)),
        );
        let han_ranges = containers::subtract_math(&han_ranges, &math);
        simplified::check_simplified(field, &joined.chars, &han_ranges, violations);
    }
    let container = containers::ContainerCheck {
        kind,
        policy: lang,
        field,
        chars: &joined.chars,
        math: &math,
    };
    scan.check(&container, violations);
    let overlap = overlap_body(lang, task, &joined.chars, &ranges);
    bodies.push((field, overlap));
}

fn span_mask(len: usize, math: &[(usize, usize)], contents: &[(usize, usize)]) -> Vec<bool> {
    let mut mask = vec![false; len];
    for &(start, end) in math.iter().chain(contents.iter()) {
        for slot in mask.iter_mut().take(end.min(len)).skip(start) {
            *slot = true;
        }
    }
    mask
}

fn overlap_body(
    lang: &LangPolicy,
    task: &TaskPolicy,
    chars: &[char],
    ranges: &[(usize, usize)],
) -> String {
    let body = body::BodyCheck {
        lang,
        task,
        field: LangField::Note,
        chars,
        ranges,
    };
    let mut out = String::new();
    for &(start, end) in ranges {
        for &c in chars.iter().take(end).skip(start) {
            if body.is_delimiter(c) {
                continue;
            }
            out.push(c);
        }
    }
    out
}

struct FieldText {
    chars: Vec<char>,
    node: Vec<u32>,
}

impl FieldText {
    fn push(&mut self, text: &str, node: u32) {
        for c in text.chars() {
            self.chars.push(c);
            self.node.push(node);
        }
    }
}

struct ParsedField {
    markdown_forbidden: bool,
    text: FieldText,
}

fn parse_field(markdown_allowed: bool, raw: &str) -> ParsedField {
    let mut parse = ParseState {
        markdown_allowed,
        markdown_forbidden: false,
        node: 0,
        in_code_block: false,
        in_autolink: false,
        text: FieldText {
            chars: Vec::with_capacity(raw.len()),
            node: Vec::with_capacity(raw.len()),
        },
    };
    for event in Parser::new_ext(raw, Options::empty()) {
        parse.accept(event);
    }
    ParsedField {
        markdown_forbidden: parse.markdown_forbidden,
        text: parse.text,
    }
}

struct ParseState {
    markdown_allowed: bool,
    markdown_forbidden: bool,
    node: u32,
    in_code_block: bool,
    in_autolink: bool,
    text: FieldText,
}

impl ParseState {
    fn accept(&mut self, event: Event<'_>) {
        match event {
            Event::Text(t) => {
                if !self.in_code_block && !self.in_autolink {
                    self.text.push(&t, self.node);
                }
            }
            Event::SoftBreak => {
                self.text.push("\n", self.node);
            }
            Event::HardBreak => {
                self.node += 1;
                self.text.push("\n", self.node);
            }
            Event::Start(tag) => self.start(tag),
            Event::End(tag_end) => match tag_end {
                TagEnd::CodeBlock => self.in_code_block = false,
                TagEnd::Link => self.in_autolink = false,
                TagEnd::Paragraph => self.node += 1,
                _ => {}
            },
            Event::Code(_)
            | Event::Html(_)
            | Event::InlineHtml(_)
            | Event::Rule
            | Event::InlineMath(_)
            | Event::DisplayMath(_) => self.flag(),
            Event::FootnoteReference(_) | Event::TaskListMarker(_) => self.flag(),
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        if let Tag::Link { link_type, .. } = &tag
            && matches!(link_type, LinkType::Autolink | LinkType::Email)
        {
            self.in_autolink = true;
        }
        if matches!(tag, Tag::CodeBlock(_)) {
            self.in_code_block = true;
        }
        if is_structure_tag(&tag) {
            self.flag();
        }
    }

    fn flag(&mut self) {
        self.markdown_forbidden |= !self.markdown_allowed;
    }
}

fn is_structure_tag(tag: &Tag<'_>) -> bool {
    !matches!(tag, Tag::Paragraph)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Lang;

    use super::super::tests_fixtures::{code, has, outcome, plain, text_input, word_card};

    fn categories(
        kind: TaskKind,
        target: Lang,
        input: &str,
        note: &str,
        structured: OutcomeStructured,
    ) -> Vec<LangCategory> {
        legacy_check(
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
    fn foreign_runs_flag_bare_latin_and_kana_but_parenthesized_terms_pass() {
        let zh = Lang::Zh;
        let violations = categories(
            TaskKind::TranslateWord,
            zh,
            "serendipity",
            "小写外文词 english 混进来了。",
            word_card(None, &[]),
        );
        assert!(has(&violations, LangCategory::ForeignRun));

        for bare in ["要用 API 的地方", "一部 iPhone 而已", "两百 km 的距离"] {
            let violations = categories(
                TaskKind::TranslateWord,
                zh,
                "gloss",
                bare,
                word_card(None, &[]),
            );
            assert!(has(&violations, LangCategory::ForeignRun), "{bare}");
        }

        let violations = categories(
            TaskKind::TranslateWord,
            zh,
            "gloss",
            "日语残段テスト混进来了。",
            word_card(None, &[]),
        );
        assert!(has(&violations, LangCategory::ForeignRun));

        let violations = categories(
            TaskKind::TranslateWord,
            zh,
            "protected",
            "受保护的（protected）的释义。",
            word_card(None, &[]),
        );
        assert!(
            !has(&violations, LangCategory::ForeignRun),
            "a parenthesized term is container content: {violations:?}"
        );
    }

    #[test]
    fn registered_bare_terms_pass_bare_and_flag_missing_space_without_spaces() {
        let zh = Lang::Zh;
        let violations = categories(
            TaskKind::TranslateWord,
            zh,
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
            zh,
            "gloss",
            "只输出一个JSON对象。",
            word_card(None, &[]),
        );
        assert!(
            has(&violations, LangCategory::MissingSpace)
                && !has(&violations, LangCategory::ForeignRun),
            "a registered bare term adjacent to Chinese moves to the spacing check: \
             {violations:?}"
        );
    }

    #[test]
    fn registry_match_is_case_sensitive_and_whole_word() {
        let zh = Lang::Zh;
        for bare in [
            "只输出一个 json 对象。",
            "只输出一个JSON5对象。",
            "输出 JSONS 形态。",
        ] {
            let violations = categories(
                TaskKind::TranslateWord,
                zh,
                "gloss",
                bare,
                word_card(None, &[]),
            );
            assert!(has(&violations, LangCategory::ForeignRun), "{bare}");
        }
    }

    #[test]
    fn unregistered_terms_keep_the_foreign_run_flag() {
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "解析这个 token 的结构。",
            word_card(None, &[]),
        );
        assert!(has(&violations, LangCategory::ForeignRun));
    }

    #[test]
    fn han_ranges_admit_extension_and_compat_forms_in_chinese() {
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "扩展甲区（㐀）与兼容区（豈）随三段口径收录。",
            word_card(None, &[]),
        );
        assert!(
            !has(&violations, LangCategory::ForeignRun),
            "{violations:?}"
        );
        assert!(
            !has(&violations, LangCategory::ContainerMixing),
            "{violations:?}"
        );
    }

    #[test]
    fn single_latin_letter_passes_as_variable_and_n_dot_flags() {
        let violations = categories(
            TaskKind::TranslateSentence,
            Lang::Zh,
            "hello",
            "变量 x 与 y 的差。",
            plain(&[]),
        );
        assert!(
            !has(&violations, LangCategory::ForeignRun),
            "{violations:?}"
        );

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "词性 n. 标注要译成名词。",
            word_card(None, &[]),
        );
        assert!(
            has(&violations, LangCategory::ForeignRun),
            "an n. abbreviation is a bare foreign token: {violations:?}"
        );
    }

    #[test]
    fn punctuation_set_catches_wrong_script_and_corner_brackets() {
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
        assert!(
            has(&violations, LangCategory::PunctuationMismatch),
            "{violations:?}"
        );

        let violations = categories(
            TaskKind::TranslateSentence,
            Lang::En,
            "hello",
            "The English body keeps, its comma.",
            plain(&[]),
        );
        assert!(
            !has(&violations, LangCategory::PunctuationMismatch),
            "{violations:?}"
        );
    }

    #[test]
    fn slash_separator_passes_in_chinese_prose() {
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "横／竖两种写法都放行。",
            word_card(None, &[]),
        );
        assert!(
            !has(&violations, LangCategory::PunctuationMismatch),
            "{violations:?}"
        );
    }

    #[test]
    fn math_symbols_pass_in_prose_without_delimiters() {
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "三加四得 3+4=7，x≤10 且 y≠0，记号直排。",
            word_card(None, &[]),
        );
        assert!(
            !has(&violations, LangCategory::PunctuationMismatch),
            "{violations:?}"
        );

        let violations = categories(
            TaskKind::TranslateSentence,
            Lang::En,
            "hello",
            "The sum is 3+4=7 and x<=10.",
            plain(&[]),
        );
        assert!(
            !has(&violations, LangCategory::PunctuationMismatch),
            "{violations:?}"
        );
    }

    #[test]
    fn attached_measures_pass_after_digits_only() {
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "气温 25℃、水温 100℃、室温 72℉，角度 90°，一分 5′，三十秒 30″。",
            word_card(None, &[]),
        );
        assert!(
            !has(&violations, LangCategory::PunctuationMismatch),
            "{violations:?}"
        );

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "孤立的℃没有数字可附。",
            word_card(None, &[]),
        );
        assert!(
            has(&violations, LangCategory::PunctuationMismatch),
            "{violations:?}"
        );
    }

    #[test]
    fn attached_faces_follow_the_target_scene_and_two_dot_ellipsis_flags_both() {
        let violations = categories(
            TaskKind::TranslateSentence,
            Lang::En,
            "hello",
            "It stays at 25℃ and costs ￥5.",
            plain(&[]),
        );
        assert!(
            has(&violations, LangCategory::PunctuationMismatch),
            "degree sign and fullwidth yen lose the attached exemption in English: {violations:?}"
        );

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "气温 25℃，金额 ￥5，万分率 30‱。",
            word_card(None, &[]),
        );
        assert!(
            !has(&violations, LangCategory::PunctuationMismatch),
            "chinese scene keeps the attached members and admits the permyriad: {violations:?}"
        );

        for (target, note) in [
            (Lang::Zh, "两点形态‥出局要判。"),
            (Lang::En, "The two-dot ‥ form flags too."),
        ] {
            let violations = categories(
                TaskKind::TranslateWord,
                target,
                "gloss",
                note,
                word_card(None, &[]),
            );
            assert!(
                has(&violations, LangCategory::PunctuationMismatch),
                "{target:?}/{note}: {violations:?}"
            );
        }
    }

    #[test]
    fn dash_and_ellipsis_families_stay_style_items_not_violations() {
        for note in [
            "破折号——与——单破折号—都放行。",
            "省略号……与…与...都放行。",
            "半角双连字符 -- 也放行。",
            "小数 3.14 与区间 2020-2024 与比例 50% 都随数字放行。",
            "货币 $5 与 $100 都放行。",
        ] {
            let violations = categories(
                TaskKind::TranslateWord,
                Lang::Zh,
                "gloss",
                note,
                word_card(None, &[]),
            );
            assert!(
                !has(&violations, LangCategory::PunctuationMismatch),
                "{note}: {violations:?}"
            );
        }
    }

    #[test]
    fn traditional_chars_flag_outside_and_pass_inside_quotes() {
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
            "quote content keeps the traditional original: {violations:?}"
        );
    }

    #[test]
    fn pangu_space_flags_adjacency_only_for_chinese_target() {
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "中文word相连要补空格。",
            word_card(None, &[]),
        );
        assert!(
            has(&violations, LangCategory::ForeignRun)
                && !has(&violations, LangCategory::MissingSpace),
            "a multi-letter run is the foreign check's jurisdiction: {violations:?}"
        );

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "中文，word 有标点隔开。",
            word_card(None, &[]),
        );
        assert!(!has(&violations, LangCategory::MissingSpace));

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::En,
            "gloss",
            "英文排版不用中欧空格，相邻拉丁成段放行。",
            word_card(None, &[]),
        );
        assert!(
            !has(&violations, LangCategory::MissingSpace),
            "pangu only judges the Chinese target: {violations:?}"
        );
    }

    #[test]
    fn pangu_flags_digit_and_single_letter_adjacency_only() {
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "版本3发布。",
            word_card(None, &[]),
        );
        assert!(
            has(&violations, LangCategory::MissingSpace)
                && !has(&violations, LangCategory::ForeignRun),
            "a digit stays the spacing check's own jurisdiction: {violations:?}"
        );

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "变量x与y的差。",
            word_card(None, &[]),
        );
        assert!(
            has(&violations, LangCategory::MissingSpace)
                && !has(&violations, LangCategory::ForeignRun),
            "a single-letter variable stays the spacing check's own jurisdiction: \
             {violations:?}"
        );

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "词性n.标注不合规。",
            word_card(None, &[]),
        );
        assert!(
            has(&violations, LangCategory::ForeignRun)
                && !has(&violations, LangCategory::MissingSpace),
            "an n. abbreviation is the foreign check's jurisdiction: {violations:?}"
        );
    }

    #[test]
    fn markdown_forbidden_keeps_accumulating_other_categories() {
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
            "the foreign run in the stripped text is reported the same round: \
             {violations:?}"
        );

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "见 [链接](https://a.b) 残缺（括号。",
            word_card(None, &[]),
        );
        assert!(
            has(&violations, LangCategory::MarkdownForbidden)
                && has(&violations, LangCategory::UnclosedContainer),
            "an unclosed paren under markup is reported the same round: {violations:?}"
        );
    }

    #[test]
    fn emoji_and_variation_selectors_flag_in_body_only() {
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
            "变体选择符❤️也在列。",
            word_card(None, &[]),
        );
        assert!(has(&violations, LangCategory::EmojiForbidden));

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "裸红心❤不带变体符也判。",
            word_card(None, &[]),
        );
        assert!(has(&violations, LangCategory::EmojiForbidden));
    }

    #[test]
    fn markdown_structure_flags_on_forbidden_kinds_and_passes_on_full_kinds() {
        for kind in [
            TaskKind::TranslateWord,
            TaskKind::TranslateSentence,
            TaskKind::ImageExplain,
        ] {
            for note in [
                "**着重号**也判",
                "`着重号`也判",
                "见 [链接](https://a.b) 判",
            ] {
                let violations = categories(kind, Lang::Zh, "gloss", note, plain(&[]));
                assert!(
                    has(&violations, LangCategory::MarkdownForbidden),
                    "{kind:?}/{note}: {violations:?}"
                );
            }
        }
        let violations = categories(
            TaskKind::ExplainCode,
            Lang::Zh,
            "fn main() {}",
            "# 标题\n\n- 清单\n\n`行内码` 与 [链接](https://a.b) 全量放行。",
            code(&[]),
        );
        assert!(
            !has(&violations, LangCategory::MarkdownForbidden),
            "{violations:?}"
        );
    }

    #[test]
    fn unclosed_containers_flag_stray_parens_quotes_fences_and_backticks() {
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "括号没有（闭合完。",
            word_card(None, &[]),
        );
        assert!(has(&violations, LangCategory::UnclosedContainer));

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "引号没有“闭合完。",
            word_card(None, &[]),
        );
        assert!(has(&violations, LangCategory::UnclosedContainer));

        let violations = categories(
            TaskKind::ExplainCode,
            Lang::Zh,
            "fn main() {}",
            "```rust\nfn main() {}",
            code(&[]),
        );
        assert!(has(&violations, LangCategory::UnclosedContainer), "fence");

        let violations = categories(
            TaskKind::ExplainCode,
            Lang::Zh,
            "fn main() {}",
            "落单反引号 ` 在正文。",
            code(&[]),
        );
        assert!(
            has(&violations, LangCategory::UnclosedContainer),
            "backtick"
        );

        let violations = categories(
            TaskKind::ExplainCode,
            Lang::Zh,
            "fn main() {}",
            "```rust\nfn main() {}\n```\n成对围栏放行，行内 `code` 也放行。",
            code(&[]),
        );
        assert!(
            !has(&violations, LangCategory::UnclosedContainer),
            "{violations:?}"
        );
    }

    #[test]
    fn isolated_dollar_and_currency_amounts_stay_legal() {
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "孤立 $ 与 $5 都放行。",
            word_card(None, &[]),
        );
        assert!(
            !has(&violations, LangCategory::PunctuationMismatch)
                && !has(&violations, LangCategory::UnclosedContainer),
            "{violations:?}"
        );
    }

    #[test]
    fn math_containers_exempt_their_content() {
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
            "成对公式 $a+b$ 与落单的 $ 都不判。",
            word_card(None, &[]),
        );
        assert!(
            !has(&violations, LangCategory::UnclosedContainer),
            "{violations:?}"
        );
    }

    #[test]
    fn math_inside_containers_stays_exempt() {
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "参见（详见 $O(n \\log n)$ 一节）。",
            word_card(None, &[]),
        );
        assert!(
            !has(&violations, LangCategory::ContainerMixing),
            "a formula inside a paren is container content: {violations:?}"
        );

        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "引文“复杂度为 $O(n)$ 的情形”成立。",
            word_card(None, &[]),
        );
        assert!(
            !has(&violations, LangCategory::ContainerMixing),
            "a formula inside a quote is container content: {violations:?}"
        );
    }

    #[test]
    fn line_wrapped_formulas_stay_math_containers() {
        let violations = categories(
            TaskKind::General,
            Lang::Zh,
            "gloss",
            "计算满足 $a +\nb > 0$ 的情形。",
            plain(&[]),
        );
        assert!(
            !has(&violations, LangCategory::PunctuationMismatch),
            "a formula wrapping a soft break still pairs: {violations:?}"
        );

        let violations = categories(
            TaskKind::General,
            Lang::Zh,
            "gloss",
            "单价为 $x\n\n第二段 テスト$y$ 混排。",
            plain(&[]),
        );
        assert!(
            has(&violations, LangCategory::ForeignRun),
            "a dollar in one paragraph never pairs across the blank line: {violations:?}"
        );
    }

    #[test]
    fn container_mixing_flags_mixed_groups_only() {
        let violations = categories(
            TaskKind::TranslateWord,
            Lang::Zh,
            "gloss",
            "组内混用（中文 english 不行）要判。",
            word_card(None, &[]),
        );
        assert!(has(&violations, LangCategory::ContainerMixing));
    }

    #[test]
    fn container_mixing_passes_single_language_and_excluded_tokens() {
        for (input, note, structured) in [
            (
                "serendipity",
                "“serendipity”（美妙事物）串行放行。",
                word_card(None, &[]) as OutcomeStructured,
            ),
            (
                "API",
                "嵌套（API（应用编程接口））放行。",
                word_card(None, &[]),
            ),
            (
                "gloss",
                "数字与单字母不计入（见 x 与 y 的定义）。",
                word_card(None, &[]),
            ),
            (
                "fn main() {}",
                "代码任务不开引文容器，正文里的 “quoted” 是普通标点。",
                code(&[]),
            ),
        ] {
            let kind = if matches!(structured, OutcomeStructured::Code { .. }) {
                TaskKind::ExplainCode
            } else {
                TaskKind::TranslateWord
            };
            let violations = categories(kind, Lang::Zh, input, note, structured);
            assert!(
                !has(&violations, LangCategory::ContainerMixing),
                "{note}: {violations:?}"
            );
        }
    }

    #[test]
    fn sentence_parens_flag_final_punctuation_only() {
        let violations = categories(
            TaskKind::TranslateSentence,
            Lang::Zh,
            "hello there",
            "短语级括注（hello there）放行。",
            plain(&[]),
        );
        assert!(
            !has(&violations, LangCategory::SentenceInParens),
            "{violations:?}"
        );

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
            "组中部句点（缩略语 Dr.、etc. 都不触发）。",
            plain(&[]),
        );
        assert!(
            !has(&violations, LangCategory::SentenceInParens),
            "{violations:?}"
        );
    }

    #[test]
    fn source_overlap_flags_copied_passages_and_folds_whitespace() {
        let input = "The quick brown fox jumps over the lazy dog near the riverbank";
        let violations = categories(
            TaskKind::TranslateSentence,
            Lang::Zh,
            input,
            "整段照抄要判：The quick brown fox jumps over the lazy dog near the riverbank",
            plain(&[]),
        );
        assert!(has(&violations, LangCategory::SourceOverlap));

        let violations = categories(
            TaskKind::TranslateSentence,
            Lang::Zh,
            "The   quick brown\nfox jumps over",
            "空白差异折叠后仍比中：The quick\nbrown   fox jumps over",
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
    fn phonetic_charset_limits_word_card_phonetics() {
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
            "光泽",
            "义释。",
            word_card(Some("pīnyīn shēngdiào"), &[]),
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
    fn image_input_skips_overlap_but_runs_the_rest() {
        let input = TaskInput::Image {
            png: std::sync::Arc::from(&b"png"[..]),
        };
        let outcome = outcome(
            TaskKind::ImageExplain,
            "The quick brown fox jumps over the lazy dog near the riverbank",
            plain(&[]),
        );
        let violations = legacy_check(TaskKind::ImageExplain, &Lang::En, &input, &outcome);
        assert!(
            !violations
                .iter()
                .any(|violation| violation.category == LangCategory::SourceOverlap),
            "image tasks have no text input to overlap: {violations:?}"
        );

        let outcome = TaskOutcome {
            note: "body with 👍 emoji".into(),
            ..outcome
        };
        let violations = legacy_check(TaskKind::ImageExplain, &Lang::En, &input, &outcome);
        assert!(
            violations
                .iter()
                .any(|violation| violation.category == LangCategory::EmojiForbidden),
            "{violations:?}"
        );
    }

    #[test]
    fn violation_lines_carry_position_and_rule_id_only() {
        let violation = LangViolation::new(LangField::Example(1), LangCategory::ForeignRun);
        let line = violation.line();
        let display = violation.to_string();
        assert_eq!(
            line, "examples[1]: ForeignRun",
            "the line is the field key plus the rule id, language-neutral"
        );
        assert_eq!(display, "ForeignRun at examples[1]");
        let summary = LangViolation::summary(&[
            violation,
            LangViolation::new(LangField::Note, LangCategory::ForeignRun),
            LangViolation::new(LangField::Note, LangCategory::MissingSpace),
        ]);
        assert_eq!(summary, "2 violation kind(s): ForeignRun, MissingSpace");
        for marker in ["选区", "回复原文", "MARKER", "中文word"] {
            assert!(
                !line.contains(marker) && !display.contains(marker),
                "violation renderings never quote reply content: {marker}"
            );
        }
    }
}
