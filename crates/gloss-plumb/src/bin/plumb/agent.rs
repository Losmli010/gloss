//! 代理子命令（agent）：打印修复代理的定义，给编码代理照做。定义住规范包
//! 的代理定义落点，与规则、引导在同一个提交里演进，随二进制同版分发——输
//! 出即包内原文的逐字节转储，接标准输出，没有输入面，不读标准输入。定义的
//! 份数在装载链已核恰一份，缺份走不到这里；输出写不进标准输出是内部错，退
//! 出二。判例正文与选区内容不进错误消息。

use std::io;
use std::io::Write as _;

use gloss_plumb::pack::CompiledPack;

use super::Failure;

pub fn run(pack: &CompiledPack) -> Result<(), Failure> {
    let (_, text) = pack
        .agent_definition()
        .ok_or_else(|| Failure::Internal("嵌入包没有代理定义".to_owned()))?;
    let mut out = io::stdout().lock();
    out.write_all(text.as_bytes())
        .map_err(|error| Failure::Internal(format!("输出写入失败：{error}")))?;
    out.flush()
        .map_err(|error| Failure::Internal(format!("输出写入失败：{error}")))?;
    Ok(())
}
