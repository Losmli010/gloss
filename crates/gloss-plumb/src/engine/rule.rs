//! 运行面类型：已编译的规则、档案与产出形态，闭环运行入口的消费面。类型从
//! 装载边界层的编译环迁入闭环层（工作包 2.4），缘由是层方向——装载边界依赖
//! 闭环，闭环不反向依赖装载边界；运行入口持这些类型，装载边界编译出它们，
//! 命令行从装载边界取产物、交给运行入口。字段与迁移前逐位相同，只有两处
//! 折算：机械通道门槛折成可选的依据等级（缺省即关闭），预算折成本引擎的
//! 轮数与字符上限；规则自带用例折成运行形态的用例（装载线格式仍住装载边
//! 界层）。状态与避让区域、归一函数三个封闭词表随类型迁入——运行期要按它
//! 们分派，封闭集由派生反序列化继续钉死，装载边界的线格式引用同一批类型，
//! 不另养一份会漂移的词表。

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::core::ids::{ProfileId, RuleId};
use crate::core::weight::{Authority, Bias, Confidence, Severity, Weight};
use crate::r#match::{Rule, Scope, TargetLang};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Active,
    Trial,
    Retired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AvoidName {
    LatinSpan,
    LatinGap,
    Sentence,
    Url,
    Ratio,
    LatinBridge,
    CodeSpan,
    RefsSpan,
    ParenAnnot,
    QuoteAnnot,
    SingleLetter,
    BareTerms,
    MeasureMark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NormalizeName {
    StripLeadingZero,
    StripTrailingZero,
    ToHalfwidth,
    ToChineseNumeral,
    FromChineseNumeral,
    CommasToDunhao,
    CapitalizeFirst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreferByName {
    TextConsistency,
}

#[derive(Debug, Clone)]
pub struct CompiledRule {
    pub rule: Rule,
    pub version: u32,
    pub name: String,
    pub category: String,
    pub status: Status,
    pub severity: Severity,
    pub authority: Authority,
    pub confidence: Confidence,
    pub auto_fixable: bool,
    pub emit: CompiledEmit,
    pub constraints: CompiledConstraints,
    pub guide: Option<Guide>,
    pub protects: Vec<RuleId>,
    pub cases: Vec<RuleCase>,
}

#[derive(Debug, Clone)]
pub enum CompiledEmit {
    None,
    CharMap {
        map: BTreeMap<char, char>,
        pad_after: Vec<char>,
    },
    Template {
        replacement: String,
        normalize: BTreeMap<String, NormalizeName>,
    },
    KeyedMap {
        map: BTreeMap<String, String>,
    },
    PairMap {
        map: BTreeMap<String, (char, char)>,
        atomic: bool,
    },
    Variants {
        default: String,
        prefer_by: Option<PreferByName>,
        variants: BTreeMap<String, String>,
    },
}

#[derive(Debug, Clone)]
pub struct CompiledConstraints {
    pub group: Option<String>,
    pub avoids: Vec<AvoidName>,
    pub within: Vec<AvoidName>,
    pub forbids: Vec<RuleId>,
    pub max_span: Option<usize>,
    pub fallback: bool,
}

impl CompiledConstraints {
    pub fn empty() -> Self {
        Self {
            group: None,
            avoids: Vec::new(),
            within: Vec::new(),
            forbids: Vec::new(),
            max_span: None,
            fallback: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Guide {
    pub action_zh: String,
    pub action_en: String,
}

impl Guide {
    pub fn action(&self, lang: TargetLang) -> &str {
        match lang {
            TargetLang::Zh => &self.action_zh,
            TargetLang::En => &self.action_en,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RuleCase {
    pub name: String,
    pub input: String,
    pub expect: Option<String>,
    pub expect_no_change: bool,
    pub expect_diagnostics: Option<usize>,
    pub target_variant: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CompiledProfile {
    pub id: ProfileId,
    pub title: String,
    pub target: Option<TargetLang>,
    pub scopes: Vec<Scope>,
    pub threshold: Option<Authority>,
    pub budget: Option<Budget>,
    pub enabled: Vec<RuleId>,
    pub advised: Vec<RuleId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    pub max_rounds: u32,
    pub max_chars: Option<usize>,
}

impl CompiledRule {
    pub fn weight(&self, bias: Bias) -> Weight {
        Weight::compute(self.severity, self.confidence, self.authority, bias)
    }

    pub fn mechanically_admissible(&self, threshold: Option<Authority>) -> bool {
        mechanical_channel(
            self.status,
            self.auto_fixable,
            self.authority,
            matches!(
                &self.emit,
                CompiledEmit::Template { normalize, .. } if !normalize.is_empty()
            ),
            threshold,
        )
    }
}

pub fn mechanical_channel(
    status: Status,
    auto_fixable: bool,
    authority: Authority,
    has_normalize: bool,
    threshold: Option<Authority>,
) -> bool {
    auto_fixable
        && status == Status::Active
        && (threshold.is_some_and(|floor| authority.points() >= floor.points()) || has_normalize)
}
