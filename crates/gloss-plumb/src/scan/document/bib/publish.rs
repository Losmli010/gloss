//! 记号，不是字符判定事实，各常量行带放行注记（langspec:allow）。

use super::marks::{
    at_string_end, bare_year_at, contains_bare_year, is_boundary_ws, is_fullwidth_letter, is_han,
    search_url, separator_or_end, skip_ws, starts_with_str, year_end_ok,
};
use super::venue::{
    fulldate_part, looks_terminal_venue_year, looks_venue_volume, looks_venue_year,
    venue_fulldate_at_start,
};

pub(super) const PUBLICATION_SUFFIXES: &[&str] = &[
    "出版社",   // langspec:allow 文献结构判据常量
    "书局",     // langspec:allow 文献结构判据常量
    "印书馆",   // langspec:allow 文献结构判据常量
    "出版公司", // langspec:allow 文献结构判据常量
    "书店",     // langspec:allow 文献结构判据常量
    "大学",     // langspec:allow 文献结构判据常量
    "学院",     // langspec:allow 文献结构判据常量
    "研究院",   // langspec:allow 文献结构判据常量
    "研究所",   // langspec:allow 文献结构判据常量
    "公司",     // langspec:allow 文献结构判据常量
    "会议录",   // langspec:allow 文献结构判据常量
    "论文集",   // langspec:allow 文献结构判据常量
    "学报",     // langspec:allow 文献结构判据常量
    "期刊",     // langspec:allow 文献结构判据常量
    "杂志",     // langspec:allow 文献结构判据常量
    "会刊",     // langspec:allow 文献结构判据常量
    "年刊",     // langspec:allow 文献结构判据常量
]; // langspec:allow 出版项后缀表，文献结构判据常量

fn place_colon_match_len(text: &[char]) -> Option<usize> {
    let mut len = 0usize;
    while len < 10 && text.get(len).is_some_and(|c| is_han(*c)) {
        len += 1;
    }
    if len < 2 {
        return None;
    }
    let cursor = skip_ws(text, len);
    if matches!(text.get(cursor), Some(':') | Some('：')) {
        // langspec:allow 出版地冒号，体例记号
        Some(cursor + 1)
    } else {
        None
    }
}

fn starts_basic(text: &[char]) -> bool {
    url_at_start(text) || date_at_start(text) || edition_at_start(text)
}

fn url_at_start(text: &[char]) -> bool {
    search_url(text, 0).is_some_and(|(start, _)| start == 0)
}

fn date_at_start(text: &[char]) -> bool {
    if !matches!(
        text.first(),
        Some('[') | Some('［') | Some('(') | Some('（') // langspec:allow 文献结构判据记号，体例记号
    ) {
        // langspec:allow 日期括号起手，体例记号
        return false;
    }
    let mut cursor = 1;
    cursor += skip_ws(text, cursor) - cursor;
    bare_year_at(text, cursor).is_some_and(|end| {
        let mut cursor = end;
        date_part(text, &mut cursor) && date_part(text, &mut cursor)
    })
}

pub(super) fn date_part(text: &[char], cursor: &mut usize) -> bool {
    if !matches!(text.get(*cursor), Some('-') | Some('.') | Some('/')) {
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

pub(super) fn digits_run(text: &[char], from: usize, cap: usize) -> usize {
    let mut count = 0usize;
    while count < cap && text.get(from + count).is_some_and(|c| c.is_ascii_digit()) {
        count += 1;
    }
    count
}

fn edition_at_start(text: &[char]) -> bool {
    let mut cursor = 0usize;
    if text.first() == Some(&'第') {
        // langspec:allow 版次第字，体例记号
        cursor += 1;
        cursor += skip_ws(text, cursor) - cursor;
    }
    let digits = digits_run(text, cursor, 2);
    if digits == 0 {
        return false;
    }
    cursor += digits;
    cursor += skip_ws(text, cursor) - cursor;
    if text.get(cursor) != Some(&'版') {
        return false;
    }
    cursor += 1;
    !text.get(cursor).is_some_and(|c| {
        c.is_ascii_digit() || c.is_ascii_alphabetic() || is_fullwidth_letter(*c) || is_han(*c)
    })
}

fn institution_at_start(text: &[char]) -> bool {
    for len in 0..=40usize {
        if len > text.len() {
            break;
        }
        if len > 0
            && text.get(len - 1).is_some_and(|c| {
                c.is_whitespace()
                    || matches!(
                        c,
                        ',' | '，' | ';' | '；' | '.' | '。' // langspec:allow 前缀排除符，体例记号
                    )
            })
        {
            break;
        }
        for suffix in PUBLICATION_SUFFIXES {
            if starts_with_str(text.get(len..).unwrap_or(&[]), suffix)
                && year_end_ok(text, len + suffix.chars().count())
            {
                return true;
            }
        }
    }
    false
}

fn place_comma_publisher_at_start(text: &[char]) -> bool {
    let mut place_len = 0usize;
    while place_len < 12 && text.get(place_len).is_some_and(|c| is_han(*c)) {
        place_len += 1;
    }
    if place_len < 2 {
        return false;
    }
    let mut cursor = skip_ws(text, place_len);
    if !matches!(text.get(cursor), Some(',') | Some('，')) {
        // langspec:allow 出版项逗号，体例记号
        return false;
    }
    cursor = skip_ws(text, cursor + 1);
    for len in 2..=40usize {
        if cursor + len > text.len() {
            break;
        }
        if text.get(cursor + len - 1).is_some_and(|c| {
            c.is_whitespace()
                || matches!(
                    c,
                    ',' | '，' | ';' | '；' | '.' | '。' | ':' | '：' // langspec:allow 出版项名排除符，体例记号
                )
        }) {
            break;
        }
        for suffix in PUBLICATION_SUFFIXES {
            let suffix_end = cursor + len + suffix.chars().count();
            if !starts_with_str(text.get(cursor + len..).unwrap_or(&[]), suffix) {
                continue;
            }
            let probe = skip_ws(text, suffix_end);
            if matches!(text.get(probe), Some(',') | Some('，')) {
                // langspec:allow 出版项逗号，体例记号
                let after = skip_ws(text, probe + 1);
                if let Some(year_end) = bare_year_at(text, after)
                    && year_end_ok(text, year_end)
                    && separator_or_end(text, year_end)
                {
                    return true;
                }
            }
            if separator_or_end(text, suffix_end) {
                return true;
            }
        }
    }
    false
}

pub(super) fn looks_publication_start(text: &[char], allow_bare_end: bool, strong: bool) -> bool {
    let mut head = 0usize;
    while text.get(head).is_some_and(|c| is_boundary_ws(*c)) {
        head += 1;
    }
    let s = text.get(head..).unwrap_or(&[]);
    if s.is_empty() {
        return false;
    }
    if starts_basic(s)
        || looks_place_colon(s)
        || institution_at_start(s)
        || place_comma_publisher_at_start(s)
        || venue_fulldate_at_start(s)
        || looks_venue_year(s)
        || looks_venue_volume(s)
        || looks_terminal_venue_year(s)
        || issue_date_at_start(s)
    {
        return true;
    }
    if strong {
        return false;
    }
    if bare_year_at(s, 0).is_some_and(|end| year_end_ok(s, end)) {
        return true;
    }
    if !allow_bare_end || !bare_start_fullmatch(s) {
        return false;
    }
    if s.first().is_some_and(|c| c.is_ascii_digit())
        || bare_name_reject_tail(s)
        || contains_bare_year(s)
    {
        return false;
    }
    true
}

pub(super) fn looks_place_colon(text: &[char]) -> bool {
    let Some(colon_end) = place_colon_match_len(text) else {
        return false;
    };
    let mut head = colon_end;
    while text.get(head).is_some_and(|c| is_boundary_ws(*c)) {
        head += 1;
    }
    let rest = text.get(head..).unwrap_or(&[]);
    if rest.is_empty() {
        return false;
    }
    url_at_start(rest)
        || date_at_start(rest)
        || bare_year_at(rest, 0).is_some_and(|end| year_end_ok(rest, end))
        || edition_at_start(rest)
        || institution_at_start(rest)
        || place_comma_publisher_at_start(rest)
        || venue_fulldate_at_start(rest)
        || looks_venue_year(rest)
        || looks_venue_volume(rest)
        || looks_terminal_venue_year(rest)
}

fn bare_start_fullmatch(s: &[char]) -> bool {
    let mut run = 0usize;
    while run < s.len()
        && !matches!(
            s.get(run),
            Some('\n' | ',' | '，' | ';' | '；' | '.' | '。' | ':' | '：') // langspec:allow 裸名排除符，体例记号
        )
    {
        run += 1;
    }
    for len in (3..=run.min(60)).rev() {
        let mut cursor = len;
        cursor += skip_ws(s, cursor) - cursor;
        if matches!(s.get(cursor), Some('.') | Some('。')) {
            // langspec:allow 裸名尾句点，体例记号
            cursor += 1;
        }
        cursor += skip_ws(s, cursor) - cursor;
        if at_string_end(s, cursor) {
            return true;
        }
    }
    false
}

fn bare_name_reject_tail(s: &[char]) -> bool {
    let mut at = 0usize;
    while let Some(pos) = find_from(s, at, '版') {
        // langspec:allow 版次尾字，体例记号
        let mut cursor = pos + 1;
        cursor += skip_ws(s, cursor) - cursor;
        if matches!(s.get(cursor), Some('.') | Some('。')) {
            // langspec:allow 版次尾句点，体例记号
            cursor += 1;
        }
        cursor += skip_ws(s, cursor) - cursor;
        if at_string_end(s, cursor) {
            return true;
        }
        at = pos + 1;
    }
    false
}

fn find_from(s: &[char], from: usize, target: char) -> Option<usize> {
    (from..s.len()).find(|at| s.get(*at) == Some(&target))
}

pub(super) fn issue_date_at_start(s: &[char]) -> bool {
    let Some(year_end) = bare_year_at(s, 0) else {
        return false;
    };
    let mut cursor = year_end;
    if !fulldate_part(s, &mut cursor) || !fulldate_part(s, &mut cursor) {
        return false;
    }
    cursor == s.len()
        || s.get(cursor).is_some_and(|c| {
            c.is_whitespace()
                || matches!(
                    c,
                    '.' | '．' | '。' | ':' | '：' | ',' | '，' // langspec:allow 日期后继符，体例记号
                )
        })
}
