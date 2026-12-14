//! 注记守卫：混排组的表外词夹用、括注重复与剥除、拉丁串夹用的语境判据，
//! 从冗长正则改写来的纯函数（对照关系登记在各规则的迁移记录里）；字符集
//! 以常量收口，与被替代的原式逐字对应。判据与（中文出版规范）的夹用条款
//! 对读。不写日志、不读时钟、不取随机数，纯函数。

use super::named::{GuardFn, GuardId};

fn is_han(ch: char) -> bool {
    ('\u{4E00}'..='\u{9FFF}').contains(&ch)
}

pub fn term_annotate_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let (start, end) = (input.span.start(), input.span.end());
    let before = char_before(chars, start, 0);
    let after = char_after(chars, end, 0);
    let han_before = before.is_some_and(is_han)
        || (start >= 2
            && chars.get(start - 2).copied().is_some_and(is_han)
            && matches!(
                chars.get(start - 1),
                Some(' ') | Some('\t') | Some('\u{3000}')
            ));
    let han_after = after.is_some_and(is_han)
        || (matches!(after, Some(' ') | Some('\u{3000}'))
            && char_after(chars, end, 1).is_some_and(is_han));
    if !han_before && !han_after {
        return false;
    }
    let blocked_before = matches!(
        before,
        Some('（') | Some('“') | Some('”') | Some('「') | Some('」') | Some('『') | Some('』')
    ) || (start >= 2
        && chars.get(start - 2) == Some(&'（')
        && matches!(chars.get(start - 1), Some(' ') | Some('\u{3000}')))
        || before.is_some_and(|ch| ch.is_ascii_alphanumeric());
    if blocked_before && han_before {
        return false;
    }
    let after = char_after(chars, end, 0);
    if after.is_some_and(|ch| ch.is_ascii_alphanumeric()) {
        return false;
    }
    if matches!(
        after,
        Some('）') | Some(')') | Some('”') | Some('」') | Some('』')
    ) {
        return false;
    }
    if !han_before {
        return han_after;
    }
    let _ = han_after;
    true
}

pub fn paren_dup_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let (start, end) = (input.span.start(), input.span.end());
    let body = chars.get(start + 1..end.saturating_sub(1)).unwrap_or(&[]);
    if !body.first().is_some_and(|ch| ch.is_ascii_alphabetic()) {
        return false;
    }
    let Some(space) = body.iter().rposition(|ch| *ch == ' ') else {
        return false;
    };
    let dup = body.get(space + 1..).unwrap_or(&[]);
    if dup.is_empty() || !dup.iter().copied().all(is_han) {
        return false;
    }
    let mut run = 0usize;
    while run < 8 && start > run && chars.get(start - run - 1).copied().is_some_and(is_han) {
        run += 1;
    }
    (1..=run.min(8)).any(|keep| {
        keep <= dup.len() && dup.get(dup.len() - keep..) == chars.get(start - keep..start)
    })
}

fn char_before(chars: &[char], start: usize, offset: usize) -> Option<char> {
    start
        .checked_sub(offset + 1)
        .and_then(|index| chars.get(index))
        .copied()
}

fn char_after(chars: &[char], end: usize, offset: usize) -> Option<char> {
    chars.get(end + offset).copied()
}

const STRIP_STOP: [char; 24] = [
    '了', '的', '是', '着', '有', '在', '过', '和', '与', '或', '及', '给', '让', '从', '到', '被',
    '等', '如', '即', '吧', '吗', '呢', '啊', '呀',
];

pub fn paren_strip_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let slice = chars
        .get(input.span.start()..input.span.end())
        .unwrap_or(&[]);
    let Some(paren) = slice.iter().position(|ch| *ch == '（') else {
        return false;
    };
    if paren == 0 {
        return true;
    }
    !slice
        .get(paren - 1)
        .is_some_and(|ch| STRIP_STOP.contains(ch))
}

pub fn latin_stray_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let start = input.span.start();
    let before = char_before(chars, start, 0);
    if before.is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '/' || ch == '·') {
        return false;
    }
    !(start >= 2
        && chars.get(start - 2).is_some_and(|ch| ch.is_ascii_digit())
        && chars.get(start - 1) == Some(&' '))
}

#[allow(
    clippy::expect_used,
    reason = "名册条目的守卫号是本文件常量字面量，解析不可能失败"
)]
pub fn entries() -> Vec<(GuardId, GuardFn)> {
    vec![
        (
            GuardId::parse("latin-stray-gate").expect("built-in id must parse"),
            latin_stray_gate as GuardFn,
        ),
        (
            GuardId::parse("paren-dup-gate").expect("built-in id must parse"),
            paren_dup_gate as GuardFn,
        ),
        (
            GuardId::parse("paren-strip-gate").expect("built-in id must parse"),
            paren_strip_gate as GuardFn,
        ),
        (
            GuardId::parse("term-annotate-gate").expect("built-in id must parse"),
            term_annotate_gate as GuardFn,
        ),
    ]
}
