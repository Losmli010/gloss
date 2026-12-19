//! 范围记号：形如左右两数夹一枚连接号的区段与它们的记号分类。扫描只认半
//! 角数字组成的数（可带一段小数）、四枚连接号（全角一字线、半一字线、一字
//! 线、半角连字符）与紧随的半角百分号；左数之前紧邻数字或点号的不另起记
//! 号。分类按固定优先级逐条判，每条对应一类真实误判：图表编号看前三字前
//! 缀，序次编号看前“第”后“庭”双侧夹住，完整日期看后随连接号加数字，标
//! 准编号看前缀里的标准代号，百分号范围看记号自带或后随百分号，时刻范围看
//! 两侧紧邻的冒号与数字，两端四位年份或后随年月日单位的归时间起止，左边年
//! 份右边一到十二的补年月，日期介词夹住的合法月日后随句读或日期语境词的归
//! 月日，已是一字线的归一字线形态，其余归数值范围。本件只分类不改写，消
//! 费方的模板与豁免随规则层接入。

use crate::core::span::{Span, SpanError};

const YEAR_MIN: u32 = 1800;
const YEAR_MAX: u32 = 2200;
const SEPARATORS: [char; 4] = ['－', '–', '—', '-']; // langspec:allow 范围记号的连接号与判据标点机制常量
const EM_DASH: char = '—';
const DATE_UNITS: [char; 3] = ['年', '月', '日'];
const DATE_PREPOSITIONS: [char; 8] = ['在', '于', '自', '从', '至', '到', '逢', '值'];
const MONTH_DAY_TAIL_PUNCT: [char; 10] = ['，', '。', '、', '；', '：', '！', '？', '）', '”', '’'];
// langspec:allow 范围记号的连接号与判据标点机制常量
const MONTH_DAY_TAIL_WORDS: [&str; 23] = [
    "举行", "召开", "开幕", "闭幕", "发布", "上市", "上映", "开播", "首播", "截止", "到期", "生效",
    "开始", "结束", "举办", "前后", "左右", "上午", "下午", "晚上", "凌晨", "清晨", "起",
];
const STANDARD_CODES: [&str; 9] = ["GB", "ISO", "IEC", "JGJ", "CJJ", "CY", "GF", "DB", "QB"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeKind {
    NumericRange,
    EmDashRange,
    DateRange,
    DatePartial,
    FullDate,
    StandardNo,
    PercentRange,
    Time,
    FigureNo,
    Ordinal,
    MonthDay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RangeToken {
    span: Span,
    kind: RangeKind,
    left: Span,
    right: Span,
}

impl RangeToken {
    pub fn span(&self) -> Span {
        self.span
    }

    pub fn kind(&self) -> RangeKind {
        self.kind
    }

    pub fn left(&self) -> Span {
        self.left
    }

    pub fn right(&self) -> Span {
        self.right
    }
}

struct RawToken {
    start: usize,
    end: usize,
    sep: char,
    left: (usize, usize),
    right: (usize, usize),
    pct: bool,
}

pub fn scan(chars: &[char]) -> Result<Vec<RangeToken>, SpanError> {
    let mut tokens = Vec::new();
    let mut at = 0usize;
    while at < chars.len() {
        if let Some(raw) = next_token(chars, at) {
            tokens.push(token_of(chars, &raw)?);
            at = raw.end;
        } else {
            at += 1;
        }
    }
    Ok(tokens)
}

fn token_of(chars: &[char], raw: &RawToken) -> Result<RangeToken, SpanError> {
    Ok(RangeToken {
        span: Span::new(raw.start, raw.end)?,
        kind: classify(chars, raw),
        left: Span::new(raw.left.0, raw.left.1)?,
        right: Span::new(raw.right.0, raw.right.1)?,
    })
}

fn next_token(chars: &[char], at: usize) -> Option<RawToken> {
    let preceded = at > 0
        && chars
            .get(at - 1)
            .is_some_and(|ch| ch.is_ascii_digit() || *ch == '.');
    let digit_starts = chars.get(at).is_some_and(|ch| ch.is_ascii_digit()) && !preceded;
    if !digit_starts {
        return None;
    }
    let left = number_at(chars, at)?;
    let sep = chars.get(left.1).copied()?;
    if !SEPARATORS.contains(&sep) {
        return None;
    }
    let right = number_at(chars, left.1 + 1)?;
    let pct = chars.get(right.1) == Some(&'%');
    let end = if pct { right.1 + 1 } else { right.1 };
    Some(RawToken {
        start: at,
        end,
        sep,
        left,
        right,
        pct,
    })
}

fn number_at(chars: &[char], at: usize) -> Option<(usize, usize)> {
    let mut end = at;
    while chars.get(end).is_some_and(|ch| ch.is_ascii_digit()) {
        end += 1;
    }
    if end == at {
        return None;
    }
    let mut stop = end;
    if chars.get(stop) == Some(&'.') && chars.get(stop + 1).is_some_and(|ch| ch.is_ascii_digit()) {
        stop += 2;
        while chars.get(stop).is_some_and(|ch| ch.is_ascii_digit()) {
            stop += 1;
        }
    }
    Some((at, stop))
}

fn classify(chars: &[char], raw: &RawToken) -> RangeKind {
    if is_figure_label(chars, raw.start) {
        return RangeKind::FigureNo;
    }
    if is_ordinal(chars, raw) {
        return RangeKind::Ordinal;
    }
    if is_full_date(chars, raw.end) {
        return RangeKind::FullDate;
    }
    if is_standard_number(chars, raw.start) {
        return RangeKind::StandardNo;
    }
    if raw.pct || chars.get(raw.end) == Some(&'%') {
        return RangeKind::PercentRange;
    }
    if is_clock_range(chars, raw) {
        return RangeKind::Time;
    }
    if is_year(chars, raw.left) && is_year(chars, raw.right) {
        return RangeKind::DateRange;
    }
    if is_partial_date(chars, raw) {
        return RangeKind::DatePartial;
    }
    if has_date_unit(chars, raw.end) {
        return RangeKind::DateRange;
    }
    if is_month_day(chars, raw) {
        return RangeKind::MonthDay;
    }
    if raw.sep == EM_DASH {
        return RangeKind::EmDashRange;
    }
    RangeKind::NumericRange
}

fn is_figure_label(chars: &[char], start: usize) -> bool {
    (start.saturating_sub(3)..start).any(|index| {
        matches!(chars.get(index), Some('图') | Some('表'))
            && chars
                .get(index + 1..start)
                .into_iter()
                .flatten()
                .all(|ch| ch.is_whitespace())
    })
}

fn is_ordinal(chars: &[char], raw: &RawToken) -> bool {
    raw.start > 0 && chars.get(raw.start - 1) == Some(&'第') && chars.get(raw.end) == Some(&'庭')
}

fn is_full_date(chars: &[char], end: usize) -> bool {
    chars.get(end) == Some(&'-') && chars.get(end + 1).is_some_and(|ch| ch.is_ascii_digit())
}

fn is_standard_number(chars: &[char], start: usize) -> bool {
    let prefix_start = start.saturating_sub(14);
    chars
        .get(prefix_start..start)
        .is_some_and(ends_with_standard_code)
}

fn ends_with_standard_code(prefix: &[char]) -> bool {
    let mut cursor = prefix.len();
    while cursor > 0 && prefix.get(cursor - 1).is_some_and(|ch| ch.is_ascii_digit()) {
        cursor -= 1;
    }
    while cursor > 0 && prefix.get(cursor - 1).is_some_and(|ch| ch.is_whitespace()) {
        cursor -= 1;
    }
    if cursor >= 2 && prefix.get(cursor - 1) == Some(&'T') && prefix.get(cursor - 2) == Some(&'/') {
        cursor -= 2;
    }
    STANDARD_CODES
        .iter()
        .any(|code| ends_with_exact(prefix, cursor, code))
}

fn ends_with_exact(prefix: &[char], cursor: usize, code: &str) -> bool {
    let length = code.chars().count();
    cursor >= length
        && code
            .chars()
            .enumerate()
            .all(|(offset, expected)| prefix.get(cursor - length + offset) == Some(&expected))
}

fn is_clock_range(chars: &[char], raw: &RawToken) -> bool {
    raw.start >= 2
        && chars.get(raw.start - 1) == Some(&':')
        && chars
            .get(raw.start - 2)
            .is_some_and(|ch| ch.is_ascii_digit())
        && chars.get(raw.end) == Some(&':')
        && chars.get(raw.end + 1).is_some_and(|ch| ch.is_ascii_digit())
}

fn is_year(chars: &[char], bounds: (usize, usize)) -> bool {
    digits_value(chars, bounds)
        .is_some_and(|value| bounds.1 - bounds.0 == 4 && (YEAR_MIN..=YEAR_MAX).contains(&value))
}

fn is_partial_date(chars: &[char], raw: &RawToken) -> bool {
    let right = raw.right;
    right.1 - right.0 <= 2
        && is_year(chars, raw.left)
        && digits_value(chars, right).is_some_and(|value| (1..=12).contains(&value))
}

fn digits_value(chars: &[char], bounds: (usize, usize)) -> Option<u32> {
    chars
        .get(bounds.0..bounds.1)?
        .iter()
        .try_fold(0u32, |value, ch| {
            value.checked_mul(10)?.checked_add(ch.to_digit(10)?)
        })
}

fn has_date_unit(chars: &[char], end: usize) -> bool {
    chars.get(end).is_some_and(|ch| DATE_UNITS.contains(ch)) && chars.get(end + 1) != Some(&'元')
}

fn is_month_day(chars: &[char], raw: &RawToken) -> bool {
    raw.start > 0
        && chars
            .get(raw.start - 1)
            .is_some_and(|ch| DATE_PREPOSITIONS.contains(ch))
        && whole_digits(chars, raw.left)
        && whole_digits(chars, raw.right)
        && raw.left.1 - raw.left.0 <= 2
        && raw.right.1 - raw.right.0 <= 2
        && digits_value(chars, raw.left).is_some_and(|value| (1..=12).contains(&value))
        && digits_value(chars, raw.right).is_some_and(|value| (1..=31).contains(&value))
        && month_day_tail(chars, raw.end)
}

fn whole_digits(chars: &[char], bounds: (usize, usize)) -> bool {
    chars
        .get(bounds.0..bounds.1)
        .into_iter()
        .flatten()
        .all(|ch| ch.is_ascii_digit())
}

fn month_day_tail(chars: &[char], end: usize) -> bool {
    let next = chars.get(end).copied();
    next.is_some_and(|ch| MONTH_DAY_TAIL_PUNCT.contains(&ch))
        || next.is_some_and(char::is_whitespace)
        || MONTH_DAY_TAIL_WORDS
            .iter()
            .any(|word| starts_with(chars, end, word))
}

fn starts_with(chars: &[char], at: usize, word: &str) -> bool {
    word.chars()
        .enumerate()
        .all(|(offset, expected)| chars.get(at + offset) == Some(&expected))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars_of(raw: &str) -> Vec<char> {
        raw.chars().collect()
    }

    fn tokens_of(raw: &str) -> Vec<(usize, usize, RangeKind)> {
        scan(&chars_of(raw))
            .unwrap_or_else(|error| panic!("fixture range tokens must build: {error}"))
            .into_iter()
            .map(|token| (token.span().start(), token.span().end(), token.kind()))
            .collect()
    }

    #[test]
    fn numeric_ranges_are_the_default_classification() {
        assert_eq!(
            tokens_of("工期3-5个"),
            vec![(2, 5, RangeKind::NumericRange)]
        );
        assert_eq!(
            tokens_of("涨幅3.5-7.2倍"),
            vec![(2, 9, RangeKind::NumericRange)]
        );
        assert_eq!(
            tokens_of("温差5－10度"),
            vec![(2, 6, RangeKind::NumericRange)]
        );
        assert_eq!(
            tokens_of("用量2–3勺"),
            vec![(2, 5, RangeKind::NumericRange)]
        );
        assert_eq!(tokens_of("3—5个"), vec![(0, 3, RangeKind::EmDashRange)]);
    }

    #[test]
    fn figure_and_ordinal_and_time_forms_leave_the_range_face() {
        assert_eq!(tokens_of("见图2-1"), vec![(2, 5, RangeKind::FigureNo)]);
        assert_eq!(tokens_of("见表3-1-2"), vec![(2, 5, RangeKind::FigureNo)]);
        assert_eq!(tokens_of("第2-1庭"), vec![(1, 4, RangeKind::Ordinal)]);
        assert_eq!(
            tokens_of("会议时间9:00-17:00。"),
            vec![(6, 11, RangeKind::Time)]
        );
    }

    #[test]
    fn standard_numbers_and_percent_ranges_are_set_apart() {
        assert_eq!(
            tokens_of("按GB/T 15834-2011执行"),
            vec![(6, 16, RangeKind::StandardNo)]
        );
        assert_eq!(
            tokens_of("增长15-30%"),
            vec![(2, 8, RangeKind::PercentRange)]
        );
        assert_eq!(
            tokens_of("增长15-30 %"),
            vec![(2, 7, RangeKind::NumericRange)]
        );
    }

    #[test]
    fn year_and_date_forms_take_the_em_dash_jurisdiction() {
        assert_eq!(
            tokens_of("统计2010-2020年数据"),
            vec![(2, 11, RangeKind::DateRange)]
        );
        assert_eq!(
            tokens_of("数据2008-8缺失"),
            vec![(2, 8, RangeKind::DatePartial)]
        );
        assert_eq!(tokens_of("2008-8-8那天"), vec![(0, 6, RangeKind::FullDate)]);
        assert_eq!(tokens_of("高峰在3-5月"), vec![(3, 6, RangeKind::DateRange)]);
        assert_eq!(
            tokens_of("5月1-7日休市"),
            vec![(2, 5, RangeKind::DateRange)]
        );
    }

    #[test]
    fn month_day_needs_a_preposition_anchor_and_a_context_tail() {
        assert_eq!(
            tokens_of("活动定在8-8举行"),
            vec![(4, 7, RangeKind::MonthDay)]
        );
        assert_eq!(
            tokens_of("工期3-5个"),
            vec![(2, 5, RangeKind::NumericRange)]
        );
        assert_eq!(
            tokens_of("在5-7米之间"),
            vec![(1, 4, RangeKind::NumericRange)]
        );
        assert_eq!(
            tokens_of("定在5.5-7.5之间"),
            vec![(2, 9, RangeKind::NumericRange)]
        );
    }

    #[test]
    fn range_scanning_skips_numbers_glued_to_digits_or_dots() {
        assert_eq!(tokens_of("编号115:30场"), Vec::new());
        assert_eq!(tokens_of("比例3.5.7-2"), Vec::new());
        assert_eq!(
            tokens_of("分层15-30-40段"),
            vec![(2, 7, RangeKind::FullDate)]
        );
    }
}

#[cfg(test)]
mod prop {
    use super::scan;
    use crate::core::span::Span;
    use crate::scan::prop::scattered_text;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn range_tokens_stay_ordered_disjoint_and_in_bounds(raw in scattered_text()) {
            let chars = raw.chars().collect::<Vec<_>>();
            let tokens = scan(&chars)
                .unwrap_or_else(|error| panic!("range tokens must build: {error}"));
            let mut previous: Option<Span> = None;
            for token in &tokens {
                let span = token.span();
                prop_assert!(span.end() <= chars.len(), "token must stay in bounds");
                prop_assert!(
                    token.left().start() >= span.start() && token.right().end() <= span.end(),
                    "the two numbers must live inside the token"
                );
                if let Some(before) = previous {
                    prop_assert!(before < span, "tokens must ascend");
                    prop_assert!(before.end() <= span.start(), "tokens must not overlap");
                }
                previous = Some(span);
            }
        }
    }
}
