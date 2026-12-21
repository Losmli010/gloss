//! 协议线形：审计、修复与核验三个子命令的逐行协议与用例、指纹两个单行协议
//! 的序列化面，加三个逐行子命令共用的会话骨架——档案号旗标解析、输出冲刷
//! 与逐行循环（空行跳过，按输入行的身份回配，形态问题当场停止并退出六十
//! 四，已产出的行保留在流里）。输入行带身份、正文、外部区域与目标语言（核
//! 验行多带修复后文本与它的外部区域），未知字段拒绝——写多的调用方当场得
//! 到用法错，不静默忽略；输出行按输入行的身份回配，发现带规则号、类别、跨
//! 度、严重度、只报标记与动作措辞——动作措辞取引导段，缺引导的规则以规则
//! 名兜底，名再缺席时退到规则号，每条诊断必带可行动的措辞。修复行在审计行
//! 之外多出终稿、终止态、轮数与净变更（规则号、原文起止、改前改后）；核验
//! 行多出三档结论。所有行都是紧凑的单行数据交换格式（JSON），坐标是字符下
//! 标，与调用方等长掩蔽后的文本逐位对齐。

use std::collections::HashMap;
use std::io::{self, BufRead};

use serde::{Deserialize, Serialize};

use gloss_plumb::core::ids::RuleId;
use gloss_plumb::engine::{
    AppliedChange, CompiledProfile, CompiledRule, Engine, Field, Finding, Selection, TargetLang,
};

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

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerifyLine {
    pub id: String,
    pub text: String,
    pub revised: String,
    #[serde(default)]
    pub opaque: Vec<(usize, usize)>,
    #[serde(default)]
    pub revised_opaque: Vec<(usize, usize)>,
    pub target: String,
}

pub(super) fn name_table(rules: &'static [CompiledRule]) -> HashMap<&'static RuleId, &'static str> {
    rules
        .iter()
        .map(|compiled| (compiled.rule.id(), compiled.name.as_str()))
        .collect()
}

pub(super) fn action_of<'f>(
    finding: &'f Finding,
    names: &HashMap<&'static RuleId, &'static str>,
) -> &'f str {
    finding
        .action()
        .or_else(|| names.get(finding.rule()).copied())
        .unwrap_or_else(|| finding.rule().as_str())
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
    pub action: &'a str,
}

impl<'a> FindingOut<'a> {
    pub fn of(finding: &'a Finding, names: &HashMap<&'static RuleId, &'static str>) -> Self {
        Self {
            rule: finding.rule().as_str(),
            category: finding.category(),
            start: finding.start(),
            end: finding.end(),
            severity: severity_name(finding.severity()),
            advisory: finding.advisory(),
            action: action_of(finding, names),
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
pub struct FixOut<'a> {
    pub id: &'a str,
    pub text: String,
    pub termination: &'static str,
    pub rounds: u32,
    pub edits: Vec<EditOut>,
    pub findings: Vec<FindingOut<'a>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EditOut {
    pub rule: String,
    pub start: usize,
    pub end: usize,
    pub before: String,
    pub after: String,
}

impl EditOut {
    pub fn of(change: &AppliedChange) -> Self {
        Self {
            rule: change.rule().as_str().to_owned(),
            start: change.span().start(),
            end: change.span().end(),
            before: change.before().iter().collect(),
            after: change.after().iter().collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct VerifyOut<'a> {
    pub id: &'a str,
    pub outcome: &'static str,
    pub findings: Vec<FindingOut<'a>>,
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

pub(super) fn profile_id(
    args: &mut impl Iterator<Item = String>,
    command: &str,
) -> Result<String, super::Failure> {
    let flag = args
        .next()
        .ok_or_else(|| super::Failure::Usage(format!("{command} 需要 --profile <档案号>")))?;
    match flag.strip_prefix("--profile=") {
        Some(value) => Ok(value.to_owned()),
        None if flag == "--profile" => args
            .next()
            .ok_or_else(|| super::Failure::Usage("--profile 需要一个档案号".to_owned())),
        None => Err(super::Failure::Usage(format!("未知旗标：{flag}"))),
    }
}

pub(super) fn emit(
    row: &impl serde::Serialize,
    out: &mut dyn std::io::Write,
) -> Result<(), super::Failure> {
    let mut line = serde_json::to_string(row)
        .map_err(|error| super::Failure::Internal(format!("输出行无法序列化：{error}")))?;
    line.push('\n');
    out.write_all(line.as_bytes())
        .map_err(|error| super::Failure::Internal(format!("输出写入失败：{error}")))?;
    out.flush()
        .map_err(|error| super::Failure::Internal(format!("输出写入失败：{error}")))?;
    Ok(())
}

pub(super) fn scan_field_lines<C>(
    args: &mut impl Iterator<Item = String>,
    engine: &Engine<'_>,
    rules: &'static [CompiledRule],
    command: &str,
    mut consume: C,
) -> Result<(), super::Failure>
where
    C: FnMut(
        &CompiledProfile,
        &HashMap<&'static RuleId, &'static str>,
        &str,
        &mut dyn std::io::Write,
    ) -> Result<(), super::Failure>,
{
    let profile_id = profile_id(args, command)?;
    let profile = engine
        .profile(&profile_id)
        .ok_or_else(|| super::Failure::Usage(format!("档案不在包内：{profile_id}")))?;
    let names = name_table(rules);
    let stdin = io::stdin();
    let mut out = io::stdout().lock();
    for line in stdin.lock().lines() {
        let line =
            line.map_err(|error| super::Failure::Internal(format!("输入读取失败：{error}")))?;
        if line.trim().is_empty() {
            continue;
        }
        consume(profile, &names, &line, &mut out)?;
    }
    Ok(())
}

pub(super) fn target_of(raw: &str) -> Result<TargetLang, super::Failure> {
    TargetLang::parse(raw)
        .map_err(|error| super::Failure::Usage(format!("输入行的目标语言不接受：{error}")))
}

pub(super) fn field_of(text: &str, opaque: &[(usize, usize)]) -> Result<Field, super::Failure> {
    Field::with_opaque(text, opaque)
        .map_err(|error| super::Failure::Usage(format!("输入行的外部区域不接受：{error}")))
}

pub(super) fn selection_of(profile: &CompiledProfile, target: TargetLang) -> Selection<'_> {
    Selection::field(
        target,
        &profile.enabled,
        &profile.advised,
        profile.threshold,
    )
}
