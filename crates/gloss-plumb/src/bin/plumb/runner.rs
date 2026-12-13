//! 用例子命令（test）：规则自带用例的运行器——包内每条带用例的规则逐条运
//! 行，每条用例一行结果，末尾一行汇总。用例失败是包缺陷而不是运行环境问题，
//! 退出码二让脚本可感知；全部通过退出零。判据与持续集成的规则用例测试同一
//! 套运行入口（闭环层的逐条运行），两处结果永远一致。

use gloss_plumb::engine::{Budget, DEFAULT_MAX_ROUNDS, Engine};

use super::Failure;
use super::protocol::{CaseOut, CaseSummary};

pub fn run(engine: &Engine<'_>) -> Result<u8, Failure> {
    let budget = Budget {
        max_rounds: DEFAULT_MAX_ROUNDS,
        max_chars: None,
    };
    let results = engine.run_cases(budget);
    let mut out = std::io::stdout().lock();
    for result in &results {
        let row = CaseOut {
            rule: result.rule.as_str(),
            case: &result.case,
            pass: result.pass,
            detail: result.detail.as_deref(),
        };
        emit(&row, &mut out)?;
    }
    let failed = results.iter().filter(|result| !result.pass).count();
    let summary = CaseSummary {
        cases: results.len(),
        failed,
    };
    emit(&summary, &mut out)?;
    if failed > 0 {
        return Err(Failure::Internal(format!(
            "规则用例失败 {failed} 条，判据见结果行"
        )));
    }
    Ok(0)
}

fn emit(row: &impl serde::Serialize, out: &mut impl std::io::Write) -> Result<(), Failure> {
    let mut line = serde_json::to_string(row)
        .map_err(|error| Failure::Internal(format!("输出行无法序列化：{error}")))?;
    line.push('\n');
    out.write_all(line.as_bytes())
        .map_err(|error| Failure::Internal(format!("输出写入失败：{error}")))?;
    out.flush()
        .map_err(|error| Failure::Internal(format!("输出写入失败：{error}")))?;
    Ok(())
}
