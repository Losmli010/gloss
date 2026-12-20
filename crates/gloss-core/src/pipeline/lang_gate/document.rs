//! 字段文本的引擎输入适配层：原始回复字符保持原位（引擎字段坐标与原字段
//! 逐位对齐），机器语法与装原文的引语折成外部区域交引擎让位——诊断不落在
//! 区域里。区域逐类落实（设计 5.11 的表）：行内码、围栏、网页标记语言（HTML）
//! 的事件流、链接目标（普通链接与图片只收括号与目的地，可见文本照判；自
//! 动链接整段）、标记符号（标题、清单、着重号的记号字符，文本照判）、表格
//! 分隔行（解析器默认选项不解析表格，按行形态扫描补齐）、脚注定义行与
//! 行内引用标记（解析器默认选项同样不解析脚注，按行首标记形态与行内标记
//! 扫描补齐，只作用于标记任务；纯文本任务的脚注标记照旧按字符判定）、公式定界区（同节点内配对，跨
//! 节点不拼装；落单与货币定界符单独成区，定界符本身沿现行口径不判标点）、
//! 装原文的引语（引语体没有目标语言文字时整段成区；直引号按出现次数两两
//! 配对，弯引号按字形配对；引语开关关闭的任务不成区）、参考文献块（检出
//! 帮助函数与规则避让同源，规范分包裸跑不送，生产路径由适配器送入）。结
//! 构出现在禁标记任务上记违规标志。解析器用默认选项，与旧判定器的解析口
//! 径逐位一致；旧判定器的剥离式流随旧判定器住旧判定模块。

use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd};

use crate::model::Lang;

use super::contract;

pub(crate) struct FieldDocument {
    pub(crate) markdown_forbidden: bool,
    pub(crate) math: Vec<(usize, usize)>,
    pub(crate) external: Vec<(usize, usize)>,
}

pub(crate) fn parse_field(
    markdown_allowed: bool,
    quote_container: bool,
    facts: &contract::Facts,
    target: &Lang,
    raw: &str,
) -> FieldDocument {
    let chars: Vec<char> = raw.chars().collect();
    let mut offsets: Vec<usize> = raw.char_indices().map(|(byte, _)| byte).collect();
    offsets.push(raw.len());
    let mut walk = WalkState {
        markdown_allowed,
        markdown_forbidden: false,
        node: 0,
        nodes: vec![0; chars.len()],
        frames: Vec::new(),
        spans: Vec::new(),
    };
    for (event, range) in Parser::new_ext(raw, Options::empty()).into_offset_iter() {
        walk.accept(event, range, &offsets);
    }
    let mask = mask_of(chars.len(), &walk.spans);
    let math = math_ranges(&chars, &walk.nodes, &mask);
    let mut external = walk.spans;
    external.extend(math.iter().copied());
    external.extend(unpaired_dollars(&chars, &math, &mask));
    external.extend(separator_rows(&chars, &mask));
    if markdown_allowed {
        external.extend(footnote_regions(&chars, &mask));
    }
    external.extend(source_quotes(&chars, &mask, facts, quote_container, target));
    external.extend(gloss_plumb::engine::field::reference_block_spans(&chars));
    FieldDocument {
        markdown_forbidden: walk.markdown_forbidden,
        math,
        external: merge_spans(external),
    }
}

const LATIN_EXTENDED: [(u32, u32); 4] = [
    (0x00C0, 0x024F),
    (0x1E00, 0x1EFF),
    (0x2C60, 0x2C7F),
    (0xA720, 0xA7FF),
];

struct WalkState {
    markdown_allowed: bool,
    markdown_forbidden: bool,
    node: u32,
    nodes: Vec<u32>,
    frames: Vec<Frame>,
    spans: Vec<(usize, usize)>,
}

struct Frame {
    start: usize,
    whole: bool,
    body: Vec<(usize, usize)>,
}

impl WalkState {
    fn accept(&mut self, event: Event<'_>, range: std::ops::Range<usize>, offsets: &[usize]) {
        match event {
            Event::Text(_) => {
                let (start, end) = self.char_bounds(range, offsets);
                self.write_node_slots(start, end);
                for frame in self.frames.iter_mut().filter(|frame| !frame.whole) {
                    frame.body.push((start, end));
                }
            }
            Event::SoftBreak => {
                let (start, end) = self.char_bounds(range, offsets);
                self.write_node_slots(start, end);
            }
            Event::HardBreak => {
                self.node += 1;
                let (start, end) = self.char_bounds(range, offsets);
                self.write_node_slots(start, end);
            }
            Event::Start(tag) => self.start(tag, range, offsets),
            Event::End(tag_end) => self.end(tag_end, range, offsets),
            Event::Code(_)
            | Event::Html(_)
            | Event::InlineHtml(_)
            | Event::Rule
            | Event::InlineMath(_)
            | Event::DisplayMath(_)
            | Event::FootnoteReference(_)
            | Event::TaskListMarker(_) => self.structure(range, offsets),
        }
    }

    fn start(&mut self, tag: Tag<'_>, range: std::ops::Range<usize>, offsets: &[usize]) {
        if !matches!(tag, Tag::Paragraph) {
            self.markdown_forbidden |= !self.markdown_allowed;
        }
        let whole = match &tag {
            Tag::Paragraph | Tag::HtmlBlock => return,
            Tag::Link { link_type, .. } => {
                matches!(link_type, LinkType::Autolink | LinkType::Email)
            }
            Tag::CodeBlock(_) => true,
            _ => false,
        };
        self.frames.push(Frame {
            start: self.char_index(range.start, offsets),
            whole,
            body: Vec::new(),
        });
    }

    fn end(&mut self, tag_end: TagEnd, range: std::ops::Range<usize>, offsets: &[usize]) {
        match tag_end {
            TagEnd::Paragraph => self.node += 1,
            TagEnd::HtmlBlock => {}
            _ => {
                let Some(frame) = self.frames.pop() else {
                    return;
                };
                let tail = self
                    .char_index(range.end.max(range.start), offsets)
                    .max(frame.start)
                    .min(self.nodes.len());
                if frame.whole {
                    if tail > frame.start {
                        self.spans.push((frame.start, tail));
                    }
                } else {
                    self.extract(frame.start, tail, &frame.body);
                }
            }
        }
    }

    fn extract(&mut self, head: usize, tail: usize, body: &[(usize, usize)]) {
        let mut cursor = head;
        for (start, end) in body {
            if *start > cursor {
                self.spans.push((cursor, *start));
            }
            cursor = cursor.max(*end);
        }
        if tail > cursor {
            self.spans.push((cursor, tail));
        }
    }

    fn structure(&mut self, range: std::ops::Range<usize>, offsets: &[usize]) {
        self.markdown_forbidden |= !self.markdown_allowed;
        let (start, end) = self.char_bounds(range, offsets);
        let end = end.min(self.nodes.len());
        if end > start {
            self.spans.push((start, end));
        }
    }

    fn write_node_slots(&mut self, start: usize, end: usize) {
        for slot in self.nodes.iter_mut().take(end).skip(start) {
            *slot = self.node;
        }
    }

    fn char_bounds(&self, range: std::ops::Range<usize>, offsets: &[usize]) -> (usize, usize) {
        (
            self.char_index(range.start, offsets),
            self.char_index(range.end, offsets),
        )
    }

    fn char_index(&self, byte: usize, offsets: &[usize]) -> usize {
        offsets.partition_point(|&offset| offset < byte)
    }
}

pub(crate) fn mask_of(len: usize, spans: &[(usize, usize)]) -> Vec<bool> {
    let mut mask = vec![false; len];
    for &(start, end) in spans {
        for slot in mask.iter_mut().take(end.min(len)).skip(start) {
            *slot = true;
        }
    }
    mask
}

fn unpaired_dollars(chars: &[char], math: &[(usize, usize)], mask: &[bool]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (index, &c) in chars.iter().enumerate() {
        if c != '$' || mask.get(index).copied().unwrap_or(false) || covered(math, index) {
            continue;
        }
        out.push((index, index + 1));
    }
    out
}

fn covered(ranges: &[(usize, usize)], index: usize) -> bool {
    ranges
        .iter()
        .any(|&(start, end)| start <= index && index < end)
}

fn separator_rows(chars: &[char], mask: &[bool]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut line_start = 0usize;
    for index in 0..=chars.len() {
        if chars.get(index).is_some_and(|&c| c != '\n') {
            continue;
        }
        if is_separator_row(chars, line_start, index) && !masked(mask, line_start, index) {
            out.push((line_start, index));
        }
        line_start = index + 1;
    }
    out
}

fn footnote_regions(chars: &[char], mask: &[bool]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut line_start = 0usize;
    for index in 0..=chars.len() {
        if index < chars.len() && chars.get(index).is_some_and(|&c| c != '\n') {
            continue;
        }
        if is_footnote_definition(chars, line_start, index) && !masked(mask, line_start, index) {
            out.push((line_start, index));
        }
        line_start = index + 1;
    }
    let mut at = 0usize;
    while at < chars.len() {
        if chars.get(at) != Some(&'[') || chars.get(at + 1) != Some(&'^') {
            at += 1;
            continue;
        }
        let mut close = at + 2;
        while close < chars.len() && chars.get(close).is_some_and(|&c| c != ']' && c != '[') {
            close += 1;
        }
        if chars.get(close) == Some(&']') && close > at + 2 && !masked(mask, at, close + 1) {
            out.push((at, close + 1));
            at = close + 1;
            continue;
        }
        at += 1;
    }
    out
}

fn is_footnote_definition(chars: &[char], start: usize, end: usize) -> bool {
    let mut head = start;
    while head < end && chars.get(head).is_some_and(|&c| c == ' ' || c == '\t') {
        head += 1;
    }
    if chars.get(head) != Some(&'[') || chars.get(head + 1) != Some(&'^') {
        return false;
    }
    let mut close = head + 2;
    while close < end && chars.get(close).is_some_and(|&c| c != ']') {
        close += 1;
    }
    close > head + 2 && chars.get(close) == Some(&']') && chars.get(close + 1) == Some(&':')
}

fn is_separator_row(chars: &[char], start: usize, end: usize) -> bool {
    let mut bars = 0usize;
    let mut dashes = 0usize;
    for &c in chars.iter().take(end).skip(start) {
        match c {
            '|' => bars += 1,
            '-' => dashes += 1,
            ':' | ' ' | '\t' => {}
            _ => return false,
        }
    }
    bars >= 1 && dashes >= 2
}

fn masked(mask: &[bool], start: usize, end: usize) -> bool {
    mask.iter()
        .take(end.min(mask.len()))
        .skip(start)
        .any(|&slot| slot)
}

fn source_quotes(
    chars: &[char],
    mask: &[bool],
    facts: &contract::Facts,
    quotes_enabled: bool,
    target: &Lang,
) -> Vec<(usize, usize)> {
    if !quotes_enabled {
        return Vec::new();
    }
    let (curly_open, curly_close) = facts.curly;
    let mut out = Vec::new();
    let mut stack: Vec<(QuoteKind, usize)> = Vec::new();
    for (index, &c) in chars.iter().enumerate() {
        if mask.get(index).copied().unwrap_or(false) {
            continue;
        }
        if c == curly_open {
            stack.push((QuoteKind::Curly, index));
        } else if c == curly_close {
            close_quote(
                &mut stack,
                &mut out,
                chars,
                facts,
                QuoteKind::Curly,
                index,
                target,
            );
        } else if c == '"' {
            if matches!(stack.last(), Some((QuoteKind::Straight, _))) {
                close_quote(
                    &mut stack,
                    &mut out,
                    chars,
                    facts,
                    QuoteKind::Straight,
                    index,
                    target,
                );
            } else {
                stack.push((QuoteKind::Straight, index));
            }
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QuoteKind {
    Curly,
    Straight,
}

#[allow(
    clippy::too_many_arguments,
    reason = "引语收口的裁决面：栈、区域收集、字符流、家族、闭位与目标语言一次交齐"
)]
fn close_quote(
    stack: &mut Vec<(QuoteKind, usize)>,
    out: &mut Vec<(usize, usize)>,
    chars: &[char],
    facts: &contract::Facts,
    kind: QuoteKind,
    close: usize,
    target: &Lang,
) {
    let Some((_, open)) = stack.pop_if(|(found, _)| *found == kind) else {
        return;
    };
    let body = chars.get(open + 1..close).unwrap_or(&[]);
    if !body
        .iter()
        .copied()
        .any(|c| is_target_script(c, facts, target))
    {
        out.push((open, close + 1));
    }
}

fn is_target_script(c: char, facts: &contract::Facts, target: &Lang) -> bool {
    match target {
        Lang::Zh => is_han(c, facts),
        Lang::En => c.is_ascii_alphabetic() || in_ranges(&LATIN_EXTENDED, c as u32),
    }
}

fn is_han(c: char, facts: &contract::Facts) -> bool {
    let code = c as u32;
    facts
        .han
        .iter()
        .any(|&(start, end)| code >= start && code <= end)
}

fn in_ranges(ranges: &[(u32, u32)], code: u32) -> bool {
    ranges
        .iter()
        .any(|&(start, end)| code >= start && code <= end)
}

fn merge_spans(mut spans: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    spans.retain(|(start, end)| end > start);
    spans.sort_unstable();
    let mut out: Vec<(usize, usize)> = Vec::with_capacity(spans.len());
    for (start, end) in spans {
        match out.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => out.push((start, end)),
        }
    }
    out
}

pub(crate) fn math_ranges(chars: &[char], nodes: &[u32], mask: &[bool]) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut open: Option<(bool, usize)> = None;
    let mut index = 0;
    while index < chars.len() {
        if mask.get(index).copied().unwrap_or(false) {
            index += 1;
            continue;
        }
        let Some((block, width)) = delimiter_at(chars, index) else {
            index += 1;
            continue;
        };
        if !block && chars.get(index + 1).is_some_and(char::is_ascii_digit) {
            index += width;
            continue;
        }
        match open {
            Some((open_block, open_at))
                if open_block == block && nodes.get(open_at) == nodes.get(index) =>
            {
                ranges.push((open_at, index + width));
                open = None;
            }
            _ => open = Some((block, index)),
        }
        index += width;
    }
    ranges
}

fn delimiter_at(chars: &[char], index: usize) -> Option<(bool, usize)> {
    if chars.get(index) != Some(&'$') {
        return None;
    }
    if chars.get(index + 1) == Some(&'$') {
        return Some((true, 2));
    }
    Some((false, 1))
}

pub(crate) fn odd_markdown_pairs(markdown_allowed: bool, raw: &str) -> bool {
    if !markdown_allowed {
        return false;
    }
    let mut fences = 0usize;
    let mut backticks = 0usize;
    for line in raw.lines() {
        if line.trim_start().starts_with("```") {
            fences += 1;
            continue;
        }
        backticks += line.matches('`').count();
    }
    fences % 2 == 1 || backticks % 2 == 1
}

#[cfg(test)]
mod tests {
    use super::super::tests_fixtures::contract_facts;
    use super::parse_field;
    use crate::model::Lang;

    fn regions(raw: &str, target: Lang) -> Vec<(usize, usize)> {
        parse_field(true, true, &contract_facts(), &target, raw).external
    }

    fn plain(raw: &str) -> Vec<(usize, usize)> {
        regions(raw, Lang::Zh)
    }

    #[test]
    fn math_and_stray_dollars_become_regions() {
        assert_eq!(plain("复杂度为 $O(n)$ 的情形。"), vec![(5, 11)]);
        assert_eq!(plain("单价 $5 与总额。"), vec![(3, 4)]);
        assert!(plain("落单的 $ 定界符不判标点。").contains(&(4, 5)));
        assert!(
            plain("跨段不成对 $x\n\n第二段 y$ 的定界符各自成区。").len() >= 2,
            "dollars that cannot pair across paragraphs mask individually"
        );
    }

    #[test]
    fn math_wrapping_a_soft_break_still_pairs() {
        assert_eq!(plain("计算满足 $a +\nb > 0$ 的情形。"), vec![(5, 16)]);
    }

    #[test]
    fn source_content_quotes_become_whole_regions_and_target_quotes_do_not() {
        assert_eq!(plain("术语“serendipity”（美妙）成立。"), vec![(2, 15)]);
        assert_eq!(plain("直引号 \"quoted\" 同此。"), vec![(4, 12)]);
        assert!(plain("他说“再见再见”之后走了。").is_empty());
    }

    #[test]
    fn code_tasks_do_not_region_quotes() {
        let document = parse_field(
            true,
            false,
            &contract_facts(),
            &Lang::Zh,
            "术语“serendipity”成立。",
        );
        assert!(document.external.is_empty());
    }

    #[test]
    fn markdown_structure_regions_cover_code_fences_links_and_html() {
        assert_eq!(plain("用 `pip install` 装好。"), vec![(2, 15)]);
        assert_eq!(
            plain("见 [链接](https://a.b) 残缺。"),
            vec![(2, 3), (5, 19)],
            "the bracket and destination are regions, the label stays visible"
        );
        assert_eq!(plain("**重点**正文。"), vec![(0, 2), (4, 6)]);
        assert_eq!(plain("站点 <https://a.b> 在列。"), vec![(3, 16)]);
        assert_eq!(plain("说明 <b>加粗</b> 结束。"), vec![(3, 6), (8, 12)]);
    }

    #[test]
    fn fenced_blocks_region_from_opening_line_to_closing() {
        let fenced = plain("正文：\n```rust\nfn main() {}\n```\n完。");
        assert_eq!(fenced.len(), 1, "{fenced:?}");
        let (start, end) = fenced[0];
        assert_eq!(start, 4);
        assert!(end >= 27, "the region reaches the closing fence: {end}");
    }

    #[test]
    fn image_syntax_is_a_region_but_alt_text_stays_visible() {
        assert_eq!(plain("图 ![甲](https://a.b) 在此。"), vec![(2, 4), (5, 19)]);
    }

    #[test]
    fn reference_blocks_region_from_the_marker_line_to_the_end() {
        let raw = "正文一段。\n参考文献\n[1] 张三. 题名. 2024.";
        let found = plain(raw);
        let body: Vec<char> = raw.chars().collect();
        let expected = gloss_plumb::engine::field::reference_block_spans(&body);
        assert_eq!(
            found, expected,
            "the references block rides the built-in helper"
        );
        assert!(!expected.is_empty(), "the marker line opens the block");
    }

    #[test]
    fn table_separator_rows_become_regions() {
        let raw = "| 甲 | 乙 |\n|---|---|\n| 一 | 二 |";
        let found = plain(raw);
        assert!(found.contains(&(10, 19)), "{found:?}");
    }

    #[test]
    fn footnote_regions_cover_definitions_and_inline_markers_on_markup_tasks() {
        let raw = "结论见正文。[^1]\n\n[^1]: 参见手册（2024 版）。";
        let found = plain(raw);
        assert!(
            found.contains(&(6, 10)),
            "the inline marker is syntax: {found:?}"
        );
        assert!(
            found.contains(&(12, 31)),
            "the definition line rides a region: {found:?}"
        );
    }

    #[test]
    fn footnote_inline_markers_become_regions_without_definitions() {
        assert_eq!(plain("见 [^注1] 说明。"), vec![(2, 7)]);
    }

    #[test]
    fn footnote_definitions_stay_judged_on_plain_tasks() {
        let document = parse_field(
            false,
            true,
            &contract_facts(),
            &Lang::Zh,
            "结论见正文。[^1]\n\n[^1]: 参见手册（2024 版）。",
        );
        assert!(
            !document.external.contains(&(16, 32)),
            "a plain task keeps the definition line judged like the legacy parse"
        );
    }

    #[test]
    fn non_definition_bracket_lines_stay_visible() {
        assert!(
            plain("正文中 [注] 这样的标记。").is_empty(),
            "a plain bracket line is no footnote definition"
        );
        assert!(
            plain("正文中 [注2] 一节。").is_empty(),
            "plain brackets without the caret stay visible"
        );
    }

    #[test]
    fn atomic_structure_events_flag_the_plain_task_too() {
        let document = parse_field(
            false,
            true,
            &contract_facts(),
            &Lang::Zh,
            "执行 `printf(\"%s\", x)` 输出结果。",
        );
        assert!(
            document.markdown_forbidden,
            "inline code flags the plain task like the legacy parse"
        );
        assert_eq!(document.external, vec![(3, 20)]);
    }

    #[test]
    fn markdown_forbidden_flags_track_the_task_switch() {
        let allowed = parse_field(true, true, &contract_facts(), &Lang::Zh, "**重点**正文。");
        assert!(!allowed.markdown_forbidden);
        let forbidden = parse_field(false, true, &contract_facts(), &Lang::Zh, "**重点**正文。");
        assert!(forbidden.markdown_forbidden);
        let plain_text = parse_field(false, true, &contract_facts(), &Lang::Zh, "纯正文一句话。");
        assert!(!plain_text.markdown_forbidden);
    }

    #[test]
    fn odd_markdown_pairs_judge_fences_and_backticks_on_markup_tasks() {
        assert!(!super::odd_markdown_pairs(false, "```rust\nfn main() {}"));
        assert!(super::odd_markdown_pairs(true, "```rust\nfn main() {}"));
        assert!(super::odd_markdown_pairs(true, "落单反引号 ` 在正文。"));
        assert!(!super::odd_markdown_pairs(
            true,
            "```rust\nfn main() {}\n```\n`code`"
        ));
    }

    #[test]
    fn english_target_quotes_region_bodies_without_latin() {
        assert_eq!(regions("The “道德” way home.", Lang::En), vec![(4, 8)]);
        assert_eq!(regions("翻译 \"a tool\" 试用。", Lang::Zh), vec![(3, 11)]);
    }
}
