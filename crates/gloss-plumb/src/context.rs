//! 上下文谓词：环视的替代。谓词条目恰有四体之一——字符面接受与拒绝判一个
//! 邻字，锚定模式接受与拒绝判边界上的子模式；向前锚从边界起匹配，向后锚要
//! 求匹配恰好止于边界。四种体在一个封闭枚举里互斥，一格写两种的规则数据表
//! 示不出来。锚定子模式随谓词在构造期编译，编译走与匹配层同一条线性门：写
//! 进环视或反向引用的子模式装不进来，保证由构造成立，不靠评审。
//!
//! 向后锚要求匹配恰好止于边界，本语言没有后顾断言，判据换成窗口搜索：任一
//! 止于边界的匹配必始于边界前至多一个最大匹配长度之内，在窗口内逐起点试探
//! 即完备；最大匹配长度由解析器给出，无上界的子模式在构造期拒绝，窗口上限
//! 把每个候选的搜索成本钉在常数上。邻字缺位时接受谓词不满足、拒绝谓词放行
//! ——与后顾断言在文首为真的语义一致。字符面是封闭八类，名字随判定出口；
//! 规范包的事实表字符面随后续批次接入时在解析处扩员。

use core::fmt;

use regex::Regex;
use regex_syntax::ast::ErrorKind as AstErrorKind;
use regex_syntax::ast::parse::Parser as AstParser;

use crate::core::span::Span;
use crate::scan::class::{Glyph, Sheets};

pub const BACKWARD_WINDOW_CAP: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Before,
    After,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharSheet {
    Letter,
    Digit,
    Space,
    AsciiPunct,
    Han,
    CjkPunct,
    Fullwidth,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SheetError {
    Unknown(String),
}

impl fmt::Display for SheetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self::Unknown(name) = self;
        write!(f, "char sheet {name:?} is not in the closed set")
    }
}

impl std::error::Error for SheetError {}

impl CharSheet {
    pub fn parse(raw: &str) -> Result<Self, SheetError> {
        let sheet = match raw {
            "letter" => Self::Letter,
            "digit" => Self::Digit,
            "space" => Self::Space,
            "ascii_punct" => Self::AsciiPunct,
            "han" => Self::Han,
            "cjk_punct" => Self::CjkPunct,
            "fullwidth" => Self::Fullwidth,
            "other" => Self::Other,
            _ => return Err(SheetError::Unknown(raw.to_owned())),
        };
        Ok(sheet)
    }

    fn glyph(self) -> Glyph {
        match self {
            Self::Letter => Glyph::Letter,
            Self::Digit => Glyph::Digit,
            Self::Space => Glyph::Space,
            Self::AsciiPunct => Glyph::AsciiPunct,
            Self::Han => Glyph::Han,
            Self::CjkPunct => Glyph::CjkPunct,
            Self::Fullwidth => Glyph::Fullwidth,
            Self::Other => Glyph::Other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatternRefusal {
    Lookaround,
    Backreference,
    Syntax { message: String },
}

impl fmt::Display for PatternRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lookaround => {
                write!(
                    f,
                    "look-around is not linear; rewrite it as context predicates"
                )
            }
            Self::Backreference => {
                write!(f, "backreferences are not linear; rewrite the pattern")
            }
            Self::Syntax { message } => write!(f, "pattern does not compile: {message}"),
        }
    }
}

impl std::error::Error for PatternRefusal {}

pub fn compile_pattern(pattern: &str) -> Result<Regex, PatternRefusal> {
    Regex::new(pattern).map_err(|error| classify(pattern, error.to_string()))
}

fn classify(pattern: &str, message: String) -> PatternRefusal {
    match AstParser::new().parse(pattern) {
        Err(error) => match error.kind() {
            AstErrorKind::UnsupportedLookAround => PatternRefusal::Lookaround,
            AstErrorKind::UnsupportedBackreference => PatternRefusal::Backreference,
            _ => PatternRefusal::Syntax { message },
        },
        Ok(_) => PatternRefusal::Syntax { message },
    }
}

#[derive(Debug, Clone)]
pub struct Anchored {
    regex: Regex,
    max_chars: usize,
}

impl Anchored {
    pub fn compile(pattern: &str) -> Result<Self, PatternRefusal> {
        let regex = compile_pattern(pattern)?;
        let max_chars = regex_syntax::parse(pattern)
            .map(|hir| max_match_chars(&hir))
            .unwrap_or(usize::MAX);
        Ok(Self { regex, max_chars })
    }

    pub fn max_chars(&self) -> usize {
        self.max_chars
    }
}

fn max_match_chars(hir: &regex_syntax::hir::Hir) -> usize {
    use regex_syntax::hir::{Class, HirKind};
    match hir.kind() {
        HirKind::Empty | HirKind::Look(_) => 0,
        HirKind::Literal(literal) => core::str::from_utf8(&literal.0)
            .map(|text| text.chars().count())
            .unwrap_or(usize::MAX),
        HirKind::Class(class) => match class {
            Class::Unicode(_) => 1,
            Class::Bytes(_) => usize::MAX,
        },
        HirKind::Repetition(rep) => {
            let child = max_match_chars(&rep.sub);
            match rep.max {
                None => usize::MAX,
                Some(max) => (max as usize).saturating_mul(child),
            }
        }
        HirKind::Capture(cap) => max_match_chars(&cap.sub),
        HirKind::Concat(subs) => subs.iter().fold(0usize, |total, sub| {
            total.saturating_add(max_match_chars(sub))
        }),
        HirKind::Alternation(subs) => subs.iter().map(max_match_chars).max().unwrap_or_default(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PredicateSpec {
    AcceptSheet(CharSheet),
    RejectSheet(CharSheet),
    AcceptPattern(String),
    RejectPattern(String),
}

#[derive(Debug, Clone)]
pub struct Predicate {
    side: Side,
    body: PredicateBody,
}

#[derive(Debug, Clone)]
enum PredicateBody {
    AcceptSheet(CharSheet),
    RejectSheet(CharSheet),
    AcceptPattern(Anchored),
    RejectPattern(Anchored),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PredicateError {
    Sheet(SheetError),
    Refusal(PatternRefusal),
    BackwardUnbounded,
    BackwardBeyondWindow { max_chars: usize },
}

impl fmt::Display for PredicateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sheet(error) => write!(f, "{error}"),
            Self::Refusal(error) => write!(f, "{error}"),
            Self::BackwardUnbounded => write!(
                f,
                "a backward-anchored sub-pattern must have a bounded match length"
            ),
            Self::BackwardBeyondWindow { max_chars } => write!(
                f,
                "a backward-anchored sub-pattern must match at most {BACKWARD_WINDOW_CAP} characters, got {max_chars}"
            ),
        }
    }
}

impl std::error::Error for PredicateError {}

impl From<PatternRefusal> for PredicateError {
    fn from(error: PatternRefusal) -> Self {
        Self::Refusal(error)
    }
}

impl Predicate {
    pub fn try_new(side: Side, spec: PredicateSpec) -> Result<Self, PredicateError> {
        let body = match spec {
            PredicateSpec::AcceptSheet(sheet) => PredicateBody::AcceptSheet(sheet),
            PredicateSpec::RejectSheet(sheet) => PredicateBody::RejectSheet(sheet),
            PredicateSpec::AcceptPattern(pattern) => {
                PredicateBody::AcceptPattern(bounded_backward(side, pattern)?)
            }
            PredicateSpec::RejectPattern(pattern) => {
                PredicateBody::RejectPattern(bounded_backward(side, pattern)?)
            }
        };
        Ok(Self { side, body })
    }

    pub fn side(&self) -> Side {
        self.side
    }

    pub fn allows(&self, input: &PredicateInput<'_>) -> bool {
        match &self.body {
            PredicateBody::AcceptSheet(sheet) => self
                .neighbor(input)
                .is_some_and(|ch| input.sheets.glyph(ch) == sheet.glyph()),
            PredicateBody::RejectSheet(sheet) => self
                .neighbor(input)
                .is_none_or(|ch| input.sheets.glyph(ch) != sheet.glyph()),
            PredicateBody::AcceptPattern(anchored) => self.anchored_present(input, anchored),
            PredicateBody::RejectPattern(anchored) => !self.anchored_present(input, anchored),
        }
    }

    fn neighbor(&self, input: &PredicateInput<'_>) -> Option<char> {
        let index = match self.side {
            Side::Before => input.span.start().checked_sub(1)?,
            Side::After => input.span.end(),
        };
        input.chars.get(index).copied()
    }

    fn anchored_present(&self, input: &PredicateInput<'_>, anchored: &Anchored) -> bool {
        match self.side {
            Side::After => {
                let byte = input.byte_at(input.span.end());
                regex_find_at(&anchored.regex, input.text, byte)
                    .is_some_and(|found| found.0 == byte)
            }
            Side::Before => match_backward_window(input, anchored),
        }
    }
}

fn bounded_backward(side: Side, pattern: String) -> Result<Anchored, PredicateError> {
    let anchored = Anchored::compile(&pattern)?;
    if side != Side::Before {
        return Ok(anchored);
    }
    if anchored.max_chars() == usize::MAX {
        return Err(PredicateError::BackwardUnbounded);
    }
    if anchored.max_chars() > BACKWARD_WINDOW_CAP {
        return Err(PredicateError::BackwardBeyondWindow {
            max_chars: anchored.max_chars(),
        });
    }
    Ok(anchored)
}

pub struct PredicateInput<'a> {
    pub chars: &'a [char],
    pub text: &'a str,
    pub offsets: &'a [usize],
    pub span: Span,
    pub sheets: &'a Sheets,
}

impl PredicateInput<'_> {
    fn byte_at(&self, index: usize) -> usize {
        self.offsets
            .get(index)
            .copied()
            .unwrap_or_else(|| self.offsets.first().copied().unwrap_or_default())
    }
}

fn regex_find_at(regex: &Regex, text: &str, byte: usize) -> Option<(usize, usize)> {
    regex
        .find_at(text, byte)
        .map(|found| (found.start(), found.end()))
}

fn match_backward_window(input: &PredicateInput<'_>, anchored: &Anchored) -> bool {
    let start = input.span.start();
    let window = anchored.max_chars().min(start);
    let window_start = start - window;
    let base = input.byte_at(window_start);
    let end = input.byte_at(start);
    let window_text = match input.text.get(base..end) {
        Some(text) => text,
        None => return false,
    };
    (0..=window).any(|step| {
        let byte = input.byte_at(window_start + step) - base;
        regex_find_at(&anchored.regex, window_text, byte)
            .is_some_and(|found| found.1 == window_text.len())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::span::Span as TestSpan;

    fn span(start: usize, end: usize) -> TestSpan {
        TestSpan::new(start, end)
            .unwrap_or_else(|error| panic!("fixture span must be valid: {error}"))
    }

    struct Fixture {
        chars: Vec<char>,
        text: String,
        offsets: Vec<usize>,
        sheets: Sheets,
    }

    fn fixture(raw: &str) -> Fixture {
        let chars: Vec<char> = raw.chars().collect();
        let mut offsets = Vec::with_capacity(chars.len() + 1);
        let mut offset = 0usize;
        for ch in &chars {
            offsets.push(offset);
            offset += ch.len_utf8();
        }
        offsets.push(offset);
        Fixture {
            chars,
            text: raw.to_owned(),
            offsets,
            sheets: Sheets::minimal(),
        }
    }

    fn input_of(fixture: &Fixture, start: usize, end: usize) -> PredicateInput<'_> {
        PredicateInput {
            chars: &fixture.chars,
            text: &fixture.text,
            offsets: &fixture.offsets,
            span: span(start, end),
            sheets: &fixture.sheets,
        }
    }

    fn predicate(side: Side, spec: PredicateSpec) -> Predicate {
        Predicate::try_new(side, spec)
            .unwrap_or_else(|error| panic!("fixture predicate must build: {error}"))
    }

    #[test]
    fn sheet_parse_covers_the_glyph_names_and_rejects_unknown() {
        for name in [
            "letter",
            "digit",
            "space",
            "ascii_punct",
            "han",
            "cjk_punct",
            "fullwidth",
            "other",
        ] {
            assert!(CharSheet::parse(name).is_ok(), "{name} must parse");
        }
        assert_eq!(
            CharSheet::parse("compat_chars"),
            Err(SheetError::Unknown("compat_chars".to_owned()))
        );
        assert!(
            SheetError::Unknown("x".to_owned())
                .to_string()
                .contains("closed set"),
            "the error names the closed set"
        );
    }

    #[test]
    fn sheet_predicates_judge_one_neighbor_and_stay_vacuous_at_edges() {
        let han_comma = fixture("他说，a1");
        let before_digit = predicate(
            Side::Before,
            PredicateSpec::RejectSheet(CharSheet::parse("digit").unwrap()),
        );
        assert!(
            before_digit.allows(&input_of(&han_comma, 3, 4)),
            "，at 3 has no digit before it"
        );
        let digit_text = fixture("a1，");
        let input = input_of(&digit_text, 2, 3);
        assert!(!before_digit.allows(&input), "1 sits right before ，");
        let start = input_of(&digit_text, 0, 1);
        assert!(
            before_digit.allows(&start),
            "a missing neighbor vacuously satisfies a rejection"
        );
        let accept_digit = predicate(
            Side::Before,
            PredicateSpec::AcceptSheet(CharSheet::parse("digit").unwrap()),
        );
        assert!(
            !accept_digit.allows(&start),
            "a missing neighbor never satisfies an acceptance"
        );
        let after_han = predicate(
            Side::After,
            PredicateSpec::RejectSheet(CharSheet::parse("han").unwrap()),
        );
        let comma = input_of(&han_comma, 2, 3);
        assert!(
            after_han.allows(&comma),
            "a follows ，and a is no han glyph"
        );
        let accept_han = predicate(
            Side::After,
            PredicateSpec::AcceptSheet(CharSheet::parse("han").unwrap()),
        );
        assert!(!accept_han.allows(&comma), "a is no han glyph");
    }

    #[test]
    fn pattern_predicates_anchor_forward_from_and_backward_to_the_boundary() {
        let commas = fixture("12,b,45");
        let after_digit = predicate(Side::After, PredicateSpec::RejectPattern("\\d".to_owned()));
        assert!(
            !after_digit.allows(&input_of(&commas, 4, 5)),
            "4 anchors forward at the boundary"
        );
        assert!(
            after_digit.allows(&input_of(&commas, 2, 3)),
            "b is no digit"
        );
        let digits = fixture("a45,xy");
        let before_two_digits = predicate(
            Side::Before,
            PredicateSpec::AcceptPattern("\\d\\d".to_owned()),
        );
        assert!(
            before_two_digits.allows(&input_of(&digits, 3, 4)),
            "45 ends exactly at the boundary"
        );
        assert!(
            !before_two_digits.allows(&input_of(&digits, 5, 6)),
            ",x leaves no two digits ending at 5"
        );
    }

    #[test]
    fn backward_anchors_reject_unbounded_and_overlong_sub_patterns() {
        let unbounded = Predicate::try_new(
            Side::Before,
            PredicateSpec::RejectPattern("\\d+".to_owned()),
        );
        assert!(matches!(unbounded, Err(PredicateError::BackwardUnbounded)));
        let overlong = Predicate::try_new(
            Side::Before,
            PredicateSpec::AcceptPattern("x{17}".to_owned()),
        );
        assert!(matches!(
            overlong,
            Err(PredicateError::BackwardBeyondWindow { max_chars: 17 })
        ));
        assert!(
            PredicateError::BackwardBeyondWindow { max_chars: 17 }
                .to_string()
                .contains("16"),
            "the message names the window cap"
        );
        assert!(
            Predicate::try_new(
                Side::Before,
                PredicateSpec::RejectPattern("\\d\\d".to_owned())
            )
            .is_ok(),
            "a two-character backward anchor stays inside the window"
        );
        assert!(
            Predicate::try_new(Side::After, PredicateSpec::RejectPattern("\\d+".to_owned()))
                .is_ok(),
            "forward anchors carry no window bound"
        );
    }

    #[test]
    fn compile_gate_rejects_lookaround_and_backreferences_with_typed_causes() {
        assert!(matches!(
            compile_pattern("(?<!\\d),"),
            Err(PatternRefusal::Lookaround)
        ));
        assert!(matches!(
            compile_pattern("(a)\\1"),
            Err(PatternRefusal::Backreference)
        ));
        assert!(matches!(
            compile_pattern("a["),
            Err(PatternRefusal::Syntax { .. })
        ));
        assert!(
            PatternRefusal::Lookaround.to_string().contains("linear"),
            "the refusal names the linearity cause"
        );
        assert!(
            Predicate::try_new(
                Side::Before,
                PredicateSpec::RejectPattern("(?<!x)y".to_owned())
            )
            .is_err(),
            "anchored sub-patterns go through the same linear gate"
        );
    }

    #[test]
    fn anchored_max_length_reads_back_from_the_parsed_pattern() {
        let anchored = Anchored::compile("ab").unwrap_or_else(|error| panic!("fixture: {error}"));
        assert_eq!(anchored.max_chars(), 2);
        let optional = Anchored::compile("ab?").unwrap_or_else(|error| panic!("fixture: {error}"));
        assert_eq!(optional.max_chars(), 2);
        let class = Anchored::compile("[0-9]").unwrap_or_else(|error| panic!("fixture: {error}"));
        assert_eq!(class.max_chars(), 1);
    }
}
