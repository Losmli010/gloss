//! 规则级差分运行器：门禁数据集逐条登记的期望规则号集合，对生产适配器
//! （核心库语言门）逐条复判比对——命中、缺失与多余按条目列差分清单，规则
//! 级期望与判定数对账成表（类别级指标保留在精度召回轨，本轨便于归因）。
//! 判定消费与生产同一入口：规则号清单经核心库语言门的规则级审计出口取数，
//! 任务契约类违约以任务行标签参与集合。数据集是受控工件：放行行登记空集、
//! 违例行登记全等集合，加载期对称校验在门禁数据集装载里，本轨只管比对。

use std::collections::{BTreeMap, BTreeSet};

use gloss_core::lang_gate;

use crate::gate::{GateCase, case_payload};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RuleDiffRow {
    pub id: String,
    pub expected: Vec<String>,
    pub actual: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RuleMetrics {
    pub rule: String,
    pub expected: usize,
    pub predicted: usize,
    pub true_positives: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RuleDiffReport {
    pub cases: usize,
    pub matched: usize,
    pub rows: Vec<RuleDiffRow>,
    pub rule_metrics: Vec<RuleMetrics>,
}

impl RuleDiffReport {
    pub fn is_clean(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn rule_precision(&self) -> Option<f64> {
        let predicted: usize = self.rule_metrics.iter().map(|m| m.predicted).sum();
        let hits: usize = self.rule_metrics.iter().map(|m| m.true_positives).sum();
        (predicted > 0).then(|| hits as f64 / predicted as f64)
    }

    pub fn rule_recall(&self) -> Option<f64> {
        let expected: usize = self.rule_metrics.iter().map(|m| m.expected).sum();
        let hits: usize = self.rule_metrics.iter().map(|m| m.true_positives).sum();
        (expected > 0).then(|| hits as f64 / expected as f64)
    }

    pub fn render_markdown(&self) -> String {
        let mut out = String::from("\n## 规则级差分（登记规则号集合对生产适配器）\n\n");
        out.push_str("| 条目 | 期望 | 判定 | 命中 |\n| --- | --- | --- | --- |\n");
        for metrics in &self.rule_metrics {
            out.push_str(&format!(
                "| {} | {} | {} | {} |\n",
                metrics.rule, metrics.expected, metrics.predicted, metrics.true_positives
            ));
        }
        out.push_str(&format!(
            "\n条目全等：{}/{}\n\n规则级精确率：{}\n\n规则级召回率：{}\n",
            self.matched,
            self.cases,
            ratio(self.rule_precision()),
            ratio(self.rule_recall()),
        ));
        if !self.rows.is_empty() {
            out.push_str("\n| 差分条目 | 期望集合 | 判定集合 |\n| --- | --- | --- |\n");
            for row in &self.rows {
                out.push_str(&format!(
                    "| {} | {} | {} |\n",
                    row.id,
                    row.expected.join(", "),
                    row.actual.join(", ")
                ));
            }
        }
        out
    }
}

fn ratio(value: Option<f64>) -> String {
    match value {
        Some(value) => format!("{value:.3}"),
        None => "—（分母为零）".to_owned(),
    }
}

pub fn run_rule_diff(cases: &[GateCase]) -> RuleDiffReport {
    let mut tally: BTreeMap<String, [usize; 3]> = BTreeMap::new();
    let mut rows = Vec::new();
    let mut matched = 0usize;
    for case in cases {
        let (input, outcome) = case_payload(case.kind, &case.text, &case.note, &case.structured);
        let actual: BTreeSet<String> =
            lang_gate::check_rule_ids(case.kind, &case.target, &input, &outcome)
                .into_iter()
                .collect();
        let expected: BTreeSet<String> = case.rules.iter().cloned().collect();
        for rule in &expected {
            let slot = tally.entry(rule.clone()).or_default();
            slot[0] += 1;
            if actual.contains(rule) {
                slot[2] += 1;
            }
        }
        for rule in &actual {
            tally.entry(rule.clone()).or_default()[1] += 1;
        }
        if expected == actual {
            matched += 1;
        } else {
            rows.push(RuleDiffRow {
                id: case.id.clone(),
                expected: expected.into_iter().collect(),
                actual: actual.into_iter().collect(),
            });
        }
    }
    let rule_metrics = tally
        .into_iter()
        .map(|(rule, slot)| RuleMetrics {
            rule,
            expected: slot[0],
            predicted: slot[1],
            true_positives: slot[2],
        })
        .collect();
    RuleDiffReport {
        cases: cases.len(),
        matched,
        rows,
        rule_metrics,
    }
}

#[cfg(test)]
mod tests {
    use gloss_core::lang_gate::LangCategory;
    use gloss_core::model::Lang;
    use gloss_core::task::{OutcomeStructured, TaskKind};

    use super::{RuleDiffRow, run_rule_diff};
    use crate::gate::GateCase;

    fn case(id: &str, expect_violate: bool, note: &str, rules: &[&str]) -> GateCase {
        GateCase {
            id: id.to_owned(),
            kind: TaskKind::TranslateWord,
            target: Lang::Zh,
            text: "gloss".to_owned(),
            note: note.to_owned(),
            structured: OutcomeStructured::WordCard {
                phonetic: None,
                examples: Vec::new(),
            },
            expect_violate,
            categories: if expect_violate {
                vec![LangCategory::ForeignRun]
            } else {
                Vec::new()
            },
            rules: rules.iter().map(|rule| (*rule).to_owned()).collect(),
        }
    }

    #[test]
    fn rule_diff_rows_report_missing_and_extra_sets() {
        let cases = [
            case(
                "full-agree",
                true,
                "这个 english 混进来了。",
                &["C5-034.mixed.bare-latin-annotate"],
            ),
            case(
                "over-registered",
                true,
                "干净的一句话。",
                &["C5-034.mixed.bare-latin-annotate"],
            ),
            case("under-registered", true, "这个 english 混进来了。", &[]),
            case("pass-stays-empty", false, "干净的一句话。", &[]),
        ];
        let report = run_rule_diff(&cases);
        assert_eq!(report.cases, 4);
        assert_eq!(report.matched, 2);
        assert_eq!(
            report.rows,
            vec![
                RuleDiffRow {
                    id: "over-registered".to_owned(),
                    expected: vec!["C5-034.mixed.bare-latin-annotate".to_owned()],
                    actual: Vec::new(),
                },
                RuleDiffRow {
                    id: "under-registered".to_owned(),
                    expected: Vec::new(),
                    actual: vec!["C5-034.mixed.bare-latin-annotate".to_owned()],
                },
            ],
            "a missing registration and an extra registration each get a row"
        );
        let rendered = report.render_markdown();
        assert!(rendered.contains("差分条目"), "{rendered}");
        assert!(rendered.contains("over-registered"), "{rendered}");
    }

    #[test]
    fn committed_dataset_rule_sets_equal_the_production_gate() {
        let cases = crate::gate::load_gate_cases(crate::assets::LANG_GATE_DATASET)
            .expect("the shipped dataset must load");
        let report = run_rule_diff(&cases);
        assert!(
            report.is_clean(),
            "every registered rule set must equal the production gate: {}",
            report.render_markdown()
        );
        assert_eq!(
            report.rule_precision(),
            Some(1.0),
            "the gate never fires unregistered rules: {}",
            report.render_markdown()
        );
        assert_eq!(
            report.rule_recall(),
            Some(1.0),
            "every registered rule fires: {}",
            report.render_markdown()
        );
        let bare_latin = report
            .rule_metrics
            .iter()
            .find(|m| m.rule == "C5-034.mixed.bare-latin-annotate")
            .expect("the bare-latin rule is tallied");
        assert!(
            bare_latin.expected >= 4 && bare_latin.expected == bare_latin.true_positives,
            "the repeated rule tallies all its registrations: {bare_latin:?}"
        );
    }
}
