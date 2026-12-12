//! 裁决层：约束分流与调度——把一轮匹配的候选收敛成互不冲突的修正集。入口
//! 收三样东西：携带约束的修正候选、只报规则的既报出、全局区域表（外部区域
//! 与保护区）。四步裁决沿用验证过的次序：去重、互斥组、禁斥、加权区间调度，
//! 区间图上精确最优；约束分流在裁决之前，被丢弃的候选不占位。两条裁决层
//! 强制：外部区域按相交硬避让，不靠逐条规则声明；标了兜底的规则让开其他
//! 规则已报出或已改掉的字符位。本层只看区间与权重，不看文本，除纯词汇层
//! 外不依赖任何层；一切异常都是返回值。

pub mod region;
pub mod schedule;

mod guard;

use crate::core::edit::{DisjointEdits, DisjointError, Edit};
use crate::core::ids::RuleId;
use crate::core::span::Span;
use crate::core::weight::{SortKey, Weight};

use region::RegionTable;

#[derive(Debug, Clone)]
pub struct Candidate {
    sort_key: SortKey,
    edit: Edit,
    rule: RuleId,
    scheme: u32,
    weight: Weight,
    constraints: Constraints,
}

#[derive(Debug, Clone, Default)]
pub struct Constraints {
    pub avoid: RegionTable,
    pub jurisdiction: Option<RegionTable>,
    pub whitelist: RegionTable,
    pub span_cap: Option<usize>,
    pub forbids: Vec<RuleId>,
    pub mutex_group: Option<String>,
    pub fallback: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    rule: RuleId,
    span: Span,
}

#[derive(Debug, Clone, Default)]
pub struct Audit {
    pub candidates: Vec<Candidate>,
    pub reports: Vec<Report>,
    pub external: RegionTable,
    pub protected: RegionTable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub rule: RuleId,
    pub span: Span,
    pub reason: DiagnosticReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticReason {
    ProtectedZone,
    SpanCap { cap: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relinquished {
    pub rule: RuleId,
    pub span: Span,
    pub reason: RelinquishReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelinquishReason {
    HardAvoid,
    Avoided,
    OutsideJurisdiction,
    Whitelisted,
    FallbackClaimed,
    Duplicate { kept: RuleId },
    MutexGroup { kept: RuleId },
    Forbidden { kept: RuleId },
    LostWeight,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    pub edits: DisjointEdits,
    pub owners: Vec<RuleId>,
    pub diagnostics: Vec<Diagnostic>,
    pub relinquished: Vec<Relinquished>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SolveError {
    Disjoint { first: Span, second: Span },
}

impl core::fmt::Display for SolveError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let Self::Disjoint { first, second } = self;
        write!(
            f,
            "the schedule invariant broke: [{}, {}) and [{}, {}) overlap",
            first.start(),
            first.end(),
            second.start(),
            second.end(),
        )
    }
}

impl std::error::Error for SolveError {}

impl Candidate {
    pub fn new(
        edit: Edit,
        rule: RuleId,
        scheme: u32,
        weight: Weight,
        constraints: Constraints,
    ) -> Self {
        let sort_key = SortKey::new(weight, edit.span(), rule.clone(), scheme);
        Self {
            sort_key,
            edit,
            rule,
            scheme,
            weight,
            constraints,
        }
    }

    pub fn edit(&self) -> &Edit {
        &self.edit
    }

    pub fn rule(&self) -> &RuleId {
        &self.rule
    }

    pub fn scheme(&self) -> u32 {
        self.scheme
    }

    pub fn weight(&self) -> Weight {
        self.weight
    }

    pub fn constraints(&self) -> &Constraints {
        &self.constraints
    }

    pub fn precedes(&self, other: &Self) -> core::cmp::Ordering {
        self.sort_key
            .cmp(&other.sort_key)
            .then_with(|| self.edit.replacement().cmp(other.edit.replacement()))
    }
}

impl Report {
    pub fn new(rule: RuleId, span: Span) -> Self {
        Self { rule, span }
    }

    pub fn rule(&self) -> &RuleId {
        &self.rule
    }

    pub fn span(&self) -> Span {
        self.span
    }
}

pub fn solve(audit: Audit) -> Result<Verdict, SolveError> {
    let mut triage = guard::triage(audit.candidates, &audit.external, &audit.protected);
    guard::yield_fallbacks(&mut triage, &audit.reports);
    let scheduled = schedule::adjudicate(triage.fixes);
    let edits = DisjointEdits::try_new(scheduled.chosen)
        .map_err(|DisjointError::Overlap(first, second)| SolveError::Disjoint { first, second })?;
    let mut relinquished = triage.relinquished;
    relinquished.extend(scheduled.relinquished);
    Ok(Verdict {
        edits,
        owners: scheduled.owners,
        diagnostics: triage.diagnostics,
        relinquished,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::edit::Edit;
    use crate::core::ids::RuleId;
    use crate::core::span::Span;
    use crate::core::weight::{Authority, Bias, Confidence, Severity};
    use crate::core::weight::{Weight, WeightError};
    use crate::solve::region::RegionTable;

    fn rule(raw: &str) -> RuleId {
        RuleId::parse(raw).unwrap_or_else(|error| panic!("fixture rule id must parse: {error}"))
    }

    fn span(start: usize, end: usize) -> Span {
        Span::new(start, end).unwrap_or_else(|error| panic!("fixture span must be valid: {error}"))
    }

    fn table(spans: Vec<Span>) -> RegionTable {
        RegionTable::try_new(spans)
            .unwrap_or_else(|error| panic!("fixture table must be well-formed: {error}"))
    }

    fn weight() -> Weight {
        Weight::compute(
            Severity::Error,
            Confidence::new(100).expect("fixture"),
            Authority::A,
            Bias::new(0).expect("fixture"),
        )
    }

    fn candidate(raw: &str, start: usize, end: usize, text: &str) -> Candidate {
        candidate_with(raw, start, end, text, Constraints::default())
    }

    fn candidate_with(
        raw: &str,
        start: usize,
        end: usize,
        text: &str,
        constraints: Constraints,
    ) -> Candidate {
        let edit = Edit::new(span(start, end), text.chars().collect())
            .unwrap_or_else(|error| panic!("fixture edit must be valid: {error}"));
        Candidate::new(edit, rule(raw), 0, weight(), constraints)
    }

    fn verdict(audit: Audit) -> Verdict {
        solve(audit).unwrap_or_else(|error| panic!("fixture audit must solve: {error}"))
    }

    fn audit(candidates: Vec<Candidate>) -> Audit {
        Audit {
            candidates,
            ..Audit::default()
        }
    }

    fn edit_spans(verdict: &Verdict) -> Vec<(usize, usize)> {
        verdict
            .edits
            .edits()
            .iter()
            .map(|edit| (edit.span().start(), edit.span().end()))
            .collect()
    }

    #[test]
    fn solve_routes_triage_fallback_and_schedule_end_to_end() {
        let specific = candidate("C2-022.punctuation.quote-straight", 3, 8, "“x”");
        let complement = candidate_with(
            "CUS-001.custom.allow-complement",
            4,
            6,
            "！",
            Constraints {
                fallback: true,
                ..Constraints::default()
            },
        );
        let barred = candidate("C5-032.mixed.paren-latin-strip", 10, 12, "y");
        let mut fixture = audit(vec![complement, specific, barred]);
        fixture.external = table(vec![span(9, 13)]);
        let outcome = verdict(fixture);
        assert_eq!(edit_spans(&outcome), vec![(3, 8)], "the specific fix lands");
        assert_eq!(outcome.diagnostics.len(), 0);
        let reasons: Vec<_> = outcome
            .relinquished
            .iter()
            .map(|entry| (&entry.reason, entry.span.start(), entry.span.end()))
            .collect();
        assert_eq!(reasons.len(), 2, "the fallback and the hard-avoided yield");
    }

    #[test]
    fn solve_is_reproducible_on_identical_audits() {
        let constraints = Constraints {
            span_cap: Some(4),
            ..Constraints::default()
        };
        let make = || {
            audit(vec![
                candidate_with(
                    "C1-001.character.zero-width-space",
                    1,
                    6,
                    "a",
                    constraints.clone(),
                ),
                candidate("C2-022.punctuation.quote-straight", 8, 10, "，"),
            ])
        };
        assert_eq!(verdict(make()), verdict(make()), "same input, same verdict");
    }

    #[test]
    fn solve_error_is_typed_and_readable() {
        let error = SolveError::Disjoint {
            first: span(1, 5),
            second: span(4, 8),
        };
        assert!(error.to_string().contains("invariant"));
        assert!(error.to_string().contains("[4, 8)"));
        let _unused: Result<Verdict, SolveError> = Err(error);
    }

    #[test]
    fn candidate_order_puts_weight_first_and_replacement_last() {
        let low = Candidate::new(
            Edit::new(span(2, 4), "低".chars().collect()).expect("fixture"),
            rule("C2-022.punctuation.quote-straight"),
            0,
            Weight::compute(
                Severity::Info,
                Confidence::new(1).expect("fixture"),
                Authority::E,
                Bias::new(0).expect("fixture"),
            ),
            Constraints::default(),
        );
        let high = candidate("C2-023.punctuation.quote-straight-single", 2, 4, "高");
        let twin = candidate("C2-023.punctuation.quote-straight-single", 2, 4, "高");
        let swapped = candidate("C2-023.punctuation.quote-straight-single", 2, 4, "乙");
        assert_eq!(
            low.precedes(&high),
            core::cmp::Ordering::Greater,
            "weight descends"
        );
        assert_eq!(
            high.precedes(&twin),
            core::cmp::Ordering::Equal,
            "identical twins tie"
        );
        assert_eq!(
            swapped.precedes(&high),
            core::cmp::Ordering::Less,
            "equal keys break by replacement bytes, in a fixed direction"
        );
        assert_eq!(high.precedes(&swapped), core::cmp::Ordering::Greater);
        let _unused: Result<(), WeightError> = Ok(());
    }
}
