//! 著录尾部字段的区间扫描：标准编号、专利申请号、电子文献日期、行末裸
//! 日期、卷期三形、页码两形与版次，另带类型推断用的词面与形态。判据随
//! 原引擎（plumb）判式逐字迁移，见记录文件；判据字符面是文献结构记号，
//! 不是字符判定事实，各常量行带放行注记（langspec:allow）。

use super::marks::bare_year_at;
use super::marks::skip_ws;
use super::marks::starts_with_str;
use super::publish::{date_part, digits_run};

pub(super) struct PagesTail {
    pub field: (usize, usize),
    pub whole: (usize, usize),
}

pub(super) fn search_standard_no(chars: &[char], from: usize, to: usize) -> Option<(usize, usize)> {
    const BASES: &[&str] = &["GB", "ISO", "IEC", "JGJ", "CJJ", "CY", "GF", "DB", "QB"]; // langspec:allow 标准基码表，文献结构判据常量
    let to = to.min(chars.len());
    for at in from..to {
        for base in BASES {
            if !starts_with_str(chars.get(at..to).unwrap_or(&[]), base) {
                continue;
            }
            let mut cursor = at + base.chars().count();
            if starts_with_str(chars.get(cursor..to).unwrap_or(&[]), "/T") {
                // langspec:allow 推荐性代号，体例记号
                cursor += 2;
            }
            cursor = skip_ws(chars, cursor);
            let digits = digits_run(chars, cursor, usize::MAX);
            if digits > 0 {
                return Some((at, cursor + digits));
            }
        }
    }
    None
}

pub(super) fn search_patent_no(chars: &[char], from: usize, to: usize) -> Option<(usize, usize)> {
    const REGIONS: &[&str] = &["CN", "US", "EP", "JP", "WO", "KR", "GB", "FR", "DE"]; // langspec:allow 专利地区码表，文献结构判据常量
    let to = to.min(chars.len());
    for at in from..to {
        if at > 0 && chars.get(at - 1).is_some_and(|c| c.is_ascii_alphabetic()) {
            continue;
        }
        for region in REGIONS {
            if !starts_with_str(chars.get(at..to).unwrap_or(&[]), region) {
                continue;
            }
            let mut cursor = skip_ws(chars, at + region.chars().count());
            if chars.get(cursor).is_some_and(|c| c.is_ascii_alphabetic()) {
                cursor += 1;
                cursor = skip_ws(chars, cursor);
            }
            let run = digits_run(chars, cursor, 10);
            if run >= 6 {
                let end = cursor + run;
                let mut probe = skip_ws(chars, end);
                if chars.get(probe).is_some_and(|c| c.is_ascii_alphabetic()) {
                    probe += 1;
                    if chars.get(probe).is_some_and(|c| c.is_ascii_digit()) {
                        probe += 1;
                    }
                    return Some((at, probe));
                }
                return Some((at, end));
            }
        }
    }
    None
}

pub(super) fn search_bracket_date(chars: &[char], from: usize) -> Option<(usize, usize)> {
    bracketed_date(chars, from, ['[', '［'], [']', '］'])
}

pub(super) fn search_paren_date(chars: &[char], from: usize) -> Option<(usize, usize)> {
    bracketed_date(chars, from, ['(', '（'], [')', '）']) // langspec:allow 文献结构判据记号，体例记号
}

fn bracketed_date(
    chars: &[char],
    from: usize,
    opens: [char; 2],
    closes: [char; 2],
) -> Option<(usize, usize)> {
    for at in from..chars.len() {
        if !matches!(chars.get(at), Some(c) if opens.contains(c)) {
            continue;
        }
        let mut cursor = skip_ws(chars, at + 1);
        let year = digits_run(chars, cursor, 4);
        if year != 4 {
            continue;
        }
        cursor += 4;
        if !date_part(chars, &mut cursor) || !date_part(chars, &mut cursor) {
            continue;
        }
        cursor = skip_ws(chars, cursor);
        if matches!(chars.get(cursor), Some(c) if closes.contains(c)) {
            return Some((at, cursor + 1));
        }
    }
    None
}

pub(super) fn search_issue_date_bare(chars: &[char], from: usize) -> Option<(usize, usize)> {
    for at in from..chars.len() {
        if at > 0
            && chars
                .get(at - 1)
                .is_some_and(|c| c.is_ascii_digit() || c.is_ascii_alphabetic())
        {
            continue;
        }
        let Some(year_end) = bare_year_at(chars, at) else {
            continue;
        };
        let mut cursor = year_end;
        if !date_part(chars, &mut cursor) || !date_part(chars, &mut cursor) {
            continue;
        }
        if cursor == chars.len()
            || chars.get(cursor).is_some_and(|c| {
                c.is_whitespace()
                    || matches!(
                        c,
                        '.' | '．' | '。' | ':' | '：' | ',' | '，' // langspec:allow 日期后继符，体例记号
                    )
            })
        {
            return Some((at, cursor));
        }
    }
    None
}

pub(super) fn search_volume_pair(chars: &[char], from: usize) -> Option<(usize, usize)> {
    for at in from..chars.len() {
        if at > 0 && chars.get(at - 1).is_some_and(|c| c.is_ascii_digit()) {
            continue;
        }
        if let Some(end) = volume_pair_at(chars, at) {
            return Some((at, end));
        }
    }
    None
}

fn volume_pair_at(chars: &[char], at: usize) -> Option<usize> {
    let run = digits_run(chars, at, 4);
    for count in (1..=run).rev() {
        let mut cursor = skip_ws(chars, at + count);
        if !matches!(chars.get(cursor), Some('（') | Some('(')) {
            // langspec:allow 卷期开括号，体例记号
            continue;
        }
        cursor = skip_ws(chars, cursor + 1);
        let inner = digits_run(chars, cursor, 4);
        for inner_count in (1..=inner).rev() {
            let probe = skip_ws(chars, cursor + inner_count);
            if matches!(chars.get(probe), Some('）') | Some(')')) {
                // langspec:allow 卷期闭括号，体例记号
                return Some(probe + 1);
            }
        }
    }
    None
}

pub(super) fn search_volume_cn(chars: &[char], from: usize) -> Option<(usize, usize)> {
    for at in from..chars.len() {
        if chars.get(at) != Some(&'第') {
            // langspec:allow 中文卷期第字，体例记号
            continue;
        }
        let mut cursor = skip_ws(chars, at + 1);
        let run = digits_run(chars, cursor, 4);
        for count in (1..=run).rev() {
            cursor = skip_ws(chars, cursor + count);
            if chars.get(cursor) != Some(&'卷') {
                // langspec:allow 中文卷期卷字，体例记号
                continue;
            }
            let volume_end = cursor + 1;
            if let Some(end) = cn_issue_tail(chars, volume_end) {
                return Some((at, end));
            }
            return Some((at, volume_end));
        }
    }
    None
}

fn cn_issue_tail(chars: &[char], from: usize) -> Option<usize> {
    let mut cursor = from;
    while chars
        .get(cursor)
        .is_some_and(|c| matches!(c, '，' | ',') || c.is_whitespace())
    // langspec:allow 文献结构判据记号，体例记号
    {
        cursor += 1;
    }
    if chars.get(cursor) != Some(&'第') {
        // langspec:allow 中文卷期第字，体例记号
        return None;
    }
    let cursor = skip_ws(chars, cursor + 1);
    let run = digits_run(chars, cursor, 4);
    for count in (1..=run).rev() {
        let probe = skip_ws(chars, cursor + count);
        if chars.get(probe) == Some(&'期') {
            // langspec:allow 中文卷期期字，体例记号
            return Some(probe + 1);
        }
    }
    None
}

pub(super) fn search_issue_only(chars: &[char], from: usize) -> Option<(usize, usize)> {
    for at in from..chars.len() {
        if at > 0 && matches!(chars.get(at - 1), Some('(' | '（')) {
            // langspec:allow 期号前括号，体例记号
            continue;
        }
        if !matches!(chars.get(at), Some('(' | '（')) {
            // langspec:allow 期号开括号，体例记号
            continue;
        }
        let cursor = skip_ws(chars, at + 1);
        let run = digits_run(chars, cursor, 4);
        for count in (1..=run).rev() {
            let probe = skip_ws(chars, cursor + count);
            if matches!(chars.get(probe), Some(')') | Some('）')) {
                // langspec:allow 期号闭括号，体例记号
                return Some((at, probe + 1));
            }
        }
    }
    None
}

pub(super) fn search_pages_tail(chars: &[char], from: usize) -> Option<PagesTail> {
    for at in from..chars.len() {
        if !matches!(chars.get(at), Some(':' | '：')) {
            // langspec:allow 页码冒号，体例记号
            continue;
        }
        let cursor = skip_ws(chars, at + 1);
        let field_start = cursor;
        let run = digits_run(chars, cursor, 6);
        if run == 0 {
            continue;
        }
        for count in (1..=run).rev() {
            let probe = cursor + count;
            if let Some(range_end) = page_range_tail(chars, probe)
                && let Some(end) = page_end_tail(chars, range_end)
            {
                return Some(PagesTail {
                    field: (field_start, range_end),
                    whole: (at, end),
                });
            }
            if let Some(end) = page_end_tail(chars, probe) {
                return Some(PagesTail {
                    field: (field_start, probe),
                    whole: (at, end),
                });
            }
        }
        let _ = field_start;
    }
    None
}

fn page_range_tail(chars: &[char], from: usize) -> Option<usize> {
    if !matches!(
        chars.get(from),
        Some('-') | Some('–') | Some('—') | Some('~') | Some('～') // langspec:allow 页码区间号，体例记号
    ) {
        return None;
    }
    let cursor = skip_ws(chars, from + 1);
    let run = digits_run(chars, cursor, 6);
    for count in (1..=run).rev() {
        let end = cursor + count;
        if page_end_tail(chars, end).is_some() {
            return Some(end);
        }
    }
    None
}

fn page_end_tail(chars: &[char], from: usize) -> Option<usize> {
    let mut cursor = skip_ws(chars, from);
    if matches!(chars.get(cursor), Some('.') | Some('。')) {
        // langspec:allow 页码尾句点，体例记号
        cursor += 1;
    }
    cursor = skip_ws(chars, cursor);
    (cursor == chars.len() || (cursor + 1 == chars.len() && chars.get(cursor) == Some(&'\n')))
        .then_some(cursor)
}

pub(super) fn search_pages_any(chars: &[char], from: usize) -> Option<(usize, usize)> {
    let is_digit_or_dash = |c: char| c.is_ascii_digit() || c == '-';
    for at in from..chars.len() {
        if at > 0 && chars.get(at - 1).copied().is_some_and(is_digit_or_dash) {
            continue;
        }
        let run = digits_run(chars, at, 6);
        for count in (1..=run).rev() {
            let mut cursor = skip_ws(chars, at + count);
            if !matches!(
                chars.get(cursor),
                Some('-') | Some('–') | Some('—') | Some('~') | Some('～') // langspec:allow 页码区间号，体例记号
            ) {
                continue;
            }
            cursor = skip_ws(chars, cursor + 1);
            let tail = digits_run(chars, cursor, 6);
            for tail_count in (1..=tail).rev() {
                let end = cursor + tail_count;
                let blocked = chars
                    .get(end)
                    .is_some_and(|c| c.is_ascii_digit() || *c == '-');
                if !blocked {
                    return Some((at, end));
                }
            }
        }
    }
    None
}

pub(super) fn search_edition(chars: &[char], from: usize) -> Option<(usize, usize)> {
    for at in from..chars.len() {
        let mut cursor = at;
        if chars.get(cursor) == Some(&'第') {
            // langspec:allow 版次第字，体例记号
            cursor = skip_ws(chars, cursor + 1);
            let run = digits_run(chars, cursor, 2);
            for count in (1..=run).rev() {
                if let Some(end) = ban_tail(chars, cursor + count) {
                    return Some((at, end));
                }
            }
        }
        let run = digits_run(chars, cursor, 2);
        for count in (1..=run).rev() {
            if let Some(end) = ban_tail(chars, cursor + count) {
                return Some((at, end));
            }
        }
    }
    None
}

fn ban_tail(chars: &[char], from: usize) -> Option<usize> {
    let cursor = skip_ws(chars, from);
    (chars.get(cursor) == Some(&'版')).then_some(cursor + 1) // langspec:allow 版次版字，体例记号
}

pub(super) fn venue_year_plain(chars: &[char]) -> bool {
    for at in 0..chars.len() {
        let mut run = 0usize;
        while run < 40
            && chars.get(at + run).is_some_and(|c| {
                !c.is_whitespace()
                    && !matches!(
                        c,
                        ',' | '，' | ';' | '；' | '.' | '。' | ':' | '：' // langspec:allow 刊名排除符，体例记号
                    )
            })
        {
            run += 1;
        }
        for len in 3..=run {
            let mut cursor = skip_ws(chars, at + len);
            if !matches!(chars.get(cursor), Some(',') | Some('，')) {
                // langspec:allow 刊名逗号，体例记号
                continue;
            }
            cursor = skip_ws(chars, cursor + 1);
            if bare_year_at(chars, cursor).is_some() {
                return true;
            }
        }
    }
    false
}

pub(super) fn contains_any_word(chars: &[char], words: &[&str]) -> bool {
    words.iter().any(|word| {
        let word: Vec<char> = word.chars().collect();
        (0..chars.len().saturating_sub(word.len() - 1))
            .any(|at| chars.get(at..).unwrap_or(&[]).starts_with(&word))
    })
}

pub(super) fn contains_chapter_volume(chars: &[char]) -> bool {
    for at in 0..chars.len() {
        if chars.get(at) != Some(&'第') {
            // langspec:allow 中文卷形第字，体例记号
            continue;
        }
        let mut cursor = skip_ws(chars, at + 1);
        let run = digits_run(chars, cursor, usize::MAX);
        if run == 0 {
            continue;
        }
        cursor = skip_ws(chars, cursor + run);
        if chars.get(cursor) == Some(&'卷') {
            // langspec:allow 中文卷形卷字，体例记号
            return true;
        }
    }
    false
}

pub(super) fn contains_volume_form(chars: &[char]) -> bool {
    (0..chars.len()).any(|at| volume_pair_at(chars, at).is_some())
}
