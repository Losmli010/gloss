//! 指纹子命令（fingerprint）：打印包指纹一行——对嵌入包原文计的整数折叠摘
//! 要，十六位小写十六进制。缓存与差分以指纹对齐包的版本；指纹只回答包变没
//! 变，不承担防碰撞与防伪造的安全职责。

use std::io::{self, Write};

use gloss_plumb::pack::CompiledPack;

use super::Failure;
use super::protocol::FingerprintOut;

pub fn run(pack: &CompiledPack) -> Result<(), Failure> {
    let row = FingerprintOut {
        fingerprint: format!("{:016x}", pack.fingerprint()),
    };
    let mut line = serde_json::to_string(&row)
        .map_err(|error| Failure::Internal(format!("输出行无法序列化：{error}")))?;
    line.push('\n');
    let mut out = io::stdout().lock();
    out.write_all(line.as_bytes())
        .map_err(|error| Failure::Internal(format!("输出写入失败：{error}")))?;
    out.flush()
        .map_err(|error| Failure::Internal(format!("输出写入失败：{error}")))?;
    Ok(())
}
