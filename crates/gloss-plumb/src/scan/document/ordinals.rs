//! 标题编号模式识别：章体、括号序次、多段点分阿拉伯与汉字序数四形的行首
//! 判读，连同数字段与汉字序数的有界读数器。模式只认封闭常量形态——文档结
//! 构记号，非字符判定事实，各常量行带放行注记（langspec:allow）；编号向量
//! 与序次形式在此折出，点号形态与空格随行读回，供体例谓词与要素序列判定消
//! 费。

use crate::core::span::Span;

use super::{DotForm, Heading, OrdinalForm};

use super::elements::{at, title_span};

const HAN_DIGITS: [char; 10] = ['零', '一', '二', '三', '四', '五', '六', '七', '八', '九']; // langspec:allow 汉字序数用字，文档结构判据常量非字符判定事实
const CHAPTER_TAILS: [char; 3] = ['章', '节', '篇']; // langspec:allow 章体收尾字，文档结构判据常量
const TITLE_PUNCT: [char; 5] = ['，', '。', '！', '？', '；']; // langspec:allow 单段标题题名排除句读，文档结构判据常量

pub(super) struct OrdinalTail {
    pub(super) tail: usize,
    pub(super) number: Vec<u32>,
    pub(super) form: OrdinalForm,
    pub(super) dot: DotForm,
}

pub(super) fn parse_ordinal(chars: &[char], text: Span) -> Option<OrdinalTail> {
    let (start, end) = (text.start(), text.end());
    chapter_ordinal(chars, start, end)
        .or_else(|| paren_ordinal(chars, start, end))
        .or_else(|| digit_ordinal(chars, start, end, 1))
        .or_else(|| han_ordinal(chars, start))
}

pub(super) fn parse_pattern_heading(chars: &[char], text: Span) -> Option<Heading> {
    let (start, end) = (text.start(), text.end());
    if super::elements::leader_marked(chars, Span::new(start, end).ok()?) {
        return None;
    }
    let found = chapter_ordinal(chars, start, end).or_else(|| digit_heading(chars, start, end))?;
    let level = match found.form {
        OrdinalForm::Chapter => None,
        _ => Some(u32::try_from(found.number.len()).ok()?),
    };
    let spaced = at(chars, found.tail).is_some_and(char::is_whitespace);
    let title = title_span(chars, found.tail, end)?;
    if title.end() > title.start()
        && chars
            .get(title.start()..title.end())?
            .iter()
            .all(|mark| mark.is_ascii_digit() || *mark == '.')
    {
        // langspec:allow 标题题名非空守卫，文档结构判据常量
        return None;
    }
    Some(Heading {
        span: text,
        level,
        number: found.number,
        ordinal: found.form,
        dot_form: found.dot,
        spaced,
        title,
    })
}

fn digit_heading(chars: &[char], start: usize, end: usize) -> Option<OrdinalTail> {
    let found = digit_ordinal(chars, start, end, 1)?;
    if found.number.len() == 1 {
        if !matches!(found.dot, DotForm::Dot | DotForm::FullStop) {
            return None;
        }
        if !at(chars, found.tail).is_some_and(char::is_whitespace) {
            return None;
        }
        if chars
            .get(found.tail..end)?
            .iter()
            .any(|mark| TITLE_PUNCT.contains(mark))
        {
            return None;
        }
    }
    Some(found)
}

fn chapter_ordinal(chars: &[char], start: usize, end: usize) -> Option<OrdinalTail> {
    if at(chars, start) != Some('第') {
        return None;
    }
    let (mut cursor, value) = numeral_at(chars, start + 1, end)?;
    let step = if at(chars, cursor) == Some('部') && at(chars, cursor + 1) == Some('分') {
        2
    } else if at(chars, cursor).is_some_and(|c| CHAPTER_TAILS.contains(&c)) {
        1
    } else {
        return None;
    };
    cursor += step;
    Some(OrdinalTail {
        tail: cursor,
        number: vec![value],
        form: OrdinalForm::Chapter,
        dot: DotForm::Absent,
    })
}

pub(super) fn paren_ordinal(chars: &[char], start: usize, end: usize) -> Option<OrdinalTail> {
    let open = at(chars, start)?;
    if !matches!(open, '（' | '(') {
        // langspec:allow 括号序次的全半角开括号，文档结构判据常量
        return None;
    }
    let close = if open == '（' { '）' } else { ')' }; // langspec:allow 括号序次的闭括号，文档结构判据常量
    let (cursor, value) = numeral_at(chars, start + 1, end)?;
    if at(chars, cursor) != Some(close) {
        return None;
    }
    Some(OrdinalTail {
        tail: cursor + 1,
        number: vec![value],
        form: OrdinalForm::Paren,
        dot: DotForm::CloseParen,
    })
}

fn digit_ordinal(chars: &[char], start: usize, end: usize, min_runs: usize) -> Option<OrdinalTail> {
    let (mut cursor, first) = digit_run(chars, start, end, 3)?;
    let mut number = vec![first];
    let mut dot = DotForm::Absent;
    while matches!(at(chars, cursor), Some('.') | Some('．'))
        && at(chars, cursor + 1).is_some_and(|c| c.is_ascii_digit())
    {
        let (next, value) = digit_run(chars, cursor + 1, end, 3)?;
        dot = dot_class(at(chars, cursor));
        number.push(value);
        cursor = next;
    }
    if number.len() < min_runs {
        return None;
    }
    if matches!(at(chars, cursor), Some('.') | Some('．')) {
        dot = dot_class(at(chars, cursor));
        cursor += 1;
    } else if number.len() == 1 && at(chars, cursor) == Some('、') {
        // langspec:allow 单段编号顿号收尾，文档结构判据常量
        dot = DotForm::Dunhao;
        cursor += 1;
    }
    Some(OrdinalTail {
        tail: cursor,
        number,
        form: OrdinalForm::Arabic,
        dot,
    })
}

fn han_ordinal(chars: &[char], start: usize) -> Option<OrdinalTail> {
    let (cursor, value) = han_numeral(chars, start)?;
    if at(chars, cursor) != Some('、') {
        // langspec:allow 汉字序数顿号收尾，文档结构判据常量
        return None;
    }
    Some(OrdinalTail {
        tail: cursor + 1,
        number: vec![value],
        form: OrdinalForm::Han,
        dot: DotForm::Dunhao,
    })
}

pub(super) fn han_numeral(chars: &[char], start: usize) -> Option<(usize, u32)> {
    let digit = |index: usize| {
        at(chars, index).and_then(|c| {
            HAN_DIGITS
                .iter()
                .position(|h| *h == c)
                .map(|slot| slot as u32)
                .filter(|value| *value > 0)
        })
    };
    if at(chars, start) == Some('十') {
        return match digit(start + 1) {
            Some(units) => Some((start + 2, 10 + units)),
            None => Some((start + 1, 10)),
        };
    }
    let tens = digit(start)?;
    if at(chars, start + 1) == Some('十') {
        return match digit(start + 2) {
            Some(units) => Some((start + 3, tens * 10 + units)),
            None => Some((start + 2, tens * 10)),
        };
    }
    Some((start + 1, tens))
}

fn numeral_at(chars: &[char], start: usize, end: usize) -> Option<(usize, u32)> {
    digit_run(chars, start, end, 3).or_else(|| han_numeral(chars, start))
}

pub(super) fn digit_run(
    chars: &[char],
    start: usize,
    end: usize,
    cap: usize,
) -> Option<(usize, u32)> {
    let mut cursor = start;
    let mut value = 0u32;
    let mut width = 0usize;
    while cursor < end
        && width < cap
        && let Some(c) = at(chars, cursor)
        && c.is_ascii_digit()
    {
        value = value * 10 + (u32::from(c) - u32::from('0'));
        cursor += 1;
        width += 1;
    }
    if width == 0 {
        None
    } else {
        Some((cursor, value))
    }
}

pub(super) fn digits_before(
    chars: &[char],
    floor: usize,
    end: usize,
    cap: usize,
) -> Option<(usize, u32)> {
    let mut cursor = end;
    let mut value = 0u32;
    let mut scale = 1u32;
    let mut width = 0usize;
    while cursor > floor
        && width < cap
        && let Some(c) = at(chars, cursor - 1)
        && c.is_ascii_digit()
    {
        value += (u32::from(c) - u32::from('0')) * scale;
        scale *= 10;
        cursor -= 1;
        width += 1;
    }
    if width == 0 {
        None
    } else {
        Some((cursor, value))
    }
}

fn dot_class(mark: Option<char>) -> DotForm {
    match mark {
        Some('.') => DotForm::Dot,
        Some('．') => DotForm::FullStop,
        Some('、') => DotForm::Dunhao, // langspec:allow 点号形态的顿号分类，结构属性非字符判定
        _ => DotForm::Absent,
    }
}
