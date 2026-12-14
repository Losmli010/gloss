//! 规则自带用例的持续集成测试（第一层，进程内）：嵌入包逐条运行全部规则
//! 用例，判据与命令行的用例子命令同一套运行入口（闭环层的逐条运行），两处
//! 结果永远一致。迁移来的字段族用例随本测试全量入门槛——单条失败即红，判
//! 据细节看用例行（命令行的同名子命令可复跑单包）。

use gloss_plumb::engine::{Budget, DEFAULT_MAX_ROUNDS, Engine};

#[test]
fn every_pack_rule_case_passes_and_the_corpus_is_seeded() {
    let pack =
        gloss_plumb::pack::embedded().unwrap_or_else(|error| panic!("嵌入包必须装载：{error}"));
    let engine = Engine::new(pack.rules(), pack.profiles(), pack.sheets());
    let budget = Budget {
        max_rounds: DEFAULT_MAX_ROUNDS,
        max_chars: None,
    };
    let results = engine.run_cases(budget);
    assert!(
        results.len() >= 1_000,
        "字段族迁入后用例总量应过千，实得 {}",
        results.len()
    );
    let failed: Vec<&gloss_plumb::engine::CaseResult> =
        results.iter().filter(|result| !result.pass).collect();
    assert!(
        failed.is_empty(),
        "规则用例失败 {} 条（总 {} 条）：{}",
        failed.len(),
        results.len(),
        failed
            .iter()
            .map(|result| format!(
                "{}::{} — {}",
                result.rule.as_str(),
                result.case,
                result.detail.as_deref().unwrap_or_default()
            ))
            .collect::<Vec<_>>()
            .join("；")
    );
}

#[test]
fn field_family_rules_are_seeded_from_the_migration() {
    let pack =
        gloss_plumb::pack::embedded().unwrap_or_else(|error| panic!("嵌入包必须装载：{error}"));
    let field_rules = pack
        .rules()
        .iter()
        .filter(|rule| rule.category != "custom")
        .count();
    assert!(
        field_rules >= 160,
        "字段族规则应成规模入库（c1/c2/c3/c5 合计 163 条），实得 {field_rules}"
    );
    for family in [
        "c1-character",
        "c2-punctuation",
        "c3-numeral",
        "c5-mixed-text",
    ] {
        let count = pack
            .rules()
            .iter()
            .filter(|rule| {
                rule.rule.id().as_str().starts_with(
                    &family[0..2]
                        .replace("c1", "C1")
                        .replace("c2", "C2")
                        .replace("c3", "C3")
                        .replace("c5", "C5"),
                )
            })
            .count();
        assert!(count > 0, "{family} 的规则不应为空");
    }
}
