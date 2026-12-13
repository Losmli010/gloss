//! 编译期嵌入：规范包随二进制走，装载链在首次使用时把原文走成已编译的包。
//! 清单由构建脚本生成——包目录是唯一事实源，构建时枚举规则、事实表与档案
//! 三类落点，产出的清单随源码编译进来；目录里增删文件重跑构建即更新，没有
//! 第二份要维护的清单。嵌入包的装载失败是构建期缺陷漏网：错误类型与装载链
//! 一致，带文件与字段，消费方按有痕降级处理（设计 6.2 的失败模式表）。

use std::sync::OnceLock;

use super::error::PackError;
use super::{CompiledPack, RawPack};

include!(concat!(env!("OUT_DIR"), "/pack_manifest.rs"));

static EMBEDDED: OnceLock<Result<&'static CompiledPack, &'static PackError>> = OnceLock::new();

pub fn embedded() -> Result<&'static CompiledPack, &'static PackError> {
    *EMBEDDED.get_or_init(|| match load_embedded() {
        Ok(pack) => Ok(Box::leak(Box::new(pack))),
        Err(error) => Err(Box::leak(Box::new(error))),
    })
}

fn load_embedded() -> Result<CompiledPack, PackError> {
    let raw = RawPack::try_new(
        PACK_MANIFEST
            .iter()
            .map(|(path, text)| ((*path).to_owned(), (*text).to_owned()))
            .collect(),
    )?;
    super::load(raw)
}
