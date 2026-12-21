//! 修复子命令（fix）：逐行修复——输入行进、改后行出，按输入行的身份回配。
//! 同一个闭环调用（normalize）多输出终稿与净变更：输出行带改后文本、终止
//! 态、轮数、净变更（规则号、原文起止、改前改后，坐标恒对输入行对齐）与剩
//! 余诊断——机械修不掉的语义诊断照常报出，交给编码代理按动作措辞接着修。行
//! 内任何形态问题（解析不出的数据行、未知字段、表外目标语言、越界或倒置的
//! 外部区域、不在包内的档案号、整篇标题标记）都是用法错，当场停止并退出六
//! 十四，已产出的行保留在流里；整篇只审计不修复，带标题标记的行走不到本子
//! 命令。引擎运行错误是内部错，退出二。输出按行落盘后立即冲刷，调用方可以
//! 按行消费；判例正文与选区内容不进错误消息。本子命令是显式选择的可选配
//! 方（仓库文档机械修复）的后端，不进任何门禁。

use gloss_plumb::engine::{Budget, CompiledRule, DEFAULT_MAX_ROUNDS, Engine};

use super::Failure;
use super::protocol::{self, CheckLine, FindingOut, FixOut};

pub fn run(
    args: &mut impl Iterator<Item = String>,
    rules: &'static [CompiledRule],
    engine: &Engine<'_>,
) -> Result<(), Failure> {
    protocol::scan_field_lines(args, engine, rules, "fix", |profile, names, line, out| {
        let parsed: CheckLine = serde_json::from_str(line)
            .map_err(|error| Failure::Usage(format!("输入行无法解析：{error}")))?;
        if !parsed.headings.is_empty() {
            return Err(Failure::Usage(
                "fix 只收字段行：整篇文档只审计不修复，标题标记请走 check".to_owned(),
            ));
        }
        let target = protocol::target_of(&parsed.target)?;
        let field = protocol::field_of(&parsed.text, &parsed.opaque)?;
        let sel = protocol::selection_of(profile, target);
        let outcome = engine
            .normalize(
                &field,
                &sel,
                Budget {
                    max_rounds: DEFAULT_MAX_ROUNDS,
                    max_chars: None,
                },
            )
            .map_err(|error| Failure::Internal(format!("引擎运行失败：{error}")))?;
        let row = FixOut {
            id: &parsed.id,
            text: outcome.text().iter().collect(),
            termination: termination_name(outcome.termination()),
            rounds: outcome.rounds(),
            edits: outcome.edits().iter().map(protocol::EditOut::of).collect(),
            findings: outcome
                .findings()
                .iter()
                .map(|finding| FindingOut::of(finding, names))
                .collect(),
        };
        protocol::emit(&row, out)
    })
}

fn termination_name(termination: gloss_plumb::engine::report::Termination) -> &'static str {
    match termination {
        gloss_plumb::engine::report::Termination::Converged => "converged",
        gloss_plumb::engine::report::Termination::Stalled => "stalled",
        gloss_plumb::engine::report::Termination::Exhausted => "exhausted",
    }
}
