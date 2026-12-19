//! 归一变换：产出模板变量取值前的值域变换，封闭七函数。变换不可用时原样
//! 返回——替换前后相同，候选被运行入口丢弃，规则不至于把正文改坏；形态
//! 异常的输入属于将来放宽模式者的责任，不做第二道文法警。汉字数字双向
//! 转换只认计量读法（零到九千九百九十九），编号用字与亿位以上刻意不收，
//! 超界原样返回。全角变半角只动全角区段（U+FF01 到 U+FF5E）的半角对应
//! 变体，刻意不做兼容分解——区段外的字符（罗马数字、圈号、平方米记号）
//! 不在“全角转半角”的授权范围。不写日志、不读时钟、不取随机数，纯函数。

use super::rule::NormalizeName;

pub fn apply(name: NormalizeName, value: &str) -> String {
    match name {
        NormalizeName::StripLeadingZero => strip_leading_zero(value),
        NormalizeName::StripTrailingZero => strip_trailing_zero(value),
        NormalizeName::ToHalfwidth => to_halfwidth(value),
        NormalizeName::ToChineseNumeral => to_chinese_numeral(value),
        NormalizeName::FromChineseNumeral => from_chinese_numeral(value),
        NormalizeName::CommasToDunhao => commas_to_dunhao(value),
        NormalizeName::CapitalizeFirst => capitalize_first(value),
    }
}

fn strip_leading_zero(value: &str) -> String {
    let stripped = value.trim_start_matches('0');
    if stripped.is_empty() {
        "0".to_owned()
    } else {
        stripped.to_owned()
    }
}

fn strip_trailing_zero(value: &str) -> String {
    let stripped = value.trim_end_matches('0');
    if stripped.is_empty() {
        "0".to_owned()
    } else {
        stripped.to_owned()
    }
}

fn to_halfwidth(value: &str) -> String {
    value
        .chars()
        .map(|ch| match u32::from(ch) {
            code @ 0xFF01..=0xFF5E => char::from_u32(code - 0xFEE0).unwrap_or(ch),
            _ => ch,
        })
        .collect()
}

const DIGITS: [char; 10] = ['零', '一', '二', '三', '四', '五', '六', '七', '八', '九'];

fn digit_value(ch: char) -> Option<u32> {
    if ch == '两' {
        return Some(2);
    }
    DIGITS
        .iter()
        .position(|digit| *digit == ch)
        .map(|v| v as u32)
}

fn digit_char(value: u32) -> char {
    DIGITS.get(value as usize).copied().unwrap_or('零')
}

fn below_100(value: u32) -> String {
    if value < 10 {
        return digit_char(value).to_string();
    }
    let (tens, units) = (value / 10, value % 10);
    let mut out = String::new();
    if tens != 1 {
        out.push(digit_char(tens));
    }
    out.push('十');
    if units > 0 {
        out.push(digit_char(units));
    }
    out
}

pub fn to_chinese_numeral(value: &str) -> String {
    let trimmed = value.trim();
    let Ok(number) = trimmed.parse::<i64>() else {
        return value.to_owned();
    };
    if !(0..=9999).contains(&number) {
        return value.to_owned();
    }
    let number = number as u32;
    if number == 0 {
        return "零".to_owned();
    }
    if number < 100 {
        return below_100(number);
    }
    let (thousands, rest) = (number / 1000, number % 1000);
    let mut out = String::new();
    if thousands > 0 {
        out.push(digit_char(thousands));
        out.push('千');
    }
    if rest > 0 {
        if thousands > 0 && rest < 100 {
            out.push('零');
        }
        let (hundreds, tail) = (rest / 100, rest % 100);
        if hundreds > 0 {
            out.push(digit_char(hundreds));
            out.push('百');
        }
        if tail > 0 {
            if hundreds > 0 && tail < 10 {
                out.push('零');
            }
            if (10..20).contains(&tail) {
                out.push('一');
            }
            out.push_str(&below_100(tail));
        }
    }
    out
}

fn parse_below_100(chars: &[char]) -> Result<u32, ()> {
    let Some(mark) = chars.iter().position(|ch| *ch == '十') else {
        return match chars {
            [] => Ok(0),
            [only] => digit_value(*only).ok_or(()),
            _ => Err(()),
        };
    };
    let left = chars.get(..mark).unwrap_or(&[]);
    let right = chars.get(mark + 1..).unwrap_or(&[]);
    let tens = match left {
        [] => 1u32,
        [only] => digit_value(*only).ok_or(())?,
        _ => return Err(()),
    };
    let units = match right {
        [] => 0u32,
        [only] => digit_value(*only).ok_or(())?,
        _ => return Err(()),
    };
    let banned = |slice: &[char]| {
        slice
            .iter()
            .any(|ch| matches!(*ch, '零' | '两' | '百' | '千'))
    };
    if banned(left) || banned(right) {
        return Err(());
    }
    Ok(tens * 10 + units)
}

fn parse_below_10000(chars: &[char]) -> Result<u32, ()> {
    let mut value = 0u32;
    let mut at = 0usize;
    let head = chars.first().copied();
    let second = chars.get(1).copied();
    if chars.len() >= 2
        && second == Some('千')
        && head != Some('零')
        && let Some(value_head) = head.and_then(digit_value)
    {
        value += value_head * 1000;
        at = 2;
    }
    let at_char = chars.get(at).copied();
    let after_at = chars.get(at + 1).copied();
    if at + 1 < chars.len()
        && after_at == Some('百')
        && at_char != Some('零')
        && let Some(value_head) = at_char.and_then(digit_value)
    {
        value += value_head * 100;
        at += 2;
    }
    let rest = chars.get(at..).unwrap_or(&[]);
    if rest.first() == Some(&'零') {
        if rest.len() == 1 {
            return Err(());
        }
        if rest.get(1) == Some(&'零') {
            return Err(());
        }
        return value
            .checked_add(parse_below_10000(rest.get(1..).unwrap_or(&[]))?)
            .ok_or(());
    }
    if rest.is_empty() {
        return Ok(value);
    }
    value.checked_add(parse_below_100(rest)?).ok_or(())
}

pub fn from_chinese_numeral(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    if chars.is_empty() {
        return value.to_owned();
    }
    let wan = chars.iter().filter(|ch| **ch == '万').count();
    if wan > 1 {
        return value.to_owned();
    }
    let parsed = if wan == 1 {
        let split = chars.iter().position(|ch| *ch == '万').unwrap_or(0);
        let left = chars.get(..split).unwrap_or(&[]);
        let right = chars.get(split + 1..).unwrap_or(&[]);
        if left.contains(&'零') {
            return value.to_owned();
        }
        match (parse_below_10000(left), parse_below_10000(right)) {
            (Ok(high), Ok(low)) => high
                .checked_mul(10000)
                .and_then(|high| high.checked_add(low)),
            _ => None,
        }
    } else {
        parse_below_10000(&chars).ok()
    };
    match parsed {
        Some(number) => number.to_string(),
        None => value.to_owned(),
    }
}

fn commas_to_dunhao(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    let mut out = String::with_capacity(value.len());
    let mut at = 0usize;
    let blank = |index: usize| matches!(chars.get(index), Some(' ') | Some('\t'));
    while at < chars.len() {
        let run_start = at;
        while blank(at) {
            at += 1;
        }
        if chars.get(at) == Some(&',') {
            at += 1;
            while blank(at) {
                at += 1;
            }
            out.push('、'); // langspec:allow 机械归一的顿号产出常量，形态随规则改写数据互指
            continue;
        }
        if let Some(window) = chars.get(run_start..at) {
            for ch in window.iter().copied() {
                out.push(ch);
            }
        }
        if let Some(ch) = chars.get(at).copied() {
            out.push(ch);
            at += 1;
        }
    }
    out
}

fn capitalize_first(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(head) => head.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::rule::NormalizeName as Name;
    use super::*;

    #[test]
    fn strip_leading_zero_keeps_one_zero() {
        assert_eq!(apply(Name::StripLeadingZero, "05"), "5");
        assert_eq!(apply(Name::StripLeadingZero, "000"), "0");
        assert_eq!(apply(Name::StripLeadingZero, "10"), "10");
        assert_eq!(apply(Name::StripLeadingZero, ""), "0");
    }

    #[test]
    fn halfwidth_maps_only_the_ascii_fullwidth_block() {
        assert_eq!(apply(Name::ToHalfwidth, "ＡＢｃ１２！"), "ABc12!");
        assert_eq!(
            apply(Name::ToHalfwidth, "Ⅰ①㎡"),
            "Ⅰ①㎡",
            "outside the block stays"
        );
        assert_eq!(apply(Name::ToHalfwidth, "光泽"), "光泽");
    }

    #[test]
    fn chinese_numeral_reads_the_meteorological_range_and_rejects_the_rest() {
        assert_eq!(apply(Name::ToChineseNumeral, "0"), "零");
        assert_eq!(apply(Name::ToChineseNumeral, "10"), "十");
        assert_eq!(apply(Name::ToChineseNumeral, "15"), "十五");
        assert_eq!(apply(Name::ToChineseNumeral, "110"), "一百一十");
        assert_eq!(apply(Name::ToChineseNumeral, "115"), "一百一十五");
        assert_eq!(apply(Name::ToChineseNumeral, "1010"), "一千零一十");
        assert_eq!(apply(Name::ToChineseNumeral, "1015"), "一千零一十五");
        assert_eq!(apply(Name::ToChineseNumeral, "0900"), "九百");
        assert_eq!(
            apply(Name::ToChineseNumeral, "10000"),
            "10000",
            "beyond range stays"
        );
        assert_eq!(
            apply(Name::ToChineseNumeral, "五"),
            "五",
            "not a numeral literal stays"
        );
    }

    #[test]
    fn arabic_from_chinese_reads_regular_forms_and_returns_the_rest() {
        assert_eq!(apply(Name::FromChineseNumeral, "二十三"), "23");
        assert_eq!(apply(Name::FromChineseNumeral, "两千三百"), "2300");
        assert_eq!(apply(Name::FromChineseNumeral, "三千零三百"), "3300");
        assert_eq!(apply(Name::FromChineseNumeral, "一万零五百"), "10500");
        assert_eq!(apply(Name::FromChineseNumeral, "两"), "2");
        assert_eq!(
            apply(Name::FromChineseNumeral, "五百千"),
            "五百千",
            "ill-formed stays"
        );
        assert_eq!(apply(Name::FromChineseNumeral, "三千〇五"), "三千〇五");
        assert_eq!(apply(Name::FromChineseNumeral, "两万两万"), "两万两万");
    }

    #[test]
    fn commas_fold_with_their_gaps_into_dunhao() {
        assert_eq!(
            apply(Name::CommasToDunhao, "may, might, can"),
            "may、might、can"
        );
        assert_eq!(
            apply(Name::CommasToDunhao, "a  ,  b"),
            "a、b",
            "leading gaps fold too"
        );
        assert_eq!(apply(Name::CommasToDunhao, "a,b"), "a、b");
        assert_eq!(
            apply(Name::CommasToDunhao, "，"),
            "，",
            "fullwidth commas stay"
        );
    }

    #[test]
    fn capitalize_touches_only_the_first_code_point() {
        assert_eq!(apply(Name::CapitalizeFirst, "money talks."), "Money talks.");
        assert_eq!(
            apply(Name::CapitalizeFirst, "DNA"),
            "DNA",
            "already capital stays"
        );
        assert_eq!(apply(Name::CapitalizeFirst, "光泽"), "光泽");
    }
}
