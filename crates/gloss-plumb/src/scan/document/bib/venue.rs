//! 带放行注记（langspec:allow）。

use super::marks::{at_string_end, bare_year_at, separator_or_end, skip_ws, year_end_ok};
use super::publish::digits_run;

const VENUE_NAME_HINTS: &[&str] = &[
    "学报",   // langspec:allow 文献结构判据常量
    "期刊",   // langspec:allow 文献结构判据常量
    "杂志",   // langspec:allow 文献结构判据常量
    "科学",   // langspec:allow 文献结构判据常量
    "评论",   // langspec:allow 文献结构判据常量
    "通报",   // langspec:allow 文献结构判据常量
    "通讯",   // langspec:allow 文献结构判据常量
    "会刊",   // langspec:allow 文献结构判据常量
    "年刊",   // langspec:allow 文献结构判据常量
    "日报",   // langspec:allow 文献结构判据常量
    "晚报",   // langspec:allow 文献结构判据常量
    "时报",   // langspec:allow 文献结构判据常量
    "新闻",   // langspec:allow 文献结构判据常量
    "周刊",   // langspec:allow 文献结构判据常量
    "月刊",   // langspec:allow 文献结构判据常量
    "教学",   // langspec:allow 文献结构判据常量
    "会议录", // langspec:allow 文献结构判据常量
    "论文集", // langspec:allow 文献结构判据常量
    "文摘",   // langspec:allow 文献结构判据常量
]; // langspec:allow 刊名提示词表，文献结构判据常量

pub(super) fn venue_fulldate_at_start(text: &[char]) -> bool {
    for len in 1..=60usize {
        if text.get(len - 1).is_some_and(|c| {
            matches!(
                c,
                '\n' | ',' | '，' | ';' | '；' | '.' | '。' | '！' | '？' | '!' | '?' // langspec:allow 刊名排除符，体例记号
            )
        }) {
            break;
        }
        let mut cursor = len;
        cursor += skip_ws(text, cursor) - cursor;
        if !matches!(text.get(cursor), Some(',') | Some('，')) {
            // langspec:allow 出版项逗号，体例记号
            continue;
        }
        cursor += 1;
        cursor += skip_ws(text, cursor) - cursor;
        let Some(year_end) = bare_year_at(text, cursor) else {
            continue;
        };
        let mut cursor = year_end;
        if !fulldate_part(text, &mut cursor) || !fulldate_part(text, &mut cursor) {
            continue;
        }
        if let Some(open) = text.get(cursor)
            && matches!(open, '(' | '（')
        // langspec:allow 版次开括号，体例记号
        {
            // langspec:allow 文献结构判据记号，体例记号
            let mut probe = cursor + 1;
            probe += skip_ws(text, probe) - probe;
            let digits = digits_run(text, probe, 4);
            if digits > 0 {
                probe += digits;
                probe += skip_ws(text, probe) - probe;
                if matches!(text.get(probe), Some(')') | Some('）')) {
                    // langspec:allow 版次闭括号，体例记号
                    cursor = probe + 1;
                }
            }
        }
        if separator_or_end(text, cursor) {
            return true;
        }
    }
    false
}

pub(super) fn fulldate_part(text: &[char], cursor: &mut usize) -> bool {
    if !matches!(text.get(*cursor), Some('-') | Some('/') | Some('.')) {
        // langspec:allow 日期分隔号，体例记号
        return false;
    }
    *cursor += 1;
    let digits = digits_run(text, *cursor, 2);
    if digits == 0 {
        return false;
    }
    *cursor += digits;
    true
}

pub(super) fn looks_venue_year(text: &[char]) -> bool {
    venue_year_len(text).is_some_and(|end| !title_sentence_after(text.get(end..).unwrap_or(&[])))
}

fn venue_year_len(text: &[char]) -> Option<usize> {
    venue_len_year_tail(text, |chars, cursor| {
        bare_year_at(chars, cursor).filter(|end| year_end_ok(chars, *end))
    })
}

pub(super) fn looks_venue_volume(text: &[char]) -> bool {
    venue_len_year_tail(text, |chars, cursor| {
        for count in (1..=4usize).rev() {
            if digits_run(chars, cursor, count) == count {
                let mut probe = cursor + count;
                probe += skip_ws(chars, probe) - probe;
                if matches!(chars.get(probe), Some('（') | Some('(')) {
                    // langspec:allow 卷期开括号，体例记号
                    let mut probe = probe + 1;
                    probe += skip_ws(chars, probe) - probe;
                    let inner = digits_run(chars, probe, 4);
                    if inner > 0 {
                        probe += inner;
                        probe += skip_ws(chars, probe) - probe;
                        if matches!(chars.get(probe), Some('）') | Some(')')) {
                            // langspec:allow 卷期闭括号，体例记号
                            return Some(probe + 1);
                        }
                    }
                }
            }
        }
        None
    })
    .is_some_and(|end| separator_or_end(text, end))
}

fn venue_len_year_tail(
    text: &[char],
    tail: impl Fn(&[char], usize) -> Option<usize>,
) -> Option<usize> {
    for len in 1..=60usize {
        if len > text.len()
            || text.get(len - 1).is_some_and(|c| {
                matches!(
                    c,
                    '\n' | ',' | '，' | ';' | '；' | '.' | '。' // langspec:allow 刊名排除符，体例记号
                )
            })
        {
            break;
        }
        let mut cursor = len;
        cursor += skip_ws(text, cursor) - cursor;
        if !matches!(text.get(cursor), Some(',') | Some('，')) {
            // langspec:allow 出版项逗号，体例记号
            continue;
        }
        cursor += 1;
        cursor += skip_ws(text, cursor) - cursor;
        if let Some(end) = tail(text, cursor) {
            return Some(end);
        }
    }
    None
}

fn title_sentence_after(after: &[char]) -> bool {
    for start in year_suffix_candidates(after) {
        let mut cursor = skip_ws(after, start);
        if matches!(after.get(cursor), Some('.') | Some('。')) {
            // langspec:allow 题名句句点，体例记号
            cursor += 1;
            cursor += skip_ws(after, cursor) - cursor;
            if cursor < after.len() && !after.get(cursor).is_some_and(|c| c.is_whitespace()) {
                return true;
            }
        }
    }
    false
}

fn year_suffix_candidates(after: &[char]) -> Vec<usize> {
    let mut candidates = vec![0usize];
    let mut cursor = skip_ws(after, 0);
    if after.get(cursor) == Some(&'年') {
        // langspec:allow 年份后缀字，体例记号
        cursor += 1;
        if after.get(cursor) == Some(&'版') {
            // langspec:allow 年份版字，体例记号
            cursor += 1;
        }
        candidates.push(cursor);
    }
    candidates
}

pub(super) fn looks_terminal_venue_year(text: &[char]) -> bool {
    for prefix in 0..=80usize {
        if prefix > 0
            && text.get(prefix - 1).is_some_and(|c| {
                matches!(
                    c,
                    '\n' | '.' | '!' | '?' | '。' | '！' | '？' // langspec:allow 行末刊名排除符，体例记号
                )
            })
        {
            break;
        }
        let Some(year_end) = bare_year_at(text, prefix) else {
            continue;
        };
        let cursor = skip_ws(text, year_end);
        let mut ends = year_suffix_candidates(text.get(cursor..).unwrap_or(&[]))
            .into_iter()
            .map(|offset| cursor + offset)
            .collect::<Vec<_>>();
        ends.reverse();
        for end in ends {
            let mut probe = skip_ws(text, end);
            if !matches!(text.get(probe), Some('.') | Some('。')) {
                // langspec:allow 行末句点，体例记号
                continue;
            }
            probe += 1;
            probe += skip_ws(text, probe) - probe;
            if !at_string_end(text, probe) {
                continue;
            }
            let segment = text.get(..probe).unwrap_or(&[]);
            if count_bare_years(segment) != 1 {
                return false;
            }
            return looks_venue_name(text.get(..prefix).unwrap_or(&[]));
        }
    }
    false
}

fn count_bare_years(segment: &[char]) -> usize {
    let mut count = 0usize;
    let mut at = 0usize;
    while at < segment.len() {
        match bare_year_at(segment, at) {
            Some(end) => {
                count += 1;
                at = end;
            }
            None => at += 1,
        }
    }
    count
}

pub(super) fn looks_venue_name(text: &[char]) -> bool {
    text.iter().any(|c| c.is_ascii_alphabetic())
        || VENUE_NAME_HINTS
            .iter()
            .any(|hint| contains_word(text, hint))
}

fn contains_word(text: &[char], word: &str) -> bool {
    let word: Vec<char> = word.chars().collect();
    (0..text.len().saturating_sub(word.len() - 1))
        .any(|at| text.get(at..).unwrap_or(&[]).starts_with(&word))
}
