//! 协议线形：审计子命令的逐行协议与用例、指纹两个单行协议的序列化面。输入
//! 行带身份、正文、外部区域、整篇标题标记与目标语言，未知字段拒绝——写多的调用方当场得
//! 到用法错，不静默忽略；输出行按输入行的身份回配，发现带规则号、类别、跨
//! 度、严重度、只报标记与引导动作措辞，缺引导的规则不带该字段。所有行都是
//! 紧凑的单行数据交换格式（JSON），坐标是字符下标，与调用方等长掩蔽后的文
//! 本逐位对齐。

use serde::{Deserialize, Serialize};

use gloss_plumb::engine::Finding;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckLine {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub opaque: Vec<(usize, usize)>,
    #[serde(default)]
    pub headings: Vec<(usize, usize, u32)>,
    pub target: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CheckOut<'a> {
    pub id: &'a str,
    pub findings: Vec<FindingOut<'a>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FindingOut<'a> {
    pub rule: &'a str,
    pub category: &'a str,
    pub start: usize,
    pub end: usize,
    pub severity: &'static str,
    pub advisory: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<&'a str>,
}

impl<'a> FindingOut<'a> {
    pub fn of(finding: &'a Finding) -> Self {
        Self {
            rule: finding.rule().as_str(),
            category: finding.category(),
            start: finding.start(),
            end: finding.end(),
            severity: severity_name(finding.severity()),
            advisory: finding.advisory(),
            action: finding.action(),
        }
    }
}

fn severity_name(severity: gloss_plumb::engine::Severity) -> &'static str {
    match severity {
        gloss_plumb::engine::Severity::Error => "error",
        gloss_plumb::engine::Severity::Warning => "warning",
        gloss_plumb::engine::Severity::Info => "info",
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CaseOut<'a> {
    pub rule: &'a str,
    pub case: &'a str,
    pub pass: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<&'a str>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CaseSummary {
    pub cases: usize,
    pub failed: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct FingerprintOut {
    pub fingerprint: String,
}
