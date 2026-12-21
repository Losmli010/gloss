//! 审计子命令（check）：逐行审计——输入行进、发现行出，按输入行的身份回
//! 配。目标语言、外部区域与整篇标题标记随行携带，档案号由旗标（--profile）
//! 指定并在首行前解析；标题标记非空或档案声明文档作用面的行走整篇审计路径，
//! 其余行走字段路径。行内任何形态问题（解析不出的数据行、未知字段、表外目
//! 标语言、越界或倒置的外部区域与标题标记、不在包内的档案号）都是用法错，
//! 当场停止并退出六十四，已产出的行保留在流里。引擎运行错误是内部错，退出
//! 二。输出按行落盘后立即冲刷，调用方可以按行消费；判例正文与选区内容不进
//! 错误消息。

use gloss_plumb::engine::{CompiledRule, Engine, Structured};

use super::Failure;
use super::protocol::{self, CheckLine, CheckOut, FindingOut};

pub fn run(
    args: &mut impl Iterator<Item = String>,
    rules: &'static [CompiledRule],
    engine: &Engine<'_>,
) -> Result<(), Failure> {
    protocol::scan_field_lines(args, engine, rules, "check", |profile, names, line, out| {
        let parsed: CheckLine = serde_json::from_str(line)
            .map_err(|error| Failure::Usage(format!("输入行无法解析：{error}")))?;
        let target = protocol::target_of(&parsed.target)?;
        let field = protocol::field_of(&parsed.text, &parsed.opaque)?;
        let sel = protocol::selection_of(profile, target);
        let findings = if parsed.headings.is_empty()
            && !profile
                .scopes
                .contains(&gloss_plumb::r#match::Scope::Document)
        {
            engine
                .audit(&field, &sel)
                .map_err(|error| Failure::Internal(format!("引擎运行失败：{error}")))?
        } else {
            let doc = Structured::with_headings(field, &parsed.headings)
                .map_err(|error| Failure::Usage(format!("输入行的标题标记不接受：{error}")))?;
            engine
                .audit_document(&doc, &sel)
                .map_err(|error| Failure::Internal(format!("引擎运行失败：{error}")))?
        };
        let row = CheckOut {
            id: &parsed.id,
            findings: findings
                .iter()
                .map(|finding| FindingOut::of(finding, names))
                .collect(),
        };
        protocol::emit(&row, out)
    })
}
