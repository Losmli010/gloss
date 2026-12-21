//! 报告：闭环一次运行的产物六件——终止态、终稿、净变更、诊断、放弃清单与
//! 轮数。终止态三选一：收敛（本轮无候选）、停滞（有候选但裁决为空或应用后
//! 文本未变——规则缺陷）、耗尽（跑满轮数仍在改——疑似规则环）；轮数上限
//! 保证终止是平凡的全函数，幂等是经验性质，归性质测试与语料背书。装配只
//! 认裁决层已证不相交的判定，终稿由倒序回放落出，同输入两次装配逐位相同；
//! 遇停滞或耗尽时整体作废机械修正、退回原文、只报诊断是生产侧的取舍，报告
//! 如实携带发生了什么，不代行取舍。发现（只报与落定修正的统一呈现面）与
//! 排序也住本件：发现按起点、终点、规则号排序，排序是全函数。

use super::apply::{ApplyError, NetChange, apply};
use super::compose::AppliedChange;
use super::rule::CompiledRule;
use crate::core::ids::RuleId;
use crate::core::span::Span;
use crate::core::weight::Severity;
use crate::r#match::TargetLang;
use crate::solve::{Diagnostic, Relinquished, Verdict};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub(super) rule: RuleId,
    pub(super) span: Span,
    severity: Severity,
    advisory: bool,
    category: String,
    action: Option<String>,
}

impl Finding {
    pub(crate) fn report(
        compiled: &CompiledRule,
        span: Span,
        lang: TargetLang,
        advisory: bool,
    ) -> Self {
        Self {
            rule: compiled.rule.id().clone(),
            span,
            severity: compiled.severity,
            advisory,
            category: compiled.category.clone(),
            action: compiled
                .guide
                .as_ref()
                .map(|guide| guide.action(lang).to_owned()),
        }
    }

    pub fn rule(&self) -> &RuleId {
        &self.rule
    }

    pub fn span(&self) -> Span {
        self.span
    }

    pub fn start(&self) -> usize {
        self.span.start()
    }

    pub fn end(&self) -> usize {
        self.span.end()
    }

    pub fn severity(&self) -> Severity {
        self.severity
    }

    pub fn advisory(&self) -> bool {
        self.advisory
    }

    pub fn category(&self) -> &str {
        &self.category
    }

    pub fn action(&self) -> Option<&str> {
        self.action.as_deref()
    }
}

pub(super) fn order(findings: Vec<Finding>) -> Vec<Finding> {
    let mut out = findings;
    out.sort_by(|left, right| {
        left.span
            .cmp(&right.span)
            .then_with(|| left.rule.cmp(&right.rule))
    });
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOutcome {
    pub(super) termination: Termination,
    pub(super) rounds: u32,
    pub(super) text: Vec<char>,
    pub(super) external: Vec<Span>,
    pub(super) edits: Vec<AppliedChange>,
    pub(super) findings: Vec<Finding>,
}

impl RunOutcome {
    pub fn termination(&self) -> Termination {
        self.termination
    }

    pub fn rounds(&self) -> u32 {
        self.rounds
    }

    pub fn text(&self) -> &[char] {
        &self.text
    }

    pub fn external(&self) -> &[Span] {
        &self.external
    }

    pub fn edits(&self) -> &[AppliedChange] {
        &self.edits
    }

    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }

    pub(super) fn converged(
        round: super::run::RoundOutcome,
        text: Vec<char>,
        external: Vec<Span>,
        edits: Vec<AppliedChange>,
        rounds: u32,
    ) -> Self {
        Self {
            termination: Termination::Converged,
            rounds,
            text,
            external,
            edits,
            findings: order(round.findings),
        }
    }
}

impl super::run::Engine<'_> {
    pub(super) fn yield_fallback_findings(
        &self,
        verdict: &Verdict,
        mut findings: Vec<Finding>,
        report_claims: Vec<(RuleId, Span)>,
    ) -> Vec<Finding> {
        let mut claims: Vec<(RuleId, Span)> = verdict
            .edits
            .edits()
            .iter()
            .zip(verdict.owners.iter())
            .map(|(edit, owner)| (owner.clone(), edit.span()))
            .collect();
        claims.extend(
            verdict
                .diagnostics
                .iter()
                .map(|diagnostic| (diagnostic.rule.clone(), diagnostic.span)),
        );
        claims.extend(report_claims);
        findings.retain(|finding| {
            let fallback = self
                .compiled(&finding.rule)
                .is_some_and(|compiled| compiled.constraints.fallback);
            if !fallback {
                return true;
            }
            !claims
                .iter()
                .any(|(rule, span)| *rule != finding.rule && span.intersects(&finding.span))
        });
        findings
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Termination {
    Converged,
    Stalled,
    Exhausted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    termination: Termination,
    text: Vec<char>,
    changes: Vec<NetChange>,
    diagnostics: Vec<Diagnostic>,
    relinquished: Vec<Relinquished>,
    rounds: u32,
}

impl Report {
    pub fn assemble(
        original: &[char],
        termination: Termination,
        verdict: &Verdict,
        rounds: u32,
    ) -> Result<Self, ApplyError> {
        let (text, changes, _origin) = apply(original, &verdict.edits)?.into_parts();
        Ok(Self {
            termination,
            text,
            changes,
            diagnostics: verdict.diagnostics.clone(),
            relinquished: verdict.relinquished.clone(),
            rounds,
        })
    }

    pub fn termination(&self) -> Termination {
        self.termination
    }

    pub fn text(&self) -> &[char] {
        &self.text
    }

    pub fn changes(&self) -> &[NetChange] {
        &self.changes
    }

    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    pub fn relinquished(&self) -> &[Relinquished] {
        &self.relinquished
    }

    pub fn rounds(&self) -> u32 {
        self.rounds
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::edit::{DisjointEdits, Edit};
    use crate::core::ids::RuleId;
    use crate::core::span::Span;

    fn span(start: usize, end: usize) -> Span {
        Span::new(start, end).unwrap_or_else(|error| panic!("fixture span must be valid: {error}"))
    }

    fn edit(start: usize, end: usize, replacement: &str) -> Edit {
        Edit::new(span(start, end), replacement.chars().collect())
            .unwrap_or_else(|error| panic!("fixture edit must be valid: {error}"))
    }

    fn rule(raw: &str) -> RuleId {
        RuleId::parse(raw).unwrap_or_else(|error| panic!("fixture rule id must parse: {error}"))
    }

    fn text(raw: &str) -> Vec<char> {
        raw.chars().collect()
    }

    fn verdict(edits: Vec<Edit>) -> Verdict {
        let proven = DisjointEdits::try_new(edits)
            .unwrap_or_else(|error| panic!("fixture edits must be disjoint: {error}"));
        Verdict {
            edits: proven,
            owners: Vec::new(),
            diagnostics: Vec::new(),
            relinquished: Vec::new(),
        }
    }

    #[test]
    fn assemble_carries_the_six_report_parts() {
        let source = text("光泽ab");
        let outcome = verdict(vec![edit(1, 3, "，")]);
        let report = Report::assemble(&source, Termination::Converged, &outcome, 2)
            .unwrap_or_else(|error| panic!("fixture report must assemble: {error}"));
        let expected: Vec<char> = "光，b".chars().collect();
        assert_eq!(report.termination(), Termination::Converged);
        assert_eq!(report.text(), &expected[..]);
        assert_eq!(report.changes().len(), 1);
        assert!(report.diagnostics().is_empty());
        assert!(report.relinquished().is_empty());
        assert_eq!(report.rounds(), 2);
    }

    #[test]
    fn assemble_propagates_diagnostics_and_relinquished_from_the_verdict() {
        let source = text("ab");
        let outcome = Verdict {
            edits: DisjointEdits::try_new(Vec::new())
                .unwrap_or_else(|error| panic!("fixture edits must be disjoint: {error}")),
            owners: Vec::new(),
            diagnostics: vec![Diagnostic {
                rule: rule("C2-022.punctuation.quote-straight"),
                span: span(0, 1),
                reason: crate::solve::DiagnosticReason::ProtectedZone,
            }],
            relinquished: vec![Relinquished {
                rule: rule("CUS-001.custom.allow-complement"),
                span: span(1, 2),
                reason: crate::solve::RelinquishReason::HardAvoid,
            }],
        };
        let report = Report::assemble(&source, Termination::Stalled, &outcome, 3)
            .unwrap_or_else(|error| panic!("fixture report must assemble: {error}"));
        assert_eq!(report.termination(), Termination::Stalled);
        assert_eq!(
            report.text(),
            &text("ab")[..],
            "an empty verdict keeps the original"
        );
        assert_eq!(report.diagnostics().len(), 1);
        assert_eq!(
            report.diagnostics()[0].rule.as_str(),
            "C2-022.punctuation.quote-straight"
        );
        assert_eq!(report.relinquished().len(), 1);
        assert_eq!(
            report.relinquished()[0].rule.as_str(),
            "CUS-001.custom.allow-complement"
        );
        assert_eq!(report.rounds(), 3);
    }

    #[test]
    fn termination_states_are_carved_three_ways() {
        let source = text("ab");
        let outcome = verdict(Vec::new());
        let converged = Report::assemble(&source, Termination::Converged, &outcome, 1)
            .unwrap_or_else(|error| panic!("fixture report must assemble: {error}"));
        let stalled = Report::assemble(&source, Termination::Stalled, &outcome, 1)
            .unwrap_or_else(|error| panic!("fixture report must assemble: {error}"));
        let exhausted = Report::assemble(&source, Termination::Exhausted, &outcome, 9)
            .unwrap_or_else(|error| panic!("fixture report must assemble: {error}"));
        assert_eq!(converged.termination(), Termination::Converged);
        assert_eq!(stalled.termination(), Termination::Stalled);
        assert_eq!(exhausted.termination(), Termination::Exhausted);
    }

    #[test]
    fn assemble_rejects_verdicts_that_escape_the_original() {
        let source = text("ab");
        let outcome = verdict(vec![edit(1, 5, "，")]);
        let error = Report::assemble(&source, Termination::Converged, &outcome, 1)
            .err()
            .unwrap_or_else(|| panic!("out-of-bounds verdict must be rejected"));
        assert_eq!(
            error,
            ApplyError::OutOfBounds {
                span: span(1, 5),
                length: 2
            }
        );
    }
}

#[cfg(test)]
mod prop {
    use super::{Report, Termination};
    use crate::engine::samples::text_and_disjoint_edits;
    use crate::solve::Verdict;
    use proptest::prelude::*;

    fn text_and_verdict() -> impl Strategy<Value = (Vec<char>, Verdict)> {
        text_and_disjoint_edits().prop_map(|(text, proven)| {
            let verdict = Verdict {
                edits: proven,
                owners: Vec::new(),
                diagnostics: Vec::new(),
                relinquished: Vec::new(),
            };
            (text, verdict)
        })
    }

    proptest! {
        #[test]
        fn reports_are_byte_identical_on_identical_runs(
            (text, verdict) in text_and_verdict(),
        ) {
            let rounds = 3u32;
            let first = Report::assemble(&text, Termination::Converged, &verdict, rounds)
                .unwrap_or_else(|error| panic!("in-bounds fixtures must assemble: {error}"));
            let second = Report::assemble(&text, Termination::Converged, &verdict, rounds)
                .unwrap_or_else(|error| panic!("in-bounds fixtures must assemble: {error}"));
            prop_assert_eq!(format!("{first:?}"), format!("{second:?}"), "byte-identical trace");
            prop_assert_eq!(first, second, "same input, same report");
        }

        #[test]
        fn report_final_text_replays_from_its_net_changes(
            (text, verdict) in text_and_verdict(),
        ) {
            let report = Report::assemble(&text, Termination::Exhausted, &verdict, 5)
                .unwrap_or_else(|error| panic!("in-bounds fixtures must assemble: {error}"));
            let replayed = crate::engine::apply::replay(&text, report.changes())
                .unwrap_or_else(|error| panic!("report changes must replay: {error}"));
            prop_assert_eq!(
                replayed,
                report.text(),
                "the carried final text is reachable by reverse replay"
            );
        }
    }
}
