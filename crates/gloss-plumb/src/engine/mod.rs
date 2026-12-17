//! 闭环层的应用与报告面：消费裁决层已证不相交的判定，倒序回放落出终稿，
//! 建终稿系到原文系的原点映射，装配终止态、终稿、净变更、诊断、放弃清单与
//! 轮数六件的运行报告；运行入口（工作包 2.4）在本层收口——单轮审计与不动
//! 点闭环两个公开入口，连同运行面类型（已编译的规则、档案、产出与用例），
//! 从装载边界层编译环取得类型、从匹配层取得命中、从裁决层取得判定。除纯词
//! 汇层、结构层、匹配层、上下文谓词与裁决层外不依赖任何层；不写日志、不读
//! 时钟、不取随机数、不做输入输出，一切异常都是返回值。

pub mod apply;
mod case_run;
pub mod field;
pub mod fold;
pub mod normalize;
pub mod origin;
pub mod report;
pub mod rule;
pub mod run;

#[cfg(test)]
mod samples;

pub use crate::core::weight::Severity;
pub use crate::r#match::TargetLang;
pub use field::{Field, FieldError};
pub use report::Finding;
pub use report::RunOutcome;
pub use rule::{
    AvoidName, Budget, CompiledConstraints, CompiledEmit, CompiledProfile, CompiledRule, Guide,
    NormalizeName, PreferByName, RuleCase, Status,
};
pub use run::{CaseResult, DEFAULT_MAX_ROUNDS, Engine, RunError, Selection};
