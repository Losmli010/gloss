//! 不是字符判定事实，各常量行带放行注记（langspec:allow）。

pub(super) const KNOWN_TYPE_CODES: &[&str] = &[
    "M", "J", "D", "C", "S", "P", "N", "R", "A", "Z", "EB", "DB", "CP", "CM", "DS", "G",
    "PP", // langspec:allow 文献结构判据常量
]; // langspec:allow 类型基码表，文献结构判据常量

pub(super) fn starts_with_str(body: &[char], pattern: &str) -> bool {
    let mut iter = pattern.chars();
    for c in body {
        match iter.next() {
            Some(expected) if expected == *c => {}
            Some(_) => return false,
            None => break,
        }
    }
    iter.next().is_none()
}

pub(super) fn spaced_starts_with(body: &[char], word: &str) -> Option<usize> {
    let mut cursor = 0usize;
    for (index, expected) in word.chars().enumerate() {
        if index > 0 {
            while body.get(cursor).is_some_and(|c| c.is_whitespace()) {
                cursor += 1;
            }
        }
        if body.get(cursor) != Some(&expected) {
            return None;
        }
        cursor += 1;
    }
    Some(cursor)
}

pub(super) fn url_span(chars: &[char], at: usize) -> Option<usize> {
    let mut end = None;
    for scheme in ["https://", "http://", "ftp://", "www."] {
        if starts_with_str(chars.get(at..).unwrap_or(&[]), scheme) {
            end = Some(at + scheme.chars().count());
            break;
        }
    }
    let mut end = end?;
    while let Some(&c) = chars.get(end) {
        if c.is_whitespace()
            || matches!(
                c,
                '，' | '。' | '；' | '、' | '）' | '》' | ']' | '】' // langspec:allow 路径终止符，体例记号
            )
        {
            break;
        }
        end += 1;
    }
    Some(end)
}

pub(super) fn search_url(chars: &[char], from: usize) -> Option<(usize, usize)> {
    (from..chars.len()).find_map(|at| url_span(chars, at).map(|end| (at, end)))
}

pub(super) fn contains_url(chars: &[char]) -> bool {
    search_url(chars, 0).is_some()
}

pub(super) fn search_type_marker(
    chars: &[char],
    from: usize,
    to: usize,
) -> Option<(usize, usize, String)> {
    let mut at = from;
    let to = to.min(chars.len());
    while at < to {
        if matches!(chars.get(at), Some('[' | '［')) {
            // langspec:allow 类型标识开括号，体例记号
            if let Some((end, code)) = type_marker_at(chars, at, to) {
                return Some((at, end, code.to_uppercase()));
            }
        }
        at += 1;
    }
    None
}

fn type_marker_at(chars: &[char], at: usize, to: usize) -> Option<(usize, String)> {
    let mut cursor = at + 1;
    cursor += skip_ranged(chars, cursor, to) - cursor;
    let mut code = String::new();
    if take_letters(chars, &mut cursor, &mut code, 3) == 0 {
        return None;
    }
    let mut probe = cursor;
    probe += skip_ranged(chars, probe, to) - probe;
    if matches!(chars.get(probe), Some('/') | Some('／')) {
        // langspec:allow 载体分隔号，体例记号
        let mut carrier = probe + 1;
        carrier += skip_ranged(chars, carrier, to) - carrier;
        let mut code_with_carrier = code.clone();
        code_with_carrier.push('/');
        if take_letters(chars, &mut carrier, &mut code_with_carrier, 2) == 2 {
            code = code_with_carrier;
            cursor = carrier;
        }
    }
    cursor += skip_ranged(chars, cursor, to) - cursor;
    if matches!(chars.get(cursor), Some(']') | Some('］')) {
        // langspec:allow 类型标识闭括号，体例记号
        Some((cursor + 1, code))
    } else {
        None
    }
}

fn skip_ranged(chars: &[char], from: usize, to: usize) -> usize {
    let mut at = from;
    while at < to && chars.get(at).is_some_and(|c| c.is_whitespace()) {
        at += 1;
    }
    at
}

fn take_letters(chars: &[char], cursor: &mut usize, code: &mut String, cap: usize) -> usize {
    let mut count = 0usize;
    while count < cap
        && chars
            .get(*cursor)
            .is_some_and(|c| c.is_ascii_alphabetic() || is_fullwidth_letter(*c))
    {
        let Some(&c) = chars.get(*cursor) else {
            break;
        };
        code.push(to_ascii_letter(c));
        *cursor += 1;
        count += 1;
    }
    count
}

pub(super) fn is_fullwidth_letter(c: char) -> bool {
    matches!(c, 'Ａ'..='Ｚ' | 'ａ'..='ｚ') // langspec:allow 全角字母，载体码字形
}

fn to_ascii_letter(c: char) -> char {
    if is_fullwidth_letter(c) {
        ((c as u32 - 0xFEE0) as u8) as char
    } else {
        c
    }
}

pub(super) fn known_base(code: &str) -> Option<&'static str> {
    let folded = code.trim().to_uppercase();
    let base = folded.split('/').next().unwrap_or("");
    KNOWN_TYPE_CODES
        .iter()
        .find(|known| **known == base)
        .copied()
}

pub(super) fn contains_type_marker(chars: &[char]) -> bool {
    search_type_marker(chars, 0, chars.len()).is_some()
}

fn year_at(chars: &[char], at: usize) -> Option<usize> {
    let ok = match chars.get(at) {
        Some('1') => matches!(chars.get(at + 1), Some('8' | '9')),
        Some('2') => matches!(chars.get(at + 1), Some('0' | '1')),
        _ => false,
    } && chars.get(at + 2).is_some_and(|c| c.is_ascii_digit())
        && chars.get(at + 3).is_some_and(|c| c.is_ascii_digit())
        && !chars
            .get(at.wrapping_sub(1))
            .is_some_and(|c| c.is_ascii_digit())
        && !chars.get(at + 4).is_some_and(|c| c.is_ascii_digit());
    ok.then_some(at + 4)
}

pub(super) fn search_year(chars: &[char], from: usize) -> Option<(usize, usize)> {
    (from..chars.len()).find_map(|at| year_at(chars, at).map(|end| (at, end)))
}

pub(super) fn contains_year(chars: &[char]) -> bool {
    search_year(chars, 0).is_some()
}

pub(super) fn bare_year_at(chars: &[char], at: usize) -> Option<usize> {
    let ok = match chars.get(at) {
        Some('1') => matches!(chars.get(at + 1), Some('8' | '9')),
        Some('2') => matches!(chars.get(at + 1), Some('0' | '1')),
        _ => false,
    } && chars.get(at + 2).is_some_and(|c| c.is_ascii_digit())
        && chars.get(at + 3).is_some_and(|c| c.is_ascii_digit());
    ok.then_some(at + 4)
}

pub(super) fn year_end_ok(chars: &[char], pos: usize) -> bool {
    let mut candidates = vec![pos];
    let mut cursor = skip_ws(chars, pos);
    if chars.get(cursor) == Some(&'年') {
        // langspec:allow 年份后缀字，体例记号
        cursor += 1;
        if chars.get(cursor) == Some(&'版') {
            // langspec:allow 年份版字，体例记号
            cursor += 1;
        }
        candidates.push(cursor);
    }
    candidates.iter().any(|start| {
        let after = skip_ws(chars, *start);
        at_string_end(chars, after) || separator_or_end(chars, after)
    })
}

pub(super) fn search_year_year_end(chars: &[char], from: usize) -> Option<(usize, usize)> {
    (from..chars.len()).find_map(|at| {
        bare_year_at(chars, at)
            .filter(|end| year_end_ok(chars, *end))
            .map(|end| (at, end))
    })
}

pub(super) fn contains_bare_year(chars: &[char]) -> bool {
    (0..chars.len()).any(|at| bare_year_at(chars, at).is_some())
}

pub(super) fn year_suffix_len(chars: &[char], from: usize) -> usize {
    let mut at = skip_ws(chars, from);
    if chars.get(at) != Some(&'年') {
        return 0;
    }
    at += 1;
    if chars.get(at) == Some(&'版') {
        at += 1;
    }
    at - from
}

pub(super) fn is_boundary_ws(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n' | '\u{3000}') // langspec:allow 字段边界空白，排版记号
}

pub(super) fn skip_ws(chars: &[char], from: usize) -> usize {
    let mut at = from;
    while chars.get(at).is_some_and(|c| c.is_whitespace()) {
        at += 1;
    }
    at
}

pub(super) fn at_string_end(chars: &[char], pos: usize) -> bool {
    pos == chars.len() || (pos + 1 == chars.len() && chars.get(pos) == Some(&'\n'))
}

pub(super) fn separator_or_end(chars: &[char], pos: usize) -> bool {
    matches!(
        chars.get(pos),
        Some(',')
            | Some('，') // langspec:allow 文献结构判据记号，体例记号
            | Some(';')
            | Some('；') // langspec:allow 文献结构判据记号，体例记号
            | Some('.')
            | Some('。') // langspec:allow 文献结构判据记号，体例记号
            | Some(':')
            | Some('：') // langspec:allow 字段分隔符组，体例记号
    ) || at_string_end(chars, skip_ws(chars, pos))
}

pub(super) fn is_han(c: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&c)
}

pub(super) fn strip_span(text: &[char]) -> &[char] {
    let head = text
        .iter()
        .position(|c| !c.is_whitespace())
        .unwrap_or(text.len());
    let tail = text
        .get(head..)
        .unwrap_or(&[])
        .iter()
        .rposition(|c| !c.is_whitespace())
        .map_or(head, |at| head + at + 1);
    text.get(head..tail).unwrap_or(&[])
}
