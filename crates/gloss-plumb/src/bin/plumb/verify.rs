//! 核验子命令（verify）：读修复前后的两份文本，输出验收判据的结论。点名取
//! 修复前文本在档案下的全部发现——判为清零即点名的规则在修复后零诊断、未
//! 点名文本与外部区域未动；改善即诊断只减不增且未点名面未动；劣化即其余情
//! 形。缘由随修复后的发现下发（规则号、跨度、严重度与动作措辞），编码代理
//! 不过就停手上报，不许自己登记例外。行内任何形态问题（解析不出的数据行、
//! 未知字段、表外目标语言、越界或倒置的外部区域、不在包内的档案号、整篇标
//! 题标记）都是用法错，当场停止并退出六十四；引擎运行错误是内部错，退出
//! 二。判定的缘由只带规则号与位置，不带任何文本；判例正文与选区内容不进错
//! 误消息。本子命令是显式选择的可选配方的后端，不进任何门禁。

use gloss_plumb::engine::{CompiledRule, Engine, Field, Finding};
use gloss_plumb::repair::{Assessment, NamedDiagnostic, Outcome, accept};

use super::Failure;
use super::protocol::{self, FindingOut, VerifyLine, VerifyOut};

pub fn run(
    args: &mut impl Iterator<Item = String>,
    rules: &'static [CompiledRule],
    engine: &Engine<'_>,
) -> Result<(), Failure> {
    protocol::scan_field_lines(
        args,
        engine,
        rules,
        "verify",
        |profile, names, line, out| {
            let parsed: VerifyLine = serde_json::from_str(line)
                .map_err(|error| Failure::Usage(format!("输入行无法解析：{error}")))?;
            let target = protocol::target_of(&parsed.target)?;
            let before = protocol::field_of(&parsed.text, &parsed.opaque)?;
            let after = Field::with_opaque(&parsed.revised, &parsed.revised_opaque)
                .map_err(|error| Failure::Usage(format!("修复后行的外部区域不接受：{error}")))?;
            let sel = protocol::selection_of(profile, target);
            let before_findings = engine
                .audit(&before, &sel)
                .map_err(|error| Failure::Internal(format!("引擎运行失败：{error}")))?;
            let after_findings = engine
                .audit(&after, &sel)
                .map_err(|error| Failure::Internal(format!("引擎运行失败：{error}")))?;
            let named = named_of(&before_findings);
            let after_named = named_of(&after_findings);
            let verdict = accept(&Assessment {
                named: &named,
                before: &named,
                after: &after_named,
                before_text: before.chars(),
                after_text: after.chars(),
                before_external: before.external(),
                after_external: after.external(),
            });
            let row = VerifyOut {
                id: &parsed.id,
                outcome: outcome_name(verdict.outcome),
                findings: after_findings
                    .iter()
                    .map(|finding| FindingOut::of(finding, names))
                    .collect(),
            };
            protocol::emit(&row, out)
        },
    )
}

fn named_of(findings: &[Finding]) -> Vec<NamedDiagnostic> {
    findings
        .iter()
        .map(|finding| NamedDiagnostic::new(finding.rule().clone(), finding.span()))
        .collect()
}

fn outcome_name(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Cleared => "cleared",
        Outcome::Improved => "improved",
        Outcome::Worse => "worse",
    }
}
