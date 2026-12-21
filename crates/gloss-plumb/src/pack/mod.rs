//! 装载边界层：规范包的反序列化、校验、编译与编译期嵌入，是单向装载链
//! （原文、已解析、已校验、已编译）的落点，引擎只认已编译的包。装载是一
//! 次单向的状态跃迁，每一步只认上一步的产物——原文（带路径的文本清单）→
//! 已解析（线格式合法、未知字段拒绝）→ 已校验（引用不悬空、映射不成环、
//! 档案不越权）→ 已编译（匹配器就绪、字符归类底座就绪、指纹已算）；链上
//! 任何一步失败都是带文件与字段的类型化错误，不放异常穿出装载边界。编译
//! 期嵌入的是原文，首次使用时走完整条链（清单由构建脚本从包目录生成，包
//! 目录是唯一事实源）；规则自带用例不在装载期跑——那是命令行与持续集成
//! 的事。本层不写日志、不读时钟、不取随机数、不做输入输出，一切异常都是
//! 返回值。

mod bodies;
mod compile;
mod document_bodies;
mod embed;
mod emit;
mod emit_shape;
mod error;
mod fact_source;
mod fingerprint;
mod parse;
mod profile_source;
mod raw;
mod rule_shape;
mod rule_source;
mod sheets;
mod validate;

pub use compile::CompiledPack;
pub use embed::embedded;
pub use error::{PackError, PackFailure, ProfileRefusal};
pub use parse::{FactFile, ParsedPack, ProfileFile, RuleFile};
pub use raw::RawPack;
pub use rule_source::{
    AuthorityName, AvoidName, MatchKindName, NormalizeName, PreferByName, RangeKindName, ScopeName,
    SeverityName, Status, TargetName,
};
pub use validate::ValidatedPack;

pub fn load(raw: RawPack) -> Result<CompiledPack, PackError> {
    compile::compile(validate::validate(parse::parse(raw)?)?)
}

#[cfg(test)]
mod agent_tests;

#[cfg(test)]
mod document_tests;

#[cfg(test)]
mod guide_tests;

#[cfg(test)]
mod tests;
