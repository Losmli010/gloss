//! 用例运行入口：规则自带用例的逐条运行——单规则隔离（只启用本条），
//! 守卫规则连被保护规则一起跑（保护区拦下的建议要真的在场才拦得住）；
//! 输入按用例文本取区域面（代码片段全域；文献区与比例区随各规则声明的
//! 避让面，区域面扩展收在（extend_case_regions）一体折算），显式点名方案随用例走。文档作用面的规则走整篇审计路径（用例
//! 文本即整篇，无适配器标记），只报不落地；判据与命令行的用例子命令同一套
//! 运行入口，两处结果永远一致。

use super::document::Structured;
use super::field::Field;
use super::field::{ratio_spans, reference_block_spans};
use super::rule::{AvoidName, Budget, CompiledRule, RuleCase};

use super::report::Finding;
use super::run::{CaseResult, Engine, Selection};
use crate::core::ids::RuleId;
use crate::r#match::{Scope, TargetLang};

fn extend_case_regions(field: &mut Field, avoids: &[AvoidName], input: &str) {
    let input_chars: Vec<char> = input.chars().collect();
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
        let sel = Selection::field(lang, &enabled, &[], None);
        let mut field = Field::of_case_text(&case.input);
        extend_case_regions(&mut field, &compiled.constraints.avoids, &case.input);
        if matches!(compiled.rule.scope(), Scope::Document | Scope::Refs) {
            let doc = Structured::plain(field);
            let (pass, detail) = match self.audit_document(&doc, &sel) {
                Ok(findings) => match case_judged(case, &case.input, &findings) {
                    Some(failure) => (false, Some(failure)),
                    None => (true, None),
                },
                Err(error) => (false, Some(error.to_string())),
            };
            return CaseResult {
                rule: compiled.rule.id().clone(),
                case: case.name.clone(),
                pass,
                detail,
            };
        }
        let verdict = self.normalize_with(&field, &sel, budget, case.target_variant.as_deref());
        let (pass, detail) = match verdict {
            Ok(outcome) => {
                let delivered: String = outcome.text().iter().collect();
                match case_judged(case, &delivered, outcome.findings()) {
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

pub(super) fn case_judged(
    case: &RuleCase,
    delivered: &str,
    findings: &[Finding],
) -> Option<String> {
    let pass = match &case.expect {
        Some(expect) => delivered == expect,
        None => delivered == case.input,
    };
    if !pass {
        return Some(format!(
            "expected {}, delivered {}",
            case.expect.as_deref().unwrap_or("no change"),
            delivered
        ));
    }
    let diagnostics = findings.iter().filter(|finding| finding.advisory()).count();
    match case.expect_diagnostics {
        Some(want) if diagnostics != want => {
            Some(format!("expected {want} diagnostics, got {diagnostics}"))
        }
        _ => None,
    }
}
