//! 纪律段与门禁的对账（工作包 4.5，第一层）：目标语言与体例段逐句登记成
//! “句子、正例、反例”，数据文件是对账登记（reconciliation.toml）；正例过
//! 生产语言门零违约、反例必被判；句子与两份模板（中英各一）逐字对账，模
//! 板多出未登记的纪律句或登记句从模板消失都红——纪律段不再手写规范事实，
//! 条款随档案与规则走。数据是提示词资产（模板合法形态，非敏感文本）。

use serde::Deserialize;

use gloss_core::lang_gate;
use gloss_core::model::Lang;
use gloss_core::task::{OutcomeStructured, TaskInput, TaskKind, TaskOutcome};

const ZH_TEMPLATE: &str = include_str!("../prompts/zh/target_lang.md");
const EN_TEMPLATE: &str = include_str!("../prompts/en/target_lang.md");
const RECONCILIATION: &str = include_str!("../prompts/discipline/reconciliation.toml");

#[derive(Deserialize)]
struct Reconciliation {
    entry: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    zh: String,
    en: String,
    task: TaskKind,
    target: Lang,
    positive: String,
    negative: String,
}

fn template_bullets(text: &str) -> Vec<&str> {
    text.lines()
        .filter_map(|line| line.strip_prefix("- "))
        .collect()
}

fn violations(task: TaskKind, target: &Lang, note: &str) -> Vec<String> {
    let structured = match task {
        TaskKind::TranslateWord => OutcomeStructured::WordCard {
            phonetic: None,
            examples: Vec::new(),
        },
        _ => OutcomeStructured::Plain {
            examples: Vec::new(),
        },
    };
    let outcome = TaskOutcome {
        kind: task,
        note: note.to_owned(),
        structured,
        degraded: false,
        lang_violations: Vec::new(),
    };
    lang_gate::check(
        task,
        target,
        &TaskInput::Text {
            text: String::new(),
        },
        &outcome,
    )
    .into_iter()
    .map(|violation| violation.category.rule_id().to_owned())
    .collect()
}

#[test]
fn every_discipline_sentence_is_registered_for_both_templates() {
    let reconciliation: Reconciliation =
        toml::from_str(RECONCILIATION).expect("the reconciliation data parses");

    let zh_bullets = template_bullets(ZH_TEMPLATE);
    let en_bullets = template_bullets(EN_TEMPLATE);
    for entry in &reconciliation.entry {
        assert!(
            zh_bullets.iter().any(|bullet| *bullet == entry.zh),
            "the registered sentence must be a zh template bullet, verbatim: {}",
            entry.zh
        );
        assert!(
            en_bullets.iter().any(|bullet| *bullet == entry.en),
            "the registered sentence must be an en template bullet, verbatim: {}",
            entry.en
        );
    }
    let registered_zh: std::collections::BTreeSet<&str> = reconciliation
        .entry
        .iter()
        .map(|entry| entry.zh.as_str())
        .collect();
    let registered_en: std::collections::BTreeSet<&str> = reconciliation
        .entry
        .iter()
        .map(|entry| entry.en.as_str())
        .collect();
    for bullet in &zh_bullets {
        assert!(
            registered_zh.contains(bullet),
            "every zh discipline sentence must be registered, missing: {bullet}"
        );
    }
    for bullet in &en_bullets {
        assert!(
            registered_en.contains(bullet),
            "every en discipline sentence must be registered, missing: {bullet}"
        );
    }
    assert_eq!(
        registered_zh.len(),
        reconciliation.entry.len(),
        "one registration per sentence, no duplicates"
    );
}

#[test]
fn registered_positives_pass_and_negatives_get_flagged() {
    let reconciliation: Reconciliation =
        toml::from_str(RECONCILIATION).expect("the reconciliation data parses");
    for entry in &reconciliation.entry {
        let positive = violations(entry.task, &entry.target, &entry.positive);
        assert!(
            positive.is_empty(),
            "a discipline-legal reply must pass the production gate: {} → {positive:?}",
            entry.zh
        );
        let negative = violations(entry.task, &entry.target, &entry.negative);
        assert!(
            !negative.is_empty(),
            "a reply violating the sentence must be flagged: {} → clean",
            entry.zh
        );
    }
}
