//! 通过夹具（工作包 4.5，第一层）：门禁数据集的通过行与提示词模板的合法
//! 形态（中二十、英六），对生产判定器（核心库语言门的生产适配器）逐条复
//! 判——零违约是硬约束，此后每一条规则、区域或档案的改动都不得让任何一
//! 行出违约。机械通道开启（第五批）后判定入口落地门槛内与逐字符归一修
//! 正：两行原违约行（半角逗号、全角字母数字）因闭环落地改登记为通过行，
//! 通过行断言从此也锁“可修复判例落地后零诊断”；零改动由机械产物合规性质
//! 另行锁定。判例正文按评测集口径属受控工件（模板合法形态与通过行不是敏
//! 感文本），随夹具入库。

use gloss_core::lang_gate;
use gloss_core::model::Lang;
use gloss_core::task::TaskKind;

use gloss_eval::gate::{GateCase, load_gate_cases};
use gloss_eval::gold::adapter_judge;

const PASS_FORMS_DATASET: &str = include_str!("../datasets/lang_gate_pass_forms.jsonl");

fn expect_clean(case: &GateCase, wherefrom: &str) {
    let violations = adapter_judge(
        case.kind,
        case.target,
        &case.text,
        &case.note,
        &case.structured,
    );
    assert!(
        violations.is_empty(),
        "{wherefrom}/{} must stay clean under the production gate: {:?}",
        case.id,
        violations
            .iter()
            .map(|violation| (violation.field, violation.category.rule_id()))
            .collect::<Vec<_>>()
    );
    let (input, outcome) = payload_of(case);
    let rule_ids = lang_gate::check_rule_ids(case.kind, &case.target, &input, &outcome);
    assert!(
        rule_ids.is_empty(),
        "{wherefrom}/{} must name no rule: {rule_ids:?}",
        case.id
    );
}

fn payload_of(case: &GateCase) -> (gloss_core::task::TaskInput, gloss_core::task::TaskOutcome) {
    (
        gloss_core::task::TaskInput::Text {
            text: case.text.clone(),
        },
        gloss_core::task::TaskOutcome {
            kind: case.kind,
            note: case.note.clone(),
            structured: case.structured.clone(),
            degraded: false,
            lang_violations: Vec::new(),
        },
    )
}

#[test]
fn dataset_pass_rows_hold_zero_diagnostics_under_the_production_gate() {
    let cases = load_gate_cases(gloss_eval::assets::LANG_GATE_DATASET)
        .expect("the shipped gate dataset must load");
    let passing: Vec<&GateCase> = cases.iter().filter(|case| !case.expect_violate).collect();
    assert_eq!(
        passing.len(),
        20,
        "17 zh + 3 en pass rows after the 5.1 revision (the halfwidth comma and \
         fullwidth letter rows became pass rows: the mechanical channel fixes \
         them, and the straight-quote row stays in the remedy dataset): {}",
        passing
            .iter()
            .map(|case| case.id.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    assert_eq!(
        passing
            .iter()
            .filter(|case| case.target == Lang::Zh)
            .count(),
        17
    );
    for case in &passing {
        expect_clean(case, "gate dataset");
    }
}

#[test]
fn template_legal_forms_hold_zero_diagnostics_under_the_production_gate() {
    let cases =
        load_gate_cases(PASS_FORMS_DATASET).expect("the shipped pass-form dataset must load");
    assert_eq!(cases.len(), 26, "20 zh + 6 en template legal forms");
    assert_eq!(
        cases.iter().filter(|case| case.target == Lang::Zh).count(),
        20
    );
    assert_eq!(
        cases.iter().filter(|case| case.target == Lang::En).count(),
        6
    );
    for case in &cases {
        assert!(
            !case.expect_violate,
            "a pass form never expects a violation"
        );
        expect_clean(case, "pass forms");
    }
    let kinds: std::collections::BTreeSet<_> = cases.iter().map(|case| case.kind).collect();
    for kind in [
        TaskKind::TranslateWord,
        TaskKind::TranslateSentence,
        TaskKind::ExplainCode,
        TaskKind::General,
    ] {
        assert!(
            kinds.contains(&kind),
            "the forms cover every popup task kind: {kinds:?}"
        );
    }
}
