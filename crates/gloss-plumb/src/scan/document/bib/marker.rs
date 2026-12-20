//! 各常量行带放行注记（langspec:allow）。

use super::marks::{bare_year_at, known_base, search_type_marker, strip_span};
use super::publish::{looks_place_colon, looks_publication_start};
use super::recognize::{looks_chinese_author, match_author_start};

pub(super) fn scan_entry_marker(chars: &[char]) -> Option<(usize, usize, usize)> {
    let mut cursor = 0usize;
    while matches!(chars.get(cursor), Some(' ') | Some('\t') | Some('\u{3000}')) {
        cursor += 1;
    }
    let ws = |from: usize| -> usize {
        let mut at = from;
        while chars.get(at).is_some_and(|c| c.is_whitespace()) {
            at += 1;
        }
        at
    };
    let digits = |from: usize, cap: usize| -> Option<usize> {
        let mut at = from;
        let mut count = 0usize;
        while count < cap && chars.get(at).is_some_and(|c| c.is_ascii_digit()) {
            at += 1;
            count += 1;
        }
        (count > 0).then_some(at)
    };
    let bracketed = |opens: [char; 2], closes: [char; 2], cap: usize| -> Option<usize> {
        if !matches!(chars.get(cursor), Some(c) if opens.contains(c)) {
            return None;
        }
        let after_digits = digits(ws(cursor + 1), cap)?;
        let after_ws = ws(after_digits);
        if matches!(chars.get(after_ws), Some(c) if closes.contains(c)) {
            Some(after_ws + 1)
        } else {
            None
        }
    };
    let marker_end = bracketed(['[', '［'], [']', '］'], 6)
        .or_else(|| bracketed(['(', '（'], [')', '）'], 3)) // langspec:allow 文献结构判据记号，体例记号
        .or_else(|| {
            let after_digits = digits(cursor, 3)?;
            let after_ws = ws(after_digits);
            if matches!(
                chars.get(after_ws),
                Some('.') | Some('、') | Some(')') | Some('）') // langspec:allow 裸编号分隔，体例记号
            ) && !chars.get(after_ws + 1).is_some_and(|c| c.is_ascii_digit())
            {
                Some(after_ws + 1)
            } else {
                None
            }
        })?;
    let content_start = ws(marker_end);
    Some((cursor, marker_end, content_start))
}

pub(super) fn extend_standard_year(body: &[char], from: usize, to: usize) -> usize {
    let to = to.min(body.len());
    let cursor = skip_plain_ws(body, from, to);
    if matches!(
        body.get(cursor),
        Some('—') | Some('–') | Some('−') | Some('-') // langspec:allow 标准年份连号，体例记号
    ) {
        let probe = skip_plain_ws(body, cursor + 1, to);
        let run = body
            .get(probe..to)
            .unwrap_or(&[])
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .count();
        if run == 4 {
            return probe + run;
        }
    }
    from
}

fn skip_plain_ws(body: &[char], from: usize, to: usize) -> usize {
    let mut at = from.min(to);
    while at < to && body.get(at).is_some_and(|c| c.is_whitespace()) {
        at += 1;
    }
    at
}

pub(super) fn select_type_marker(body: &[char], start: usize) -> Option<(usize, usize, String)> {
    let mut candidates: Vec<(usize, usize, String)> = Vec::new();
    let mut cursor = start;
    while let Some((at, end, code)) = search_type_marker(body, cursor, body.len()) {
        if is_genuine_type_marker(body, at, end, start) {
            candidates.push((at, end, code));
        }
        cursor = at + 1;
    }
    for (at, end, code) in &candidates {
        let probe = skip_plain_ws(body, *end, body.len());
        if body.get(probe..).unwrap_or(&[]).starts_with(&['/', '/'])
            || body.get(probe..).unwrap_or(&[]).starts_with(&['／', '／'])
        // langspec:allow 析出载体号，体例记号
        {
            // langspec:allow 析出载体号，体例记号
            if known_base(code).is_some() {
                return Some((*at, *end, code.clone()));
            }
        }
    }
    for (at, end, code) in candidates.iter().rev() {
        if known_base(code).is_some() {
            return Some((*at, *end, code.clone()));
        }
    }
    candidates.last().cloned()
}

fn genuine_at_content_start(body: &[char], marker_at: usize, len: usize) -> bool {
    if marker_at >= len {
        return true;
    }
    let rest = body.get(marker_at..).unwrap_or(&[]);
    if let Some(author_end) = match_author_start(rest) {
        let tail = rest.get(author_end.min(rest.len())..).unwrap_or(&[]);
        let tail = skip_leading_boundary(tail);
        return tail.is_empty() || !looks_publication_start(tail, false, false);
    }
    looks_publication_start(rest, true, false)
}

fn is_carrier_separator(body: &[char], at: usize) -> bool {
    body.get(at..).unwrap_or(&[]).starts_with(&['/', '/'])
        || body.get(at..).unwrap_or(&[]).starts_with(&['／', '／']) // langspec:allow 析出载体号，体例记号
}

fn is_genuine_type_marker(body: &[char], at: usize, end: usize, start: usize) -> bool {
    let len = body.len();
    let marker_at = skip_plain_ws(body, end, body.len());
    let saw_newline = body
        .get(end..marker_at)
        .unwrap_or(&[])
        .iter()
        .any(|c| matches!(c, '\n' | '\r'));
    if at == start {
        return genuine_at_content_start(body, marker_at, len);
    }
    if marker_at >= len {
        return true;
    }
    let pre = strip_span(body.get(start..at).unwrap_or(&[]));
    let bare_author_prefix = looks_bare_author_prefix(pre);
    let publication_slot_prefix = looks_publication_slot_prefix(body.get(start..at).unwrap_or(&[]));
    let year_field_order = year_field_order_suffix(pre);
    let Some(&ch) = body.get(marker_at) else {
        return true;
    };
    if matches!(ch, '.' | '．' | '。') {
        // langspec:allow 标识后句点，体例记号
        let after = skip_plain_ws(body, marker_at + 1, body.len());
        if after >= len {
            return true;
        }
        if bare_author_prefix || year_field_order || publication_slot_prefix {
            return true;
        }
        return looks_publication_start(body.get(after..).unwrap_or(&[]), true, false);
    }
    if is_carrier_separator(body, marker_at) {
        return true;
    }
    if matches!(ch, '，' | ',' | '；' | ';' | '：' | ':') {
        // langspec:allow 标识后分段符，体例记号
        let after = skip_plain_ws(body, marker_at + 1, body.len());
        if after >= len {
            return false;
        }
        return looks_publication_start(body.get(after..).unwrap_or(&[]), true, false);
    }
    looks_publication_start(body.get(marker_at..).unwrap_or(&[]), true, !saw_newline)
}

fn looks_bare_author_prefix(text: &[char]) -> bool {
    let s = strip_span(text);
    if s.is_empty() || s.len() > 40 {
        return false;
    }
    if looks_chinese_author(s) {
        return true;
    }
    if !s.iter().all(|c| {
        c.is_ascii_alphabetic() || matches!(c, '.' | '\'' | '’' | '-' | ' ') // langspec:allow 西文著者符，体例记号
    }) {
        return false;
    }
    let words = word_count(s);
    (1..=4).contains(&words)
}

fn looks_publication_slot_prefix(text: &[char]) -> bool {
    let tail_at = text
        .iter()
        .rposition(|c| matches!(c, '.' | '．' | '。')) // langspec:allow 错位切分句点，体例记号
        .map_or(0, |at| at + 1);
    let tail = strip_span(text.get(tail_at..).unwrap_or(&[]));
    !tail.is_empty() && looks_place_colon(tail)
}

fn year_field_order_suffix(pre: &[char]) -> bool {
    for at in 0..pre.len() {
        let anchored = at == 0 || matches!(pre.get(at - 1), Some('.' | '．' | '。')); // langspec:allow 错位句点，体例记号
        if !anchored {
            continue;
        }
        let cursor = skip_plain_ws(pre, at, pre.len());
        let Some(year_end) = bare_year_at(pre, cursor) else {
            continue;
        };
        if skip_plain_ws(pre, year_end, pre.len()) == pre.len() {
            return true;
        }
    }
    false
}

fn skip_leading_boundary(text: &[char]) -> &[char] {
    const BOUNDARY: &[char] = &[' ', '\t', '\r', '\n', '\u{3000}']; // langspec:allow 边界空白组，排版记号
    let head = text
        .iter()
        .position(|c| !BOUNDARY.contains(c))
        .unwrap_or(text.len());
    text.get(head..).unwrap_or(&[])
}

fn word_count(s: &[char]) -> usize {
    s.split(|c| c.is_whitespace())
        .filter(|part| !part.is_empty())
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(raw: &str) -> Vec<char> {
        raw.chars().collect()
    }

    #[test]
    fn entry_marker_reads_bracketed_and_bare_forms_with_content_offset() {
        let bracketed = chars("[1] 王力. 汉语史稿");
        assert_eq!(scan_entry_marker(&bracketed), Some((0, 3, 4)));
        let bare = chars("2、论文题名");
        assert_eq!(scan_entry_marker(&bare), Some((0, 2, 2)));
        let chapter = chars("1.1 章节号不是条目");
        assert_eq!(scan_entry_marker(&chapter), None);
    }

    #[test]
    fn type_marker_selection_rejects_title_brackets_and_prefers_carrier_code() {
        let body = chars("张三. 电子文献题名[EB/OL]. https://example.com/a.");
        let selected = select_type_marker(&body, 4).expect("carrier marker selected");
        assert_eq!(&body[selected.0..selected.1], &chars("[EB/OL]")[..]);
        assert_eq!(selected.2, "EB/OL");
        let title_bracket = chars("张三. 论［AI］时代的教育研究. 2020.");
        assert_eq!(select_type_marker(&title_bracket, 4), None);
    }
}
