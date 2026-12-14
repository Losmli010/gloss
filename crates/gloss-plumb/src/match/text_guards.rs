//! 文本守卫：括号空隙、标点混排与时刻语境三具判据，从冗长正则改写来的
//! 纯函数（对照关系登记在各规则的迁移记录里）。字符集与词表以常量收口，
//! 与被替代的原式逐字对应；不写日志、不读时钟、不取随机数。

use super::named::{GuardFn, GuardId};

fn char_before(chars: &[char], start: usize, offset: usize) -> Option<char> {
    start
        .checked_sub(offset + 1)
        .and_then(|index| chars.get(index))
        .copied()
}

fn char_after(chars: &[char], end: usize, offset: usize) -> Option<char> {
    chars.get(end + offset).copied()
}

pub fn bracket_space_side(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let (start, end) = (input.span.start(), input.span.end());
    let before = char_before(chars, start, 0);
    let after = char_after(chars, end, 0);
    let is_han = |ch: char| ('\u{4E00}'..='\u{9FFF}').contains(&ch);
    let open = before == Some('（');
    let close = after == Some('）');
    let han_open = before.is_some_and(is_han) && after == Some('（');
    let close_han = before == Some('）') && after.is_some_and(is_han);
    open || close || han_open || close_han
}

const MIX_STOP: [char; 8] = ['。', '、', '；', '：', '？', '！', '…', '，'];

pub fn mixed_run_context(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let (start, end) = (input.span.start(), input.span.end());
    let here = chars.get(start).copied();
    let before = char_before(chars, start, 0);
    let before2 = char_before(chars, start, 1);
    let after = char_after(chars, end, 0);
    let after2 = char_after(chars, end, 1);
    let is_in = |ch: Option<char>, set: &[char]| ch.is_some_and(|c| set.contains(&c));
    let exclam_before = before.is_some_and(|ch| matches!(ch, '！' | '？'));
    let period_before = before == Some('。');
    let run_before = is_in(before, &MIX_STOP) && is_in(before2, &['！', '？']);
    let b1_punct: [char; 5] = ['，', '、', '；', '：', '。'];
    let b2_punct: [char; 4] = ['，', '、', '；', '：'];
    let b1 = exclam_before && !run_before && is_in(here, &b1_punct) && !is_in(after, &MIX_STOP);
    let b2 = period_before && !run_before && is_in(here, &b2_punct) && !is_in(after, &MIX_STOP);
    let b3 = !is_in(before, &MIX_STOP)
        && is_in(here, &b2_punct)
        && after.is_some_and(|ch| matches!(ch, '。' | '？' | '！'))
        && (after2.is_none() || !is_in(after2, &MIX_STOP));
    let b4 = !is_in(before, &MIX_STOP)
        && here == Some('。')
        && after.is_some_and(|ch| matches!(ch, '？' | '！'))
        && (after2.is_none() || !is_in(after2, &MIX_STOP));
    b1 || b2 || b3 || b4
}

const TIME_PREFIXES: [&str; 21] = [
    "时间", "时刻", "上午", "下午", "中午", "晚上", "凌晨", "早晨", "清晨", "傍晚", "营业", "开会",
    "开始", "截止", "截至", "下班", "上班", "首播", "开播", "发车", "起飞",
];

const TIME_SUFFIXES: [&str; 29] = [
    "开始", "开会", "开播", "开演", "首播", "上映", "发车", "起飞", "开幕", "闭幕", "散会", "结束",
    "截止", "截至", "关闭", "开门", "关门", "下班", "上班", "之前", "以前", "之后", "以后", "准时",
    "迟到", "集合", "到场", "签到", "打卡",
];

fn text_ends_with_any(chars: &[char], at: usize, words: &[&str]) -> bool {
    words.iter().any(|word| {
        let units: Vec<char> = word.chars().collect();
        at >= units.len() && chars.get(at - units.len()..at) == Some(units.as_slice())
    })
}

fn text_starts_with_any(chars: &[char], at: usize, words: &[&str]) -> bool {
    words.iter().any(|word| {
        let units: Vec<char> = word.chars().collect();
        chars.len() >= at + units.len() && chars.get(at..at + units.len()) == Some(units.as_slice())
    })
}

pub fn time_dot_context(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let start = input.span.start();
    let end = input.span.end();
    if text_ends_with_any(chars, start, &TIME_PREFIXES) {
        return true;
    }
    text_starts_with_any(chars, end, &TIME_SUFFIXES)
}

const GEO_TERRAIN: [&str; 13] = [
    "盆地",
    "平原",
    "高原",
    "山地",
    "山脉",
    "山系",
    "丘陵",
    "走廊",
    "流域",
    "水系",
    "坳陷",
    "成矿带",
    "断裂带",
];

fn text_starts_with_any_at(chars: &[char], at: usize, words: &[&str]) -> bool {
    words.iter().any(|word| {
        let units: Vec<char> = word.chars().collect();
        chars.len() >= at + units.len() && chars.get(at..at + units.len()) == Some(units.as_slice())
    })
}

pub fn geo_range_suffix(input: &super::named::GuardInput<'_>) -> bool {
    !text_starts_with_any_at(input.chars, input.span.end(), &GEO_TERRAIN)
}

pub fn amount_scale_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let slice = chars
        .get(input.span.start()..input.span.end())
        .unwrap_or(&[]);
    let Some(wan) = slice.iter().position(|ch| *ch == '万') else {
        return false;
    };
    let digits: Vec<char> = slice.get(..wan).unwrap_or(&[]).to_vec();
    if digits.len() < 5 {
        return false;
    }
    for head in 1..=(digits.len().saturating_sub(4)) {
        let Some(tail) = digits.get(head..) else {
            continue;
        };
        if tail.len() != 4 {
            continue;
        }
        let zero_run = tail.iter().rev().take_while(|ch| **ch == '0').count();
        if !(2..=3).contains(&zero_run) {
            continue;
        }
        let Some(coefficient) = tail.get(..4 - zero_run) else {
            continue;
        };
        let ok = match coefficient {
            [first] => *first != '0',
            [first, second] => first.is_ascii_digit() && *second != '0',
            _ => false,
        };
        if ok {
            return true;
        }
    }
    false
}

const NAME_DOT_STOP: [char; 14] = [
    '了', '的', '是', '着', '们', '吧', '吗', '呢', '啊', '呀', '哦', '说', '问', '答',
];

pub fn hanzi_name_dot_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    match char_before(chars, input.span.end(), 1) {
        Some(ch) => !NAME_DOT_STOP.contains(&ch),
        None => true,
    }
}

#[allow(
    clippy::expect_used,
    reason = "名册条目的守卫号是本文件常量字面量，解析不可能失败"
)]
pub fn entries() -> Vec<(GuardId, GuardFn)> {
    vec![
        (
            GuardId::parse("amount-scale-gate").expect("built-in id must parse"),
            amount_scale_gate as GuardFn,
        ),
        (
            GuardId::parse("bracket-space-side").expect("built-in id must parse"),
            bracket_space_side as GuardFn,
        ),
        (
            GuardId::parse("hanzi-name-dot-gate").expect("built-in id must parse"),
            hanzi_name_dot_gate as GuardFn,
        ),
        (
            GuardId::parse("geo-range-suffix").expect("built-in id must parse"),
            geo_range_suffix as GuardFn,
        ),
        (
            GuardId::parse("mixed-run-context").expect("built-in id must parse"),
            mixed_run_context as GuardFn,
        ),
        (
            GuardId::parse("time-dot-context").expect("built-in id must parse"),
            time_dot_context as GuardFn,
        ),
    ]
}
