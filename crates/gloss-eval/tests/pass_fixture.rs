//! 通过夹具（工作包 4.5，第一层）：门禁数据集的通过行与提示词模板的合法
//! 形态（中二十、英六），对生产判定器（核心库语言门的生产适配器）逐条复
//! 判——零违约是硬约束，此后每一条规则、区域或档案的改动都不得让任何一
//! 行出违约。零改动由批四的通道口径构造成立：弹窗档案的机械通道门槛字段
//! （auto_apply_min_authority）关着，门禁只判不改，判定入口不产修改；机
//! 械通道开启（工作包 5.1）后由机械产物合规性质另行锁定。判例正文按评测
//! 集口径属受控工件（模板合法形态与通过行不是敏感文本），随夹具入库。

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
        18,
        "16 zh + 2 en pass rows after the 4.5 revision (the straight-quote row \
         moved to the remedy dataset): {}",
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
        16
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
