//! 语言体例违约的类别、字段位置与行式渲染：判定器、修复指令与日志的
//! 共同词汇表。类别标识是稳定字符串（进日志与修复清单）；动作措辞的
//! 单源是规范包规则文件的引导段（修复行经规则号取引导，缺引导回落规则
//! 名册），本模块只产结构事实——违约行只带字段位置与规则标识，显示形态
//! 只带规则标识与字段键，都不带回复原文。违约可序列化，随降级产物进任
//! 务产物与缓存（界面批注由它渲染，不经重判）。

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum LangCategory {
    ForeignRun,
    TraditionalChar,
    PunctuationMismatch,
    MissingSpace,
    EmojiForbidden,
    MarkdownForbidden,
    UnclosedContainer,
    ContainerMixing,
    SentenceInParens,
    SourceOverlap,
    PhoneticCharset,
    NormRule,
}

impl LangCategory {
    pub fn rule_id(self) -> &'static str {
        match self {
            Self::ForeignRun => "ForeignRun",
            Self::TraditionalChar => "TraditionalChar",
            Self::PunctuationMismatch => "PunctuationMismatch",
            Self::MissingSpace => "MissingSpace",
            Self::EmojiForbidden => "EmojiForbidden",
            Self::MarkdownForbidden => "MarkdownForbidden",
            Self::UnclosedContainer => "UnclosedContainer",
            Self::ContainerMixing => "ContainerMixing",
            Self::SentenceInParens => "SentenceInParens",
            Self::SourceOverlap => "SourceOverlap",
            Self::PhoneticCharset => "PhoneticCharset",
            Self::NormRule => "NormRule",
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum LangField {
    Note,
    Phonetic,
    Example(usize),
}

impl LangField {
    pub(crate) fn key(self) -> String {
        match self {
            Self::Note => "note".to_owned(),
            Self::Phonetic => "phonetic".to_owned(),
            Self::Example(index) => format!("examples[{index}]"),
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct LangViolation {
    pub field: LangField,
    pub category: LangCategory,
}

impl LangViolation {
    pub fn new(field: LangField, category: LangCategory) -> Self {
        Self { field, category }
    }

    pub fn line(&self) -> String {
        format!("{}: {}", self.field.key(), self.category.rule_id())
    }

    pub fn summary(violations: &[LangViolation]) -> String {
        let mut kinds: Vec<&'static str> = violations
            .iter()
            .map(|violation| violation.category.rule_id())
            .collect();
        kinds.sort_unstable();
        kinds.dedup();
        format!("{} violation kind(s): {}", kinds.len(), kinds.join(", "))
    }
}

impl std::fmt::Display for LangViolation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} at {}", self.category.rule_id(), self.field.key())
    }
}
