//! 审计子命令（check）：逐行审计——输入行进、发现行出，按输入行的身份回
//! 配。目标语言、外部区域与整篇标题标记随行携带，档案号由旗标（--profile）
//! 指定并在首行前解析；标题标记非空或档案声明文档作用面的行走整篇审计路径，
//! 其余行走字段路径。行内任何形态问题（解析不出的数据行、未知字段、表外目
//! 标语言、越界或倒置的外部区域与标题标记、不在包内的档案号）都是用法错，
//! 当场停止并退出六十四，已产出的行保留在流里。引擎运行错误是内部错，退出
//! 二。输出按行落盘后立即冲刷，调用方可以按行消费；判例正文与选区内容不进
//! 错误消息。

use std::io::{self, BufRead, Write};

use gloss_plumb::engine::{Engine, Field, Selection, Structured, TargetLang};

use super::Failure;
use super::protocol::{CheckLine, CheckOut, FindingOut};

pub fn run(args: &mut impl Iterator<Item = String>, engine: &Engine<'_>) -> Result<(), Failure> {
    let profile_id = profile_id(args)?;
    let profile = engine
        .profile(&profile_id)
        .ok_or_else(|| Failure::Usage(format!("档案不在包内：{profile_id}")))?;
    let stdin = io::stdin();
    let mut out = io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line.map_err(|error| Failure::Internal(format!("输入读取失败：{error}")))?;
        if line.trim().is_empty() {
            continue;
        }
        let parsed: CheckLine = serde_json::from_str(&line)
            .map_err(|error| Failure::Usage(format!("输入行无法解析：{error}")))?;
        let target = TargetLang::parse(&parsed.target)
            .map_err(|error| Failure::Usage(format!("输入行的目标语言不接受：{error}")))?;
        let field = Field::with_opaque(&parsed.text, &parsed.opaque)
            .map_err(|error| Failure::Usage(format!("输入行的外部区域不接受：{error}")))?;
        let sel = Selection::field(
            target,
            &profile.enabled,
            &profile.advised,
            profile.threshold,
        );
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
            findings: findings.iter().map(FindingOut::of).collect(),
        };
        emit(&row, &mut out)?;
    }
    Ok(())
}

fn profile_id(args: &mut impl Iterator<Item = String>) -> Result<String, Failure> {
    let flag = args
        .next()
        .ok_or_else(|| Failure::Usage("check 需要 --profile <档案号>".to_owned()))?;
    match flag.strip_prefix("--profile=") {
        Some(value) => Ok(value.to_owned()),
        None if flag == "--profile" => args
            .next()
            .ok_or_else(|| Failure::Usage("--profile 需要一个档案号".to_owned())),
        None => Err(Failure::Usage(format!("未知旗标：{flag}"))),
    }
}

fn emit(row: &CheckOut<'_>, out: &mut impl Write) -> Result<(), Failure> {
    let mut line = serde_json::to_string(row)
        .map_err(|error| Failure::Internal(format!("输出行无法序列化：{error}")))?;
    line.push('\n');
    out.write_all(line.as_bytes())
        .map_err(|error| Failure::Internal(format!("输出写入失败：{error}")))?;
    out.flush()
        .map_err(|error| Failure::Internal(format!("输出写入失败：{error}")))?;
    Ok(())
}
