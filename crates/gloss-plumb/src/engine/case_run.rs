//! 用例运行入口：规则自带用例的逐条运行——单规则隔离（只启用本条），
//! 守卫规则连被保护规则一起跑（保护区拦下的建议要真的在场才拦得住）；
//! 输入按用例文本取区域面（代码片段全域；文献区与比例区随各规则声明的
//! 避让面），显式点名方案随用例走。判据与命令行的用例子命令同一套
//! 运行入口，两处结果永远一致。

use super::field::Field;
use super::field::{ratio_spans, reference_block_spans};
use super::rule::{AvoidName, Budget, CompiledRule, RuleCase};
use super::run::{CaseResult, Engine, Selection, case_judged};
use crate::core::ids::RuleId;
use crate::r#match::TargetLang;

impl<'a> Engine<'a> {
    pub fn run_cases(&self, budget: Budget) -> Vec<CaseResult> {
        let mut out = Vec::new();
        for compiled in self.rules {
            for case in &compiled.cases {
                out.push(self.run_case(compiled, case, budget));
            }
        }
        out
    }

    fn run_case(&self, compiled: &CompiledRule, case: &RuleCase, budget: Budget) -> CaseResult {
        let lang = *compiled.rule.targets().first().unwrap_or(&TargetLang::Zh);
        let mut enabled: Vec<RuleId> = vec![compiled.rule.id().clone()];
        for peer in &compiled.protects {
            if self.compiled(peer).is_some() && !enabled.contains(peer) {
                enabled.push(peer.clone());
            }
        }
        let sel = Selection::field(lang, &enabled, &[]);
        let mut field = Field::of_case_text(&case.input);
        {
            let avoids = &compiled.constraints.avoids;
            let input_chars: Vec<char> = case.input.chars().collect();
            let mut extra = Vec::new();
            if avoids.contains(&AvoidName::RefsSpan) {
                extra.extend(reference_block_spans(&input_chars));
            }
            if avoids.contains(&AvoidName::Ratio) {
                extra.extend(ratio_spans(&input_chars));
            }
            field.extend_external(extra);
            field.sort_external();
        }
        let verdict = self.normalize_with(&field, &sel, budget, case.target_variant.as_deref());
        let (pass, detail) = match verdict {
            Ok(outcome) => {
                let delivered: String = outcome.text().iter().collect();
                match case_judged(case, &delivered) {
                    Some(failure) => (false, Some(failure)),
                    None => (true, None),
                }
            }
            Err(error) => (false, Some(error.to_string())),
        };
        CaseResult {
            rule: compiled.rule.id().clone(),
            case: case.name.clone(),
            pass,
            detail,
        }
    }
}
