//! 文本守卫：括号空隙、标点混排、时刻语境、概数歧义与连接号异形五具判据，
//! 从冗长正则改写来的纯函数（对照关系登记在各规则的迁移记录里）。字符集
//! 与词表以常量收口，与被替代的原式逐字对应；不写日志、不读时钟、不取
//! 随机数。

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
    let open = before == Some('（'); // langspec:allow 守卫判据机制常量
    let close = after == Some('）');
    let han_open = before.is_some_and(is_han) && after == Some('（');
    let close_han = before == Some('）') && after.is_some_and(is_han);
    open || close || han_open || close_han
}

const MIX_STOP: [char; 8] = ['。', '、', '；', '：', '？', '！', '…', '，']; // langspec:allow 守卫判据机制常量

pub fn mixed_run_context(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let (start, end) = (input.span.start(), input.span.end());
    let here = chars.get(start).copied();
    let before = char_before(chars, start, 0);
    let before2 = char_before(chars, start, 1);
    let after = char_after(chars, end, 0);
    let after2 = char_after(chars, end, 1);
    let is_in = |ch: Option<char>, set: &[char]| ch.is_some_and(|c| set.contains(&c));
    let exclam_before = before.is_some_and(|ch| matches!(ch, '！' | '？')); // langspec:allow 守卫判据机制常量
    let period_before = before == Some('。');
    let run_before_exclam = is_in(before2, &MIX_STOP) && exclam_before;
    let run_before_period = is_in(before2, &MIX_STOP) && period_before;
    let b1_punct: [char; 5] = ['，', '、', '；', '：', '。']; // langspec:allow 守卫判据机制常量
    let b2_punct: [char; 4] = ['，', '、', '；', '：'];
    let b1 =
        exclam_before && !run_before_exclam && is_in(here, &b1_punct) && !is_in(after, &MIX_STOP);
    let b2 =
        period_before && !run_before_period && is_in(here, &b2_punct) && !is_in(after, &MIX_STOP);
    let b3 = !is_in(before, &MIX_STOP)
        && is_in(here, &b2_punct)
        && after.is_some_and(|ch| matches!(ch, '。' | '？' | '！')) // langspec:allow 守卫判据机制常量
        && (after2.is_none() || !is_in(after2, &MIX_STOP));
    let b4 = !is_in(before, &MIX_STOP)
        && here == Some('。') // langspec:allow 守卫判据机制常量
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

pub fn geo_range_suffix(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let (start, end) = (input.span.start(), input.span.end());
    let Some(separator) = (start..end)
        .find(|at| matches!(chars.get(*at), Some('-' | '－' | '–'))) // langspec:allow 守卫判据机制常量
        .map(|at| at + 1)
    else {
        return true;
    };
    !(separator..=end).any(|at| text_starts_with_any(chars, at, &GEO_TERRAIN))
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
    '了', '的', // langspec:allow 守卫判据机制常量
    '是', '着', '们', '吧', '吗', '呢', '啊', '呀', '哦', '说', '问', '答',
];

pub fn hanzi_name_dot_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    match char_before(chars, input.span.end(), 1) {
        Some(ch) => !NAME_DOT_STOP.contains(&ch),
        None => true,
    }
}

const APPROX_CLASSIFIERS: [char; 68] = [
    '个', // langspec:allow 守卫判据机制常量
    '人', '次', '件', '条', '位', '名', '台', '张', '只', '页', '句', '段', '步', '声', '杯', '批',
    '份', '项', '棵', '颗', '粒', '块', '册', '匹', '头', '间', '辆', '架', '艘', '道', '处', '套',
    '场', '回', '遍', '番', '双', '群', '滴', '封', '篇', '幅', '幕', '桶', '罐', '瓶', '壶', '包',
    '袋', '盒', '箱', '盏', '座', '捆', '束', '串', '对', '堆', '轮', '倍', '趟', '招', '桩', '秒',
    '百', '千', '万',
];

const APPROX_BANNED: [&str; 5] = ["产业", "次产业", "号线", "线城市", "线城市群"];

const APPROX_SUFFIX_CLASSIFIERS: [char; 84] = [
    '个', // langspec:allow 守卫判据机制常量
    '人', '次', '件', '条', '位', '名', '台', '张', '只', '页', '句', '段', '步', '声', '杯', '批',
    '份', '项', '棵', '颗', '粒', '块', '册', '匹', '头', '间', '辆', '架', '艘', '道', '处', '套',
    '场', '回', '遍', '番', '双', '群', '滴', '封', '篇', '幅', '幕', '桶', '罐', '瓶', '壶', '包',
    '袋', '盒', '箱', '盏', '座', '捆', '束', '串', '对', '堆', '轮', '倍', '趟', '招', '桩', '秒',
    '百', '千', '万', '亿', '吨', '克', '斤', '米', '升', '度', '元', '角', '分', '年', '月', '日',
    '天', '时', '小',
];

pub fn approx_suffix_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let slice = chars
        .get(input.span.start()..input.span.end())
        .unwrap_or(&[]);
    let mut digits = slice.iter().take_while(|ch| ch.is_ascii_digit()).count();
    if slice.get(digits).copied() != Some('多') || slice.get(digits + 1).copied() != Some('余') {
        return false;
    }
    digits += 2;
    if digits < slice.len() {
        return true;
    }
    chars
        .get(input.span.end())
        .is_some_and(|ch| APPROX_SUFFIX_CLASSIFIERS.contains(ch))
}

pub fn approx_amb_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let (start, end) = (input.span.start(), input.span.end());
    match end - start {
        3 => chars
            .get(end)
            .is_some_and(|ch| APPROX_CLASSIFIERS.contains(ch)),
        4 => !text_starts_with_any(chars, end - 1, &APPROX_BANNED),
        _ => false,
    }
}

const FOREIGN_STOP_BEFORE: [char; 15] = [
    '了', '的', // langspec:allow 守卫判据机制常量
    '是', '着', '们', '吧', '吗', '呢', '啊', '呀', '哦', '说', '道', '问', '答',
];

const FOREIGN_STOP_AFTER: [char; 44] = [
    '的', // langspec:allow 守卫判据机制常量
    '是', '在', '就', '也', '都', '还', '才', '便', '很', '下', '上', '后', '前', '再', '另', '其',
    '此', '该', '各', '每', '某', '最', '更', '并', '而', '且', '或', '及', '与', '和', '向', '从',
    '将', '把', '被', '以', '为', '之', '了', '呢', '吧', '吗', '啊',
];

pub fn foreign_name_period_gate(input: &super::named::GuardInput<'_>) -> bool {
    let slice = input
        .chars
        .get(input.span.start()..input.span.end())
        .unwrap_or(&[]);
    let Some(dot) = slice.iter().position(|ch| *ch == '.') else {
        return false;
    };
    if dot > 0
        && slice
            .get(dot - 1)
            .is_some_and(|ch| FOREIGN_STOP_BEFORE.contains(ch))
    {
        return false;
    }
    !slice
        .get(dot + 1)
        .is_some_and(|ch| FOREIGN_STOP_AFTER.contains(ch))
}

pub fn time_form_gate(input: &super::named::GuardInput<'_>) -> bool {
    let slice = input
        .chars
        .get(input.span.start()..input.span.end())
        .unwrap_or(&[]);
    !is_time_form(slice)
}

fn is_time_form(slice: &[char]) -> bool {
    let hour = |at: usize, len: usize| match slice.get(at..at + len) {
        Some([head, tail]) if len == 2 => {
            (matches!(head, '0' | '1') && tail.is_ascii_digit())
                || (*head == '2' && matches!(tail, '0'..='4'))
        }
        Some([only]) if len == 1 => only.is_ascii_digit(),
        _ => false,
    };
    for len in [1usize, 2] {
        if !hour(0, len) {
            continue;
        }
        let mut at = len;
        while matches!(slice.get(at), Some(' ')) {
            at += 1;
        }
        if slice.get(at) != Some(&':') {
            continue;
        }
        at += 1;
        while matches!(slice.get(at), Some(' ')) {
            at += 1;
        }
        let minute = matches!(slice.get(at), Some(first) if matches!(first, '0'..='5'))
            && slice.get(at + 1).is_some_and(|ch| ch.is_ascii_digit());
        if !minute {
            continue;
        }
        at += 2;
        let boundary = !matches!(
            slice.get(at),
            Some(ch) if ch.is_ascii_digit() || matches!(ch, ':' | '.')
        );
        if boundary {
            return true;
        }
    }
    false
}

const MIX_CLASSES: [char; 6] = ['~', '～', '—', '－', '–', '-']; // langspec:allow 守卫判据机制常量

pub fn range_symbol_mix_gate(input: &super::named::GuardInput<'_>) -> bool {
    let slice = input
        .chars
        .get(input.span.start()..input.span.end())
        .unwrap_or(&[]);
    let mut separators = slice.iter().copied().filter(|ch| MIX_CLASSES.contains(ch));
    let Some(first) = separators.next() else {
        return false;
    };
    let Some(second) = separators.next() else {
        return false;
    };
    if separators.next().is_some() {
        return false;
    }
    first != second
}

const GRADE_CHARS: [char; 3] = ['级', '档', '类'];

pub fn statement_question_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let (start, end) = (input.span.start(), input.span.end());
    if chars.get(start) != Some(&'请') {
        return true;
    }
    let han = |ch: char| ('\u{4E00}'..='\u{9FFF}').contains(&ch);
    if start > 0 && chars.get(start - 1).is_some_and(|ch| han(*ch)) {
        return false;
    }
    let mut at = end;
    while matches!(chars.get(at), Some(' ') | Some('\t')) {
        at += 1;
    }
    let tail = chars.get(at..).unwrap_or(&[]);
    !starts_with_any_str(tail, &["还是", "或是", "或者"]) // langspec:allow 守卫判据机制常量
}

fn starts_with_any_str(tail: &[char], words: &[&str]) -> bool {
    words.iter().any(|word| {
        word.chars()
            .enumerate()
            .all(|(at, expected)| tail.get(at) == Some(&expected))
    })
}

pub fn unit_a_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let end = input.span.end();
    if char_before(chars, end, 0) != Some('A') {
        return true;
    }
    if char_after(chars, end, 0).is_some_and(|ch| GRADE_CHARS.contains(&ch)) {
        return false;
    }
    if !matches!(char_after(chars, end, 0), Some('、') | Some('，')) {
        // langspec:allow 守卫判据机制常量
        return true;
    }
    let mut at = end + 1;
    let mut digits = 0usize;
    while char_after(chars, at, 0).is_some_and(|ch| ch.is_ascii_digit()) {
        at += 1;
        digits += 1;
    }
    if digits == 0 {
        return true;
    }
    if char_after(chars, at, 0) == Some('A')
        && char_after(chars, at + 1, 0).is_some_and(|ch| GRADE_CHARS.contains(&ch))
    {
        return false;
    }
    true
}

pub fn month_day_name_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let (start, end) = (input.span.start(), input.span.end());
    let mut at = start;
    while at < end && chars.get(at).is_some_and(|ch| ch.is_ascii_digit()) {
        at += 1;
    }
    if chars.get(at) != Some(&'.') {
        return true;
    }
    at += 1;
    while at < end && chars.get(at).is_some_and(|ch| ch.is_ascii_digit()) {
        at += 1;
    }
    !matches!(
        (chars.get(at), chars.get(at + 1)),
        (Some('工'), Some('日')) | (Some('生'), Some('日'))
    )
}

pub fn prefix_case_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let (start, end) = (input.span.start(), input.span.end());
    let digit_before = matches!(char_before(chars, start, 0), Some(ch) if ch.is_ascii_digit())
        || (matches!(char_before(chars, start, 1), Some(ch) if ch.is_ascii_digit())
            && matches!(char_before(chars, start, 0), Some(' ') | Some('\u{3000}')));
    let after_letter = char_after(chars, end, 0).is_some_and(|ch| ch.is_ascii_alphabetic());
    digit_before && !after_letter
}

pub fn ellipsis_lone_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let (start, end) = (input.span.start(), input.span.end());
    if end - start > 1 {
        return true;
    }
    let neighbor_blocked =
        char_before(chars, start, 0).is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '…');
    // langspec:allow 守卫判据机制常量
    let after_blocked = char_after(chars, end, 0) == Some('…');
    !neighbor_blocked && !after_blocked
}

pub fn unit_symbol_tail_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let tail = char_before(chars, input.span.end(), 0);
    match tail {
        Some(ch) if ch.is_ascii_alphabetic() => {
            !char_after(chars, input.span.end(), 0).is_some_and(|c| c.is_ascii_alphabetic())
        }
        _ => true,
    }
}

#[allow(
    clippy::expect_used,
    reason = "名册条目的守卫号是本文件常量字面量，解析不可能失败"
)]
pub fn entries() -> Vec<(GuardId, GuardFn)> {
    const ROSTER: [(&str, GuardFn); 17] = [
        ("amount-scale-gate", amount_scale_gate as GuardFn),
        ("approx-amb-gate", approx_amb_gate as GuardFn),
        ("approx-suffix-gate", approx_suffix_gate as GuardFn),
        ("bracket-space-side", bracket_space_side as GuardFn),
        ("ellipsis-lone-gate", ellipsis_lone_gate as GuardFn),
        (
            "foreign-name-period-gate",
            foreign_name_period_gate as GuardFn,
        ),
        ("geo-range-suffix", geo_range_suffix as GuardFn),
        ("hanzi-name-dot-gate", hanzi_name_dot_gate as GuardFn),
        ("mixed-run-context", mixed_run_context as GuardFn),
        ("month-day-name-gate", month_day_name_gate as GuardFn),
        ("prefix-case-gate", prefix_case_gate as GuardFn),
        ("range-symbol-mix-gate", range_symbol_mix_gate as GuardFn),
        (
            "statement-question-gate",
            statement_question_gate as GuardFn,
        ),
        ("time-dot-context", time_dot_context as GuardFn),
        ("time-form-gate", time_form_gate as GuardFn),
        ("unit-symbol-tail-gate", unit_symbol_tail_gate as GuardFn),
        ("unit-a-gate", unit_a_gate as GuardFn),
    ];
    ROSTER
        .iter()
        .map(|(name, func)| (GuardId::parse(name).expect("built-in id must parse"), *func))
        .collect()
}
