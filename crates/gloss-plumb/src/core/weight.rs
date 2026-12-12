//! 权重与排序键：全程整数，整件不含浮点。严重度、依据等级、置信度与偏置
//! 四个词汇成件，权重是它们的整数组合——严重度、置信度与依据等级三者相
//! 乘，乘上万分制偏置因子，除以一百万后与五千取大；中间量放得进六十四位
//! 整数，结果放得进三十二位整数，两界都由构造保证。
//!
//! 排序键是候选的全序：权重降序起头，同权重按起点、终点升序，再按规则号
//! 与方案号升序——次序完全确定，不依赖输入的先后。

use core::fmt;

use super::ids::RuleId;
use super::span::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Authority {
    A,
    B,
    C,
    D,
    E,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Confidence(u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bias(i32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Weight(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeightError {
    ConfidenceAboveHundred(u8),
    BiasKillsTheFactor(i32),
}

impl fmt::Display for WeightError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ConfidenceAboveHundred(value) => {
                write!(f, "confidence {value} exceeds the percentage range")
            }
            Self::BiasKillsTheFactor(value) => {
                write!(f, "bias {value} drives the basis-point factor to zero")
            }
        }
    }
}

impl std::error::Error for WeightError {}

impl Severity {
    pub fn points(self) -> u32 {
        match self {
            Self::Error => 100,
            Self::Warning => 60,
            Self::Info => 25,
        }
    }
}

impl Authority {
    pub fn points(self) -> u32 {
        match self {
            Self::A => 100,
            Self::B => 90,
            Self::C => 75,
            Self::D => 60,
            Self::E => 40,
        }
    }
}

impl Confidence {
    pub fn new(value: u8) -> Result<Self, WeightError> {
        if value > 100 {
            return Err(WeightError::ConfidenceAboveHundred(value));
        }
        Ok(Self(value))
    }

    pub fn value(self) -> u8 {
        self.0
    }
}

impl Bias {
    pub fn new(value: i32) -> Result<Self, WeightError> {
        if value <= -10_000 {
            return Err(WeightError::BiasKillsTheFactor(value));
        }
        Ok(Self(value))
    }

    pub fn value(self) -> i32 {
        self.0
    }
}

impl Weight {
    pub fn compute(
        severity: Severity,
        confidence: Confidence,
        authority: Authority,
        bias: Bias,
    ) -> Self {
        let factor = (10_000 + bias.value()) as u64;
        let product = u64::from(severity.points())
            * u64::from(confidence.value())
            * u64::from(authority.points())
            * factor;
        Self((product / 1_000_000).max(500) as u32)
    }

    pub fn value(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SortKey {
    weight: Weight,
    span: Span,
    rule: RuleId,
    scheme: u32,
}

impl SortKey {
    pub fn new(weight: Weight, span: Span, rule: RuleId, scheme: u32) -> Self {
        Self {
            weight,
            span,
            rule,
            scheme,
        }
    }

    pub fn weight(&self) -> Weight {
        self.weight
    }

    pub fn span(&self) -> Span {
        self.span
    }

    pub fn rule(&self) -> &RuleId {
        &self.rule
    }

    pub fn scheme(&self) -> u32 {
        self.scheme
    }
}

impl Ord for SortKey {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        other
            .weight
            .cmp(&self.weight)
            .then_with(|| self.span.cmp(&other.span))
            .then_with(|| self.rule.cmp(&other.rule))
            .then_with(|| self.scheme.cmp(&other.scheme))
    }
}

impl PartialOrd for SortKey {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn confidence(value: u8) -> Confidence {
        Confidence::new(value)
            .unwrap_or_else(|error| panic!("fixture confidence must be valid: {error}"))
    }

    fn bias(value: i32) -> Bias {
        Bias::new(value).unwrap_or_else(|error| panic!("fixture bias must be valid: {error}"))
    }

    fn weight(severity: Severity, percent: u8, authority: Authority, offset: i32) -> u32 {
        Weight::compute(severity, confidence(percent), authority, bias(offset)).value()
    }

    fn span_of(start: usize, end: usize) -> Span {
        Span::new(start, end).unwrap_or_else(|error| panic!("fixture span must be valid: {error}"))
    }

    #[test]
    fn severity_and_authority_point_tables_match_the_spec() {
        assert_eq!(Severity::Error.points(), 100);
        assert_eq!(Severity::Warning.points(), 60);
        assert_eq!(Severity::Info.points(), 25);
        assert_eq!(Authority::A.points(), 100);
        assert_eq!(Authority::B.points(), 90);
        assert_eq!(Authority::C.points(), 75);
        assert_eq!(Authority::D.points(), 60);
        assert_eq!(Authority::E.points(), 40);
    }

    #[test]
    fn weight_formula_reproduces_the_reference_example() {
        assert_eq!(weight(Severity::Error, 98, Authority::B, 0), 8820);
    }

    #[test]
    fn weight_floor_is_five_hundred() {
        assert_eq!(weight(Severity::Info, 1, Authority::E, 0), 500);
        assert_eq!(weight(Severity::Info, 0, Authority::E, -9_999), 500);
    }

    #[test]
    fn bias_shifts_the_weight_in_basis_points() {
        assert_eq!(weight(Severity::Error, 100, Authority::A, 0), 10_000);
        assert_eq!(weight(Severity::Error, 100, Authority::A, -500), 9_500);
        assert_eq!(weight(Severity::Error, 100, Authority::A, 1_000), 11_000);
    }

    #[test]
    fn confidence_is_a_percentage_range() {
        assert_eq!(confidence(0).value(), 0);
        assert_eq!(confidence(97).value(), 97);
        assert_eq!(confidence(100).value(), 100);
        let rejected = Confidence::new(101)
            .err()
            .unwrap_or_else(|| panic!("confidence 101 must be rejected"));
        assert_eq!(rejected, WeightError::ConfidenceAboveHundred(101));
        assert!(rejected.to_string().contains("percentage"));
    }

    #[test]
    fn bias_must_keep_the_basis_point_factor_positive() {
        assert_eq!(bias(-500).value(), -500);
        assert_eq!(bias(0).value(), 0);
        assert_eq!(bias(1_000).value(), 1_000);
        assert_eq!(bias(i32::MAX).value(), i32::MAX);
        let rejected = Bias::new(-10_000)
            .err()
            .unwrap_or_else(|| panic!("bias -10000 must be rejected"));
        assert_eq!(rejected, WeightError::BiasKillsTheFactor(-10_000));
        assert!(rejected.to_string().contains("basis-point"));
    }

    fn keyed(percent: u8, start: usize, end: usize, rule: &RuleId, scheme: u32) -> SortKey {
        SortKey::new(
            Weight::compute(Severity::Error, confidence(percent), Authority::B, bias(0)),
            span_of(start, end),
            rule.clone(),
            scheme,
        )
    }

    #[test]
    fn sort_key_orders_weight_desc_then_position_then_ids() {
        let rule = RuleId::parse("C2-022.punctuation.quote-straight")
            .unwrap_or_else(|error| panic!("fixture rule id must parse: {error}"));
        let later = RuleId::parse("C2-023.punctuation.quote-straight-single")
            .unwrap_or_else(|error| panic!("fixture rule id must parse: {error}"));
        let mut keys = [
            keyed(1, 3, 8, &rule, 0),
            keyed(98, 3, 5, &rule, 0),
            keyed(98, 3, 8, &rule, 1),
            keyed(98, 3, 8, &rule, 0),
            keyed(98, 3, 8, &later, 0),
        ];
        keys.sort_unstable();
        let shape: Vec<(u32, usize, usize, &str, u32)> = keys
            .iter()
            .map(|key| {
                (
                    key.weight().value(),
                    key.span().start(),
                    key.span().end(),
                    key.rule().as_str(),
                    key.scheme(),
                )
            })
            .collect();
        assert_eq!(
            shape,
            vec![
                (8820, 3, 5, "C2-022.punctuation.quote-straight", 0),
                (8820, 3, 8, "C2-022.punctuation.quote-straight", 0),
                (8820, 3, 8, "C2-022.punctuation.quote-straight", 1),
                (8820, 3, 8, "C2-023.punctuation.quote-straight-single", 0),
                (500, 3, 8, "C2-022.punctuation.quote-straight", 0),
            ],
            "weight desc, then start and end, then rule id, then scheme"
        );
    }
}
