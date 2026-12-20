//! 拉丁片段与拉丁窄缝：字母起头的连续拉丁串与两侧夹住半角标点的窄缝区域。
//! 片段判据沿参考实现既定口径：起点必须是拉丁字母，最短两个字符，词内允许
//! 的半角标点（撇号连字符点斜杠等）随片段吸收，半角空格只在后随仍为拉丁词
//! 时算片段内部，片段尾部收缩掉切错的标点（只保留句末点号撇号问号叹号），
//! 单词后的半角问号叹号还给中文语境，遇到汉字与非拉丁字符截止；网址与路径
//! 比字母更专门，先于片段认领。片段按内容分七类：缩写认全大写短核心与多点
//! 短记号，单位要求符号在登记面内且紧邻（跳过空格）数字，多词片段以句末标
//! 点收尾的算句、否则算短语。窄缝标出两侧都是可打印半角字符、至少一侧是字
//! 母的半角标点（区间含两侧紧邻空格），不认括号引号，不认全角形式；纯数字
//! 之间的标点不划入。自有规范的三张保护区也在本件划出：单字母放行区（字
//! 母段全为单字母且词尾不跟下脚点的字母数字连串——外文规则在区内让开，判
//! 据沿现行判定器的放行面）、计量记号区（前邻数字的分秒号与英寸记号——配
//! 对栈跳过区内字符，引号规则不把记号当引号）与裸词登记区（整词精确匹配
//! 登记面的连串——白名单区，登记词裸用免判）。本件只划区域与归类，不做对
//! 错判断。

use crate::core::span::{Span, SpanError};

use super::class::{Glyph, Sheets};

const INNER_PUNCT: [char; 15] = [
    '\'', '’', // langspec:allow 拉丁片段的桥接与修剪记号机制常量
    '-', '_', '.', '+', '/', '&', '#', '@', ',', ';', ':', '?', '!',
];
const TRAIL_KEEP: [char; 5] = ['.', '\'', '’', '?', '!']; // langspec:allow 拉丁片段的桥接与修剪记号机制常量
const TRIM_EDGES: [char; 4] = ['.', '\'', '’', '-'];
const GAP_PUNCT: [char; 6] = [',', ';', ':', '!', '?', '.'];
const URL_HEADS: [&str; 4] = ["https://", "http://", "ftp://", "www."];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatinKind {
    Word,
    Abbr,
    Phrase,
    Sentence,
    Url,
    Path,
    Unit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LatinSpan {
    span: Span,
    kind: LatinKind,
    bridged: bool,
}

impl LatinSpan {
    pub fn span(&self) -> Span {
        self.span
    }

    pub fn kind(&self) -> LatinKind {
        self.kind
    }

    pub fn bridged(&self) -> bool {
        self.bridged
    }
}

pub fn spans(chars: &[char], sheets: &Sheets) -> Result<Vec<LatinSpan>, SpanError> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < chars.len() {
        if let Some(end) = url_end(chars, at, sheets) {
            push(&mut out, at, end, LatinKind::Url)?;
            at = end;
        } else if let Some(end) = path_end(chars, at, sheets) {
            push(&mut out, at, end, LatinKind::Path)?;
            at = end;
        } else if chars.get(at).is_some_and(|ch| ch.is_ascii_alphabetic()) {
            let mut end = consume(chars, sheets, at);
            let mut bridged = false;
            while let Some(next) = bridge_step(chars, end, at, sheets) {
                bridged = true;
                end = consume(chars, sheets, next);
            }
            if drops_query_tail(chars, at, end) {
                end -= 1;
            }
            if end - at >= 2 {
                push_bridged(&mut out, at, end, classify(chars, at, end, sheets), bridged)?;
            }
            at = if end > at { end } else { at + 1 };
        } else {
            at += 1;
        }
    }
    Ok(out)
}

fn push(
    out: &mut Vec<LatinSpan>,
    start: usize,
    end: usize,
    kind: LatinKind,
) -> Result<(), SpanError> {
    push_bridged(out, start, end, kind, false)
}

fn push_bridged(
    out: &mut Vec<LatinSpan>,
    start: usize,
    end: usize,
    kind: LatinKind,
    bridged: bool,
) -> Result<(), SpanError> {
    out.push(LatinSpan {
        span: Span::new(start, end)?,
        kind,
        bridged,
    });
    Ok(())
}

const ELLIPSIS: char = '…'; // langspec:allow 拉丁片段的桥接与修剪记号机制常量
const DASH_BRIDGE: [char; 2] = ['—', '―'];

fn bridge_step(chars: &[char], end: usize, span_start: usize, sheets: &Sheets) -> Option<usize> {
    let mut at = end;
    let head = chars.get(at).copied()?;
    let run_char = if head == ELLIPSIS {
        ELLIPSIS
    } else if DASH_BRIDGE.contains(&head) {
        head
    } else {
        return None;
    };
    while chars.get(at).copied() == Some(run_char) {
        at += 1;
    }
    if run_char == ELLIPSIS && at - end < 2 {
        return None;
    }
    if end - span_start < 2 {
        return None;
    }
    if !chars
        .get(end - 1)
        .copied()
        .is_some_and(|ch| ch.is_ascii_alphanumeric())
    {
        return None;
    }
    if !chars
        .get(at)
        .copied()
        .is_some_and(|ch| ch.is_ascii_alphabetic())
    {
        return None;
    }
    if !chars
        .get(at + 1)
        .copied()
        .is_some_and(|ch| ch.is_ascii_alphanumeric())
    {
        return None;
    }
    if url_end(chars, at, sheets).is_some() {
        return None;
    }
    Some(at)
}

pub fn gaps(chars: &[char]) -> Result<Vec<Span>, SpanError> {
    let mut out = Vec::new();
    let mut floor = 0usize;
    let mut at = floor;
    while let Some(&ch) = chars.get(at) {
        if GAP_PUNCT.contains(&ch) {
            let mut low = at;
            while low > floor && matches!(chars.get(low - 1), Some(' ') | Some('\t')) {
                low -= 1;
            }
            let mut high = at + 1;
            while matches!(chars.get(high), Some(' ') | Some('\t')) {
                high += 1;
            }
            if let Some(span) = gap_span(chars, low, high) {
                out.push(span);
                floor = high;
                at = high;
                continue;
            }
        }
        at += 1;
    }
    Ok(out)
}

fn gap_span(chars: &[char], low: usize, high: usize) -> Option<Span> {
    let head = low
        .checked_sub(1)
        .and_then(|index| chars.get(index))
        .copied();
    let tail = chars.get(high).copied();
    let printable_on_both_sides =
        head.is_some_and(is_printable_ascii) && tail.is_some_and(is_printable_ascii);
    let letter_on_one_side = head.is_some_and(|ch| ch.is_ascii_alphabetic())
        || tail.is_some_and(|ch| ch.is_ascii_alphabetic());
    if printable_on_both_sides && letter_on_one_side {
        Span::new(low, high).ok()
    } else {
        None
    }
}

fn is_printable_ascii(ch: char) -> bool {
    ('\u{21}'..='\u{7E}').contains(&ch)
}

fn url_end(chars: &[char], at: usize, sheets: &Sheets) -> Option<usize> {
    let mut head = None;
    for candidate in URL_HEADS {
        if starts_with(chars, at, candidate) {
            head = Some(candidate.chars().count());
        }
    }
    consume_url_like(chars, at, head?, sheets)
}

fn path_end(chars: &[char], at: usize, sheets: &Sheets) -> Option<usize> {
    let three = chars.get(at).is_some_and(|ch| ch.is_ascii_alphabetic())
        && chars.get(at + 1) == Some(&':')
        && chars.get(at + 2) == Some(&'\\');
    let double_dot_slash = chars.get(at) == Some(&'.')
        && chars.get(at + 1) == Some(&'.')
        && chars.get(at + 2) == Some(&'/');
    let head = if three || double_dot_slash {
        3
    } else if (chars.get(at) == Some(&'.') || chars.get(at) == Some(&'~'))
        && chars.get(at + 1) == Some(&'/')
    {
        2
    } else {
        return None;
    };
    consume_url_like(chars, at, head, sheets)
}

fn consume_url_like(chars: &[char], at: usize, head: usize, sheets: &Sheets) -> Option<usize> {
    let mut end = at + head;
    while chars.get(end).is_some_and(|&ch| keeps_url_char(sheets, ch)) {
        end += 1;
    }
    if end > at + head { Some(end) } else { None }
}

fn keeps_url_char(sheets: &Sheets, ch: char) -> bool {
    !matches!(
        sheets.glyph(ch),
        Glyph::Space | Glyph::Han | Glyph::CjkPunct | Glyph::Fullwidth
    )
}

fn starts_with(chars: &[char], at: usize, head: &str) -> bool {
    head.chars()
        .enumerate()
        .all(|(offset, expected)| chars.get(at + offset) == Some(&expected))
}

fn consume(chars: &[char], sheets: &Sheets, start: usize) -> usize {
    let mut end = start;
    loop {
        while chars
            .get(end)
            .is_some_and(|&ch| ch.is_ascii_alphanumeric() || INNER_PUNCT.contains(&ch))
        {
            end += 1;
        }
        let mut probe = end;
        while chars.get(probe) == Some(&' ') {
            probe += 1;
        }
        let resumes = chars.get(probe).is_some_and(|ch| ch.is_ascii_alphabetic())
            && url_end(chars, probe, sheets).is_none();
        if probe > end && resumes {
            end = probe;
        } else {
            break;
        }
    }
    shrink_trail(chars, start, end)
}

fn shrink_trail(chars: &[char], start: usize, mut end: usize) -> usize {
    while end > start
        && !chars
            .get(end - 1)
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || TRAIL_KEEP.contains(ch))
    {
        end -= 1;
    }
    end
}

fn drops_query_tail(chars: &[char], start: usize, end: usize) -> bool {
    end > start + 1
        && matches!(chars.get(end - 1), Some('?') | Some('!'))
        && word_runs(chars, start, end - 1) < 2
}

fn word_runs(chars: &[char], start: usize, end: usize) -> usize {
    let mut runs = 0usize;
    let mut in_word = false;
    for ch in chars.get(start..end).into_iter().flatten() {
        if ch.is_whitespace() {
            in_word = false;
        } else if !in_word {
            in_word = true;
            runs += 1;
        }
    }
    runs
}

fn classify(chars: &[char], start: usize, end: usize, sheets: &Sheets) -> LatinKind {
    if word_runs(chars, start, end) > 1 {
        return if matches!(chars.get(end - 1), Some('.') | Some('?') | Some('!')) {
            LatinKind::Sentence
        } else {
            LatinKind::Phrase
        };
    }
    classify_token(chars, start, end, sheets)
}

fn classify_token(chars: &[char], start: usize, end: usize, sheets: &Sheets) -> LatinKind {
    let (low, high) = trim_edges(chars, start, end);
    if low == high {
        return LatinKind::Word;
    }
    if double_dot(chars, start, end) {
        return LatinKind::Sentence;
    }
    let core = chars.get(low..high);
    if core.is_some_and(|core| sheets.has_unit(core)) && digit_before(chars, start) {
        return LatinKind::Unit;
    }
    if high - low <= 6 && upper_cased(chars, low, high) {
        return LatinKind::Abbr;
    }
    if dot_count(chars, start, end) >= 2 && end - start <= 10 {
        return LatinKind::Abbr;
    }
    LatinKind::Word
}

fn trim_edges(chars: &[char], start: usize, end: usize) -> (usize, usize) {
    let mut low = start;
    let mut high = end;
    while low < high && chars.get(low).is_some_and(|ch| TRIM_EDGES.contains(ch)) {
        low += 1;
    }
    while high > low
        && chars
            .get(high - 1)
            .is_some_and(|ch| TRIM_EDGES.contains(ch))
    {
        high -= 1;
    }
    (low, high)
}

fn double_dot(chars: &[char], start: usize, end: usize) -> bool {
    (start..end.saturating_sub(1))
        .any(|index| chars.get(index) == Some(&'.') && chars.get(index + 1) == Some(&'.'))
}

fn upper_cased(chars: &[char], low: usize, high: usize) -> bool {
    let mut cased = 0usize;
    for ch in chars.get(low..high).into_iter().flatten() {
        if ch.is_alphabetic() {
            if !ch.is_uppercase() {
                return false;
            }
            cased += 1;
        }
    }
    cased > 0
}

fn dot_count(chars: &[char], start: usize, end: usize) -> usize {
    chars
        .get(start..end)
        .into_iter()
        .flatten()
        .filter(|&&ch| ch == '.')
        .count()
}

fn digit_before(chars: &[char], start: usize) -> bool {
    let mut cursor = start;
    while cursor > 0 && chars.get(cursor - 1) == Some(&' ') {
        cursor -= 1;
    }
    cursor > 0 && chars.get(cursor - 1).is_some_and(|ch| ch.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars_of(raw: &str) -> Vec<char> {
        raw.chars().collect()
    }

    fn spans_of(raw: &str) -> Vec<(usize, usize, LatinKind)> {
        spans(&chars_of(raw), &Sheets::minimal())
            .unwrap_or_else(|error| panic!("fixture latin spans must build: {error}"))
            .into_iter()
            .map(|item| (item.span().start(), item.span().end(), item.kind()))
            .collect()
    }

    fn gaps_of(raw: &str) -> Vec<(usize, usize)> {
        gaps(&chars_of(raw))
            .unwrap_or_else(|error| panic!("fixture latin gaps must build: {error}"))
            .into_iter()
            .map(|span| (span.start(), span.end()))
            .collect()
    }

    #[test]
    fn latin_words_start_on_letters_stop_at_cjk_and_skip_single_letters() {
        assert_eq!(spans_of("他说 OK 然后"), vec![(3, 5, LatinKind::Abbr)]);
        assert_eq!(spans_of("图A"), Vec::new(), "a single letter is no span");
        assert_eq!(spans_of("5kg"), vec![(1, 3, LatinKind::Unit)]);
        assert_eq!(spans_of("密"), Vec::new());
    }

    #[test]
    fn latin_words_swallow_inner_punct_and_shrink_cut_tails() {
        assert_eq!(
            spans_of("信中 It depends, really. 显得"),
            vec![(3, 22, LatinKind::Sentence)]
        );
        assert_eq!(spans_of("他说 OK, 然后"), vec![(3, 5, LatinKind::Abbr)]);
        assert_eq!(spans_of("C++ 与 AT&T"), vec![(6, 10, LatinKind::Abbr)]);
        assert_eq!(spans_of("他说 OK? 然后"), vec![(3, 5, LatinKind::Abbr)]);
        assert_eq!(
            spans_of("hello world? 好"),
            vec![(0, 12, LatinKind::Sentence)]
        );
    }

    #[test]
    fn latin_urls_and_paths_claim_their_spans() {
        assert_eq!(
            spans_of("见 https://a.com/x?q=1 即"),
            vec![(2, 21, LatinKind::Url)]
        );
        assert_eq!(
            spans_of("开 www.example.com 好"),
            vec![(2, 17, LatinKind::Url)]
        );
        assert_eq!(spans_of("在 C:\\x\\y 下的"), vec![(2, 8, LatinKind::Path)]);
        assert_eq!(spans_of("跑 ./bin/run 就"), vec![(2, 11, LatinKind::Path)]);
        assert_eq!(spans_of("在 ~/docs 找"), vec![(2, 8, LatinKind::Path)]);
        assert_eq!(spans_of("上 ../out 侧"), vec![(2, 8, LatinKind::Path)]);
    }

    #[test]
    fn latin_units_need_a_registered_symbol_and_a_digit_before() {
        assert_eq!(spans_of("5 kg 重"), vec![(2, 4, LatinKind::Unit)]);
        assert_eq!(spans_of("拿 kg 去"), vec![(2, 4, LatinKind::Word)]);
        assert_eq!(spans_of("每 10 min 一次"), vec![(5, 8, LatinKind::Unit)]);
        assert_eq!(spans_of("16 GB 的"), vec![(3, 5, LatinKind::Unit)]);
    }

    #[test]
    fn latin_abbrs_need_short_upper_cores_or_dotted_marks() {
        assert_eq!(spans_of("测 DNA 样"), vec![(2, 5, LatinKind::Abbr)]);
        assert_eq!(spans_of("见 e.g. 一"), vec![(2, 6, LatinKind::Abbr)]);
        assert_eq!(spans_of("读 U.S.A. 史"), vec![(2, 8, LatinKind::Abbr)]);
        assert_eq!(spans_of("说 don't 别"), vec![(2, 7, LatinKind::Word)]);
    }

    #[test]
    fn latin_gaps_mark_half_punct_between_printable_sides_with_a_letter() {
        assert_eq!(gaps_of("Immunobiology, 5th Edition"), vec![(13, 15)]);
        assert_eq!(gaps_of("a, b"), vec![(1, 3)]);
        assert_eq!(gaps_of("1,000 与 2020, 2021年"), Vec::new());
        assert_eq!(gaps_of("他说“ok”好"), Vec::new());
        assert_eq!(gaps_of("他说，好。"), Vec::new());
    }

    #[test]
    fn latin_gaps_do_not_rescan_inside_a_previous_span() {
        assert_eq!(gaps_of("a, ,b"), vec![(1, 3)]);
        assert_eq!(gaps_of("a. b. c"), vec![(1, 3), (4, 6)]);
    }

    #[test]
    fn latin_multi_word_bodies_split_phrase_from_sentence() {
        assert_eq!(spans_of("hello world 好"), vec![(0, 11, LatinKind::Phrase)]);
        assert_eq!(
            spans_of("keep going! 走"),
            vec![(0, 11, LatinKind::Sentence)]
        );
        assert_eq!(spans_of("U.S. stock 好"), vec![(0, 10, LatinKind::Phrase)]);
    }
}

#[cfg(test)]
mod prop {
    use super::Sheets;
    use super::gaps;
    use super::spans;
    use crate::core::span::Span;
    use crate::scan::prop::scattered_text;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn latin_output_stays_ordered_disjoint_and_in_bounds(raw in scattered_text()) {
            let chars = raw.chars().collect::<Vec<_>>();
            let sheets = Sheets::minimal();
            let items = spans(&chars, &sheets)
                .unwrap_or_else(|error| panic!("latin spans must build: {error}"));
            let mut previous: Option<Span> = None;
            for item in &items {
                let span = item.span();
                prop_assert!(span.end() <= chars.len(), "span must stay in bounds");
                if let Some(before) = previous {
                    prop_assert!(before < span, "spans must ascend");
                    prop_assert!(before.end() <= span.start(), "spans must not overlap");
                }
                previous = Some(span);
            }
            let gaps = gaps(&chars)
                .unwrap_or_else(|error| panic!("latin gaps must build: {error}"));
            let mut previous: Option<Span> = None;
            for span in &gaps {
                if let Some(before) = previous {
                    prop_assert!(before < *span, "gaps must ascend");
                    prop_assert!(before.end() <= span.start(), "gaps must not overlap");
                }
                previous = Some(*span);
            }
        }
    }
}
