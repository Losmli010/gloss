//! 装载链的代理定义夹具（工作包 9.2）：代理定义落点的恰一约束——零份与多
//! 份都在编译环拒绝，输出面恰一份由装载期成立；样本串即事实源，判据只看类
//! 型化错误，不碰内部状态。

use super::tests::{AGENT_DEF, legal_files};
use super::*;

#[test]
fn compile_stage_requires_exactly_one_agent_definition() {
    let mut files = legal_files();
    files.retain(|(path, _)| !path.starts_with("agents/"));
    let error = load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}")))
        .err()
        .unwrap_or_else(|| panic!("a pack without an agent definition must be rejected"));
    assert!(matches!(
        error.failure,
        PackFailure::AgentDefinition { count: 0 }
    ));
    let mut files = legal_files();
    files.push(("agents/second.md".to_owned(), AGENT_DEF.to_owned()));
    let error = load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}")))
        .err()
        .unwrap_or_else(|| panic!("a pack with two agent definitions must be rejected"));
    assert!(matches!(
        error.failure,
        PackFailure::AgentDefinition { count: 2 }
    ));
}
