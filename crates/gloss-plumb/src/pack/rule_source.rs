//! 规则文件的线格式：装载链第二环的解析面。数据结构即模式——反序列化带未
//! 知字段拒绝，结构上能表示的字段就是规范包承认的全部字段，模式工件不另养
//! 一份；封闭词表（目标语言、作用面、状态、定级、匹配种类、归一函数、范围
//! 记号、避让区域、字符面、谓词侧、文献类型）由派生反序列化直接把值钉进封
//! 闭枚举，表外值装不进来。本件住六段数据的类型与封闭词表；本环文法核验
//! （种类与字段相称、产出段与种类相称、用例一端显式、置信度评审线）住形状
//! 核验件（rule_shape）。字段名按形态示意自定（设计 7.2 起的样例是形态示
//! 意，字段名随实现定）。

use serde::Deserialize;

pub use crate::engine::rule::{AvoidName, NormalizeName, PreferByName, Status};
pub use crate::r#match::{BibKindName, ElementName, KeyName, KindFilter, PredicateName};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TargetName {
    Zh,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScopeName {
    Field,
    Phonetic,
    Document,
    Refs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SeverityName {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum AuthorityName {
    A,
    B,
    C,
    D,
    E,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MatchKindName {
    Chars,
    Complement,
    Terms,
    Pattern,
    Text,
    Pairing,
    Range,
    Guard,
    Sequence,
    Tally,
    Fields,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum RefTypeSource {
    One(BibKindName),
    Many(Vec<BibKindName>),
}

impl RefTypeSource {
    pub fn kinds(&self) -> Vec<BibKindName> {
        match self {
            Self::One(name) => vec![*name],
            Self::Many(names) => names.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RangeKindName {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SideName {
    Before,
    After,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SheetName {
    Letter,
    Digit,
    Space,
    AsciiPunct,
    Han,
    CjkPunct,
    Fullwidth,
    Other,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleSource {
    pub id: String,
    pub version: u32,
    pub name: String,
    pub category: String,
    pub targets: Vec<TargetName>,
    pub scope: ScopeName,
    pub status: Status,
    pub severity: SeverityName,
    pub authority: AuthorityName,
    pub confidence: u8,
    pub auto_fixable: bool,
    pub fallback: Option<bool>,
    pub r#match: MatchSource,
    pub emit: Option<EmitSource>,
    pub constraints: Option<ConstraintsSource>,
    pub guide: Option<GuideSource>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub basis: Vec<BasisSource>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tests: Vec<CaseSource>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MatchSource {
    pub kind: MatchKindName,
    pub pattern: Option<String>,
    pub context: Option<Vec<PredicateSource>>,
    pub guard: Option<String>,
    pub table: Option<CharFaceRef>,
    pub terms: Option<TermsFaceRef>,
    pub text: Option<String>,
    pub face: Option<String>,
    pub pad_after: Option<Vec<char>>,
    pub pairs: Option<Vec<PairSource>>,
    pub skip_english: Option<bool>,
    pub kinds: Option<Vec<RangeKindName>>,
    pub separator: Option<Vec<char>>,
    pub allow_percent: Option<bool>,
    pub exemptions: Option<Vec<ExemptionSource>>,
    pub protects: Option<Vec<String>>,
    pub element: Option<ElementName>,
    pub predicate: Option<PredicateName>,
    pub key: Option<KeyName>,
    pub expected: Option<u32>,
    pub of_kind: Option<KindFilter>,
    pub min_segments: Option<u32>,
    pub max_segments: Option<u32>,
    pub ceiling: Option<u32>,
    pub min_each: Option<u32>,
    pub max_minority: Option<u32>,
    pub camps: Option<Vec<u32>>,
    pub ref_type: Option<RefTypeSource>,
    pub require: Option<KeyName>,
    pub reject: Option<Vec<char>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExemptionSource {
    pub id: String,
    pub scope: String,
    pub pattern: String,
    pub context: Option<Vec<PredicateSource>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum CharFaceRef {
    Fact(String),
    Inline(BTreeCharMap),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum TermsFaceRef {
    Fact(String),
    Inline(Vec<String>),
}

pub type BTreeCharMap = std::collections::BTreeMap<String, String>;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PredicateSource {
    pub side: SideName,
    pub accept: Option<SheetName>,
    pub reject: Option<SheetName>,
    pub accept_pattern: Option<String>,
    pub reject_pattern: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PairSource {
    pub family: String,
    pub open: Option<char>,
    pub close: Option<char>,
    pub neutral: Option<Vec<char>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmitSource {
    pub replacement: Option<String>,
    pub normalize: Option<std::collections::BTreeMap<String, NormalizeName>>,
    pub replacement_map: Option<std::collections::BTreeMap<String, ReplacementTarget>>,
    pub pair_atomic: Option<bool>,
    pub default_variant: Option<String>,
    pub prefer_by: Option<PreferByName>,
    pub variants: Option<Vec<VariantSource>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum ReplacementTarget {
    Pair { open: char, close: char },
    Text(String),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VariantSource {
    pub id: String,
    pub replacement: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConstraintsSource {
    pub group: Option<String>,
    pub avoids: Option<Vec<AvoidName>>,
    pub within: Option<Vec<AvoidName>>,
    pub forbids: Option<Vec<String>>,
    pub max_span: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuideSource {
    pub action_zh: String,
    pub action_en: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BasisSource {
    pub standard: String,
    pub clause: Option<String>,
    pub quote: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseSource {
    pub name: String,
    pub input: String,
    pub expect: Option<String>,
    pub expect_no_change: Option<bool>,
    pub expect_diagnostics: Option<usize>,
    pub target_variant: Option<String>,
}
