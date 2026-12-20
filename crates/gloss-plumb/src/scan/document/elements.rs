//! 要素识别：行级与字符级的文档要素判读——列举标记、题注（图表行首、式行
//! 尾）、目次行与引注触发词；标题编号模式随编号件（ordinals）判读。全部判
//! 据是行首形态与触发词的封闭常量，属文档结构记号，不是字符判定事实，各常量行带放行注记
//! （langspec:allow）；识别只产出事实行，对错判断归匹配层谓
//! 词。逐函数有界：数字段封顶三位、编号段封顶三段，不成段即放行，识别退化
//! 为不报而非误报。

use crate::core::span::Span;

use super::{
    Caption, CaptionEnd, CaptionKind, DotForm, Heading, HeadingMark, LeaderForm, ListItem,
    MarkerForm, OrdinalForm, RefObject, Reference, SentenceEnd, TocEntry,
};

use super::ordinals::{digit_run, digits_before, han_numeral, paren_ordinal};

const DASH_SEPS: [char; 3] = ['-', '－', '—']; // langspec:allow 编号段分隔记号，文档结构判据常量
const BULLETS: [char; 3] = ['-', '*', '•']; // langspec:allow 列举符号，文档结构判据常量
const REF_TRIGGERS: [char; 6] = ['见', '如', '按', '参', '详', '对']; // langspec:allow 引注触发字，文档结构判据常量
const MATH_MARKS: [char; 8] = ['=', '≠', '≈', '±', '≤', '≥', '×', '÷']; // langspec:allow 式题注判据记号，文档结构判据常量
const BODY_PUNCT: [char; 9] = [':', '：', ';', '；', ',', '，', '。', '！', '？']; // langspec:allow 目次标题排除标点，文档结构判据常量

pub(super) fn leader_marked(chars: &[char], text: Span) -> bool {
    chars
        .get(text.start()..text.end())
        .is_some_and(|slice| slice.contains(&'…')) // langspec:allow 题注行点线守卫，文档结构判据常量
}

pub(super) struct Line {
    pub(super) span: Span,
    pub(super) text: Span,
}

pub(super) fn at(chars: &[char], index: usize) -> Option<char> {
    chars.get(index).copied()
}

pub(super) fn line_spans(chars: &[char]) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut start = 0usize;
    for (index, ch) in chars.iter().enumerate() {
        if *ch == '\n' {
            if let Some(line) = build_line(chars, start, index) {
                lines.push(line);
            }
            start = index + 1;
        }
    }
    if let Some(line) = build_line(chars, start, chars.len()) {
        lines.push(line);
    }
    lines
}

fn build_line(chars: &[char], start: usize, end: usize) -> Option<Line> {
    let span = Span::new(start, end).ok()?;
    let head = trimmed_start(chars, span);
    let tail = trimmed_end(chars, span).max(head);
    let text = Span::new(head, tail).ok()?;
    Some(Line { span, text })
}

fn trimmed_start(chars: &[char], bounds: Span) -> usize {
    let mut head = bounds.start();
    while head < bounds.end() && at(chars, head).is_some_and(char::is_whitespace) {
        head += 1;
    }
    head
}

fn trimmed_end(chars: &[char], bounds: Span) -> usize {
    let mut tail = bounds.end();
    while tail > bounds.start() && at(chars, tail - 1).is_some_and(char::is_whitespace) {
        tail -= 1;
    }
    tail
}

pub(super) fn trimmed_within(chars: &[char], bounds: Span) -> Option<Span> {
    let head = trimmed_start(chars, bounds);
    Span::new(head, trimmed_end(chars, bounds).max(head)).ok()
}

pub(super) fn title_span(chars: &[char], from: usize, to: usize) -> Option<Span> {
    let mut head = from;
    while head < to && at(chars, head).is_some_and(char::is_whitespace) {
        head += 1;
    }
    Span::new(head, to.max(head)).ok()
}

pub(super) fn parse_item(chars: &[char], line: &Line) -> Option<ListItem> {
    let text = line.text;
    if text.is_empty() {
        return None;
    }
    let marker = item_marker(chars, text.start(), text.end())?;
    let indent = (text.start() - line.span.start()) as u32;
    let final_punct = sentence_end(at(chars, text.end() - 1));
    Some(ListItem {
        span: text,
        marker,
        indent,
        final_punct,
    })
}

fn item_marker(chars: &[char], start: usize, end: usize) -> Option<MarkerForm> {
    if let Some((cursor, _)) = digit_run(chars, start, end, 3) {
        let followed = at(chars, cursor + 1).is_some_and(|c| c.is_ascii_digit());
        return match at(chars, cursor) {
            Some('、') => Some(MarkerForm::Digit), // langspec:allow 列举顿号标记，文档结构判据常量
            Some('.') if !followed => Some(MarkerForm::Digit),
            _ => None,
        };
    }
    if let Some((cursor, _)) = han_numeral(chars, start)
        && at(chars, cursor) == Some('、')
    // langspec:allow 汉字序数收尾顿号，文档结构判据常量
    {
        return Some(MarkerForm::Han);
    }
    if paren_ordinal(chars, start, end).is_some() {
        return Some(MarkerForm::Paren);
    }
    if at(chars, start).is_some_and(|c| BULLETS.contains(&c))
        && at(chars, start + 1).is_some_and(char::is_whitespace)
    {
        return Some(MarkerForm::Bullet);
    }
    None
}

fn sentence_end(mark: Option<char>) -> SentenceEnd {
    match mark {
        Some('。') => SentenceEnd::Period, // langspec:allow 句号收尾的属性读出，结构属性非字符判定
        Some('！') => SentenceEnd::Exclaim,
        Some('？') => SentenceEnd::Question,
        Some('；') => SentenceEnd::Semicolon,
        Some('：') => SentenceEnd::Colon,
        Some('，') => SentenceEnd::Comma,
        Some('、') => SentenceEnd::Dunhao,
        _ => SentenceEnd::Unmarked,
    }
}

pub(super) fn parse_caption(chars: &[char], text: Span, index: usize) -> Option<Caption> {
    if leader_marked(chars, text) {
        return None;
    }
    match at(chars, text.start()) {
        Some('图') => figure_table_caption(chars, text, CaptionKind::Figure, index),
        Some('表') => figure_table_caption(chars, text, CaptionKind::Table, index),
        _ => formula_caption(chars, text, index),
    }
}

fn figure_table_caption(
    chars: &[char],
    text: Span,
    kind: CaptionKind,
    index: usize,
) -> Option<Caption> {
    let (mut cursor, mut number) = digit_run(chars, text.start() + 1, text.end(), 2)?;
    let mut chapter = None;
    if at(chars, cursor).is_some_and(|c| DASH_SEPS.contains(&c))
        && let Some((next, serial)) = digit_run(chars, cursor + 1, text.end(), 2)
    {
        chapter = Some(number);
        number = serial;
        cursor = next;
    }
    let ending = if cursor >= text.end() {
        CaptionEnd::Absent
    } else {
        match at(chars, cursor) {
            Some('：') | Some(':') => CaptionEnd::Colon, // langspec:allow 题注冒号结尾形态判据
            Some(c) if c.is_whitespace() => CaptionEnd::Space,
            Some(_) => return None,
            None => CaptionEnd::Absent,
        }
    };
    Some(Caption {
        span: text,
        kind,
        number,
        chapter,
        line: index as u32,
        ending,
    })
}

fn formula_caption(chars: &[char], text: Span, index: usize) -> Option<Caption> {
    let (start, end) = (text.start(), text.end());
    let body = chars.get(start..end)?;
    if !body.iter().any(|c| MATH_MARKS.contains(c)) || end == 0 {
        return None;
    }
    if matches!(at(chars, end - 1), Some('）') | Some(')')) {
        // langspec:allow 式题注闭括号残留判据
        let (number, chapter) = paren_number_before(chars, start, end - 1)?;
        return Some(Caption {
            span: text,
            kind: CaptionKind::Formula,
            number,
            chapter,
            line: index as u32,
            ending: CaptionEnd::Absent,
        });
    }
    let (run_start, number) = digits_before(chars, start, end, 2)?;
    if run_start > start + 1
        && at(chars, run_start - 1).is_some_and(char::is_whitespace)
        && at(chars, run_start - 2).is_some_and(|c| c.is_alphanumeric())
    {
        return Some(Caption {
            span: text,
            kind: CaptionKind::Formula,
            number,
            chapter: None,
            line: index as u32,
            ending: CaptionEnd::Absent,
        });
    }
    None
}

fn paren_number_before(chars: &[char], floor: usize, close: usize) -> Option<(u32, Option<u32>)> {
    let (serial_start, number) = digits_before(chars, floor, close, 2)?;
    if serial_start > floor
        && at(chars, serial_start - 1).is_some_and(|c| DASH_SEPS.contains(&c))
        && let Some((_, prefix)) = digits_before(chars, floor, serial_start - 1, 2)
    {
        return Some((prefix, Some(number)));
    }
    if serial_start == floor || !matches!(at(chars, serial_start - 1), Some('（') | Some('(')) {
        // langspec:allow 题注括号对开侧，文档结构判据常量
        return None;
    }
    Some((number, None))
}

pub(super) fn parse_toc_entry(chars: &[char], text: Span) -> Option<TocEntry> {
    let (page_start, page) = digits_before(chars, text.start(), text.end(), 3)?;
    let (leader_end, leader) = toc_leader(chars, text.start(), page_start)?;
    let mut title_end = leader_end;
    while title_end > text.start() && at(chars, title_end - 1).is_some_and(char::is_whitespace) {
        title_end -= 1;
    }
    if title_end == text.start() {
        return None;
    }
    let title = chars.get(text.start()..title_end)?;
    if title.iter().any(|c| BODY_PUNCT.contains(c)) {
        return None;
    }
    if title.iter().all(|c| c.is_ascii_digit() || *c == '.') {
        // langspec:allow 目次题名非空守卫，文档结构判据常量
        return None;
    }
    Some(TocEntry {
        span: text,
        title: Span::new(text.start(), title_end).ok()?,
        page,
        leader,
    })
}

fn toc_leader(chars: &[char], floor: usize, page_start: usize) -> Option<(usize, LeaderForm)> {
    let mut cursor = page_start;
    while cursor > floor && at(chars, cursor - 1).is_some_and(char::is_whitespace) {
        cursor -= 1;
    }
    let mut dots = 0usize;
    while cursor > floor && at(chars, cursor - 1) == Some('…') {
        // langspec:allow 目次点线引导判据
        cursor -= 1;
        dots += 1;
    }
    if dots > 0 {
        return Some((cursor, LeaderForm::Dots));
    }
    let mut blanks = 0usize;
    let mut back = page_start;
    while back > floor && at(chars, back - 1).is_some_and(char::is_whitespace) {
        back -= 1;
        blanks += 1;
    }
    if blanks >= 2 {
        return Some((back, LeaderForm::Blanks));
    }
    None
}

pub(super) fn scan_references(chars: &[char], external: &[Span]) -> Vec<Reference> {
    let mut out = Vec::new();
    let mut cursor = 0usize;
    while cursor < chars.len() {
        if let Some(region) = external.iter().find(|span| span.contains(cursor)) {
            cursor = region.end();
            continue;
        }
        match try_ref(chars, cursor) {
            Some((end, object, number)) => {
                if let Ok(span) = Span::new(cursor, end) {
                    out.push(Reference {
                        span,
                        object,
                        number,
                    });
                }
                cursor = end;
            }
            None => cursor += 1,
        }
    }
    out
}

fn try_ref(chars: &[char], at_index: usize) -> Option<(usize, RefObject, Vec<u32>)> {
    if !at(chars, at_index).is_some_and(|c| REF_TRIGGERS.contains(&c)) {
        return None;
    }
    let mut cursor = at_index + 1;
    if at(chars, cursor) == Some('第') {
        cursor += 1;
    }
    if let Some((end, number)) = dotted_number(chars, cursor)
        && at(chars, end).is_some_and(|c| c == '节' || c == '章')
    {
        return Some((end + 1, RefObject::Section, number));
    }
    let object = match at(chars, cursor) {
        Some('图') => RefObject::Figure,
        Some('表') => RefObject::Table,
        Some('式') => RefObject::Formula,
        _ => return None,
    };
    cursor += 1;
    let (mut end, number) = if matches!(at(chars, cursor), Some('（') | Some('(')) {
        // langspec:allow 引注括号编号开侧，文档结构判据常量
        paren_number_at(chars, cursor)?
    } else {
        dashed_number(chars, cursor)?
    };
    if number.is_empty() {
        return None;
    }
    if at(chars, end) == Some('所') && at(chars, end + 1) == Some('示') {
        end += 2;
    }
    Some((end, object, number))
}

fn dashed_number(chars: &[char], start: usize) -> Option<(usize, Vec<u32>)> {
    let (mut cursor, first) = digit_run(chars, start, chars.len(), 2)?;
    let mut number = vec![first];
    if at(chars, cursor).is_some_and(|c| DASH_SEPS.contains(&c))
        && let Some((next, serial)) = digit_run(chars, cursor + 1, chars.len(), 2)
    {
        number.push(serial);
        cursor = next;
    }
    Some((cursor, number))
}

fn dotted_number(chars: &[char], start: usize) -> Option<(usize, Vec<u32>)> {
    let (mut cursor, first) = digit_run(chars, start, chars.len(), 3)?;
    let mut number = vec![first];
    while at(chars, cursor) == Some('.')
        && at(chars, cursor + 1).is_some_and(|c| c.is_ascii_digit())
    {
        let (next, value) = digit_run(chars, cursor + 1, chars.len(), 3)?;
        number.push(value);
        cursor = next;
    }
    Some((cursor, number))
}

fn paren_number_at(chars: &[char], open_at: usize) -> Option<(usize, Vec<u32>)> {
    let open = at(chars, open_at)?;
    let close = if open == '（' { '）' } else { ')' }; // langspec:allow 引注括号对闭侧，文档结构判据常量
    let (mut cursor, first) = digit_run(chars, open_at + 1, chars.len(), 2)?;
    let mut number = vec![first];
    if at(chars, cursor).is_some_and(|c| DASH_SEPS.contains(&c))
        && let Some((next, serial)) = digit_run(chars, cursor + 1, chars.len(), 2)
    {
        number.push(serial);
        cursor = next;
    }
    if at(chars, cursor) != Some(close) {
        return None;
    }
    Some((cursor + 1, number))
}

pub(super) fn heading_row(chars: &[char], bounds: Span, level: u32) -> Heading {
    let Some(text) = trimmed_within(chars, bounds) else {
        return Heading {
            span: bounds,
            level: Some(level),
            number: Vec::new(),
            ordinal: OrdinalForm::Absent,
            dot_form: DotForm::Absent,
            spaced: false,
            title: bounds,
        };
    };
    match super::ordinals::parse_ordinal(chars, text) {
        Some(found) => {
            let spaced = at(chars, found.tail).is_some_and(char::is_whitespace);
            let title = title_span(chars, found.tail, text.end()).unwrap_or(text);
            Heading {
                span: bounds,
                level: Some(level),
                number: found.number,
                ordinal: found.form,
                dot_form: found.dot,
                spaced,
                title,
            }
        }
        None => Heading {
            span: bounds,
            level: Some(level),
            number: Vec::new(),
            ordinal: OrdinalForm::Absent,
            dot_form: DotForm::Absent,
            spaced: false,
            title: text,
        },
    }
}

pub(super) fn line_covered(line: &Line, external: &[Span], marks: &[HeadingMark]) -> bool {
    external.iter().any(|span| span.intersects(&line.span))
        || marks.iter().any(|mark| mark.span().intersects(&line.span))
}

pub(super) fn is_toc_opener(chars: &[char], text: Span) -> bool {
    text.len() == 2
        && matches!(
            (at(chars, text.start()), at(chars, text.start() + 1)),
            (Some('目'), Some('次')) | (Some('目'), Some('录')) // langspec:allow 目次区开行二字判据
        )
}
