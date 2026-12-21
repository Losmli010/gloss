//! 运行入口：审计与闭环两个公开入口的收口——单轮审计（匹配、产出折算、裁
//! 决、发现装配，不落任何修正）与不动点闭环（逐轮落地机械修正至收敛）。停
//! 滞或耗尽按生产取舍整体作废：终稿退回原文，发现对原文重出一遍，坐标恒与
//! 输入对齐；超字符预算的字段只判不改。命中到候选的折算按产出形态分流：模
//! 板与键表与配对折成候选编辑，无产出或折算不出目标的命中折成只报发现；只
//! 报点名与试验中的规则照常产出但不落地；外部区域里的命中整条跳过，发现不
//! 在外部区域里报。发现按起点、终点、规则号排序，同输入两次运行逐位相同。
//! 保护区与兜底声明随数据批次落位，本入口保留裁决层接口不预先编造来源；
//! 逐字符归一的产出（归一词表在案的模板）按只报降级，随归一函数批次启用。

use std::collections::HashMap;

use super::apply::ApplyError;
use super::compose::Composition;
use super::field::Field;
use super::fold::{constraint_of, convert, identical_replacement, merge_spans};
use super::report::{Finding, RunOutcome, Termination, order};
use super::rule::{Budget, CompiledEmit, CompiledProfile, CompiledRule, Status};
use crate::core::ids::RuleId;
use crate::core::span::Span;
use crate::core::weight::{Authority, Bias, WeightError};
use crate::r#match::{Entry, EntryKind, HitPayload, Matcher, TargetLang};
use crate::scan::class::Sheets;
use crate::scan::{StructureError, structure};
use crate::solve::region::{RegionError, RegionTable};
use crate::solve::{Audit, Candidate, Constraints, Report as SolvedReport, SolveError, Verdict};

pub const DEFAULT_MAX_ROUNDS: u32 = 4;

#[derive(Debug, Clone)]
pub struct Selection<'a> {
    pub lang: TargetLang,
    pub enabled: &'a [RuleId],
    pub advised: &'a [RuleId],
    pub threshold: Option<Authority>,
}

impl<'a> Selection<'a> {
    pub fn field(
        lang: TargetLang,
        enabled: &'a [RuleId],
        advised: &'a [RuleId],
        threshold: Option<Authority>,
    ) -> Self {
        Self {
            lang,
            enabled,
            advised,
            threshold,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaseResult {
    pub rule: RuleId,
    pub case: String,
    pub pass: bool,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunError {
    Structure(StructureError),
    Document(crate::scan::document::DocumentScanError),
    Match(crate::r#match::HitError),
    Solve(SolveError),
    Apply(ApplyError),
    Region(RegionError),
    Bias(WeightError),
}

impl core::fmt::Display for RunError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Structure(error) => write!(f, "the field structure failed to build: {error}"),
            Self::Document(error) => write!(f, "the document elements failed to scan: {error}"),
            Self::Match(error) => write!(f, "a matching pass failed: {error}"),
            Self::Solve(error) => write!(f, "the adjudication invariant broke: {error}"),
            Self::Apply(error) => write!(f, "the mechanical edits failed to apply: {error}"),
            Self::Region(error) => write!(f, "a constraint region table is ill-formed: {error}"),
            Self::Bias(error) => write!(f, "the default scheduling bias was rejected: {error}"),
        }
    }
}

impl std::error::Error for RunError {}

pub struct Engine<'a> {
    pub(super) rules: &'a [CompiledRule],
    profiles: &'a [CompiledProfile],
    sheets: &'a Sheets,
    index: HashMap<RuleId, usize>,
}

impl<'a> Engine<'a> {
    pub fn new(
        rules: &'a [CompiledRule],
        profiles: &'a [CompiledProfile],
        sheets: &'a Sheets,
    ) -> Self {
        let index = rules
            .iter()
            .enumerate()
            .map(|(position, compiled)| (compiled.rule.id().clone(), position))
            .collect();
        Self {
            rules,
            profiles,
            sheets,
            index,
        }
    }

    pub fn profile(&self, id: &str) -> Option<&CompiledProfile> {
        self.profiles
            .iter()
            .find(|profile| profile.id.as_str() == id)
    }

    pub fn audit(&self, field: &Field, sel: &Selection<'_>) -> Result<Vec<Finding>, RunError> {
        let round = self.round(field.chars(), field.external(), sel, None, EntryKind::Field)?;
        Ok(order(round.findings))
    }

    pub fn normalize(
        &self,
        field: &Field,
        sel: &Selection<'_>,
        budget: Budget,
    ) -> Result<RunOutcome, RunError> {
        self.normalize_with(field, sel, budget, None)
    }

    pub(super) fn normalize_with(
        &self,
        field: &Field,
        sel: &Selection<'_>,
        budget: Budget,
        variant: Option<&str>,
    ) -> Result<RunOutcome, RunError> {
        if budget
            .max_chars
            .is_some_and(|cap| field.chars().len() > cap)
        {
            return self.judge_only(field, sel);
        }
        let mut chars = field.chars().to_vec();
        let mut composed = Composition::new(field.chars().len());
        let mut external = field.external().to_vec();
        let mut rounds = 0u32;
        let mut stalled = false;
        while rounds < budget.max_rounds {
            rounds += 1;
            let round = self.round(&chars, &external, sel, variant, EntryKind::Field)?;
            if round.verdict.edits.edits().is_empty() {
                let edits = composed.take(field.chars()).map_err(RunError::Apply)?;
                return Ok(RunOutcome::converged(round, chars, external, edits, rounds));
            }
            if !composed
                .step(&mut chars, &mut external, &round.verdict)
                .map_err(RunError::Apply)?
            {
                stalled = true;
                break;
            }
        }
        self.reverted_outcome(field, sel, variant, stalled, rounds)
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "作废面一次交齐：取舍的输入（停滞旗标与轮数）与重审的三参不可省"
    )]
    fn reverted_outcome(
        &self,
        field: &Field,
        sel: &Selection<'_>,
        variant: Option<&str>,
        stalled: bool,
        rounds: u32,
    ) -> Result<RunOutcome, RunError> {
        Ok(RunOutcome {
            termination: if stalled {
                Termination::Stalled
            } else {
                Termination::Exhausted
            },
            rounds,
            text: field.chars().to_vec(),
            external: field.external().to_vec(),
            edits: Vec::new(),
            findings: order(
                self.round(
                    field.chars(),
                    field.external(),
                    sel,
                    variant,
                    EntryKind::Field,
                )?
                .findings,
            ),
        })
    }

    fn judge_only(&self, field: &Field, sel: &Selection<'_>) -> Result<RunOutcome, RunError> {
        Ok(RunOutcome {
            termination: Termination::Converged,
            rounds: 1,
            text: field.chars().to_vec(),
            external: field.external().to_vec(),
            edits: Vec::new(),
            findings: self.audit(field, sel)?,
        })
    }

    pub(super) fn compiled(&self, id: &RuleId) -> Option<&CompiledRule> {
        self.index
            .get(id)
            .and_then(|position| self.rules.get(*position))
    }

    pub(super) fn selected<'s>(&'s self, sel: &Selection<'_>) -> Vec<&'s CompiledRule> {
        self.rules
            .iter()
            .filter(|compiled| {
                let id = compiled.rule.id();
                sel.enabled.contains(id) || sel.advised.contains(id)
            })
            .collect()
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "运行面一次交齐，入口种类随文档批次加入"
    )]
    pub(super) fn round(
        &self,
        chars: &[char],
        external: &[Span],
        sel: &Selection<'_>,
        variant: Option<&str>,
        kind: EntryKind,
    ) -> Result<RoundOutcome, RunError> {
        let built = structure(chars, self.sheets, external).map_err(RunError::Structure)?;
        let opaque = RegionTable::try_new(external.to_vec()).map_err(RunError::Region)?;
        let selected = self.selected(sel);
        let rules: Vec<&crate::r#match::Rule> =
            selected.iter().map(|compiled| &compiled.rule).collect();
        let entry = Entry {
            lang: sel.lang,
            kind,
        };
        let all = crate::r#match::hits(&rules, chars, &built, self.sheets, entry)
            .map_err(RunError::Match)?;
        let (zones, hits) = self.partition_guard_hits(all);
        let protected = RegionTable::try_new(merge_spans(zones)).map_err(RunError::Region)?;
        let folded = self.fold_hits(
            &Hits {
                list: &hits,
                built: &built,
                opaque: &opaque,
                chars,
            },
            sel,
            variant,
        )?;
        let report_claims: Vec<(RuleId, Span)> = folded
            .reports
            .iter()
            .map(|report| (report.rule().clone(), report.span()))
            .collect();
        let audit = Audit {
            candidates: folded.candidates,
            reports: folded.reports,
            external: opaque,
            protected,
        };
        let verdict = crate::solve::solve(audit).map_err(RunError::Solve)?;
        let findings = self.yield_fallback_findings(&verdict, folded.findings, report_claims);
        Ok(RoundOutcome {
            findings: self.assemble_findings(&verdict, findings, sel),
            verdict,
        })
    }

    fn partition_guard_hits(
        &self,
        all: Vec<crate::r#match::Hit>,
    ) -> (Vec<Span>, Vec<crate::r#match::Hit>) {
        let mut zones = Vec::new();
        let mut hits = Vec::new();
        for hit in all {
            let guarded = self.compiled(&hit.rule).is_some_and(|compiled| {
                matches!(compiled.rule.body(), Matcher::Guard(_)) || !compiled.protects.is_empty()
            });
            if guarded {
                zones.push(hit.span);
            } else {
                hits.push(hit);
            }
        }
        (zones, hits)
    }

    fn assemble_findings(
        &self,
        verdict: &crate::solve::Verdict,
        mut findings: Vec<Finding>,
        sel: &Selection<'_>,
    ) -> Vec<Finding> {
        for (edit, owner) in verdict.edits.edits().iter().zip(verdict.owners.iter()) {
            if let Some(compiled) = self.compiled(owner) {
                findings.push(Finding::report(compiled, edit.span(), sel.lang, false));
            }
        }
        for diagnostic in &verdict.diagnostics {
            if let Some(compiled) = self.compiled(&diagnostic.rule) {
                findings.push(Finding::report(compiled, diagnostic.span, sel.lang, true));
            }
        }
        order(findings)
    }

    fn fold_hits(
        &self,
        hits: &Hits<'_>,
        sel: &Selection<'_>,
        variant: Option<&str>,
    ) -> Result<Folded, RunError> {
        let mut folded = Folded::default();
        for hit in hits.list {
            let Some((compiled, constraints)) =
                self.editable_hit(hit, hits, sel, variant, &mut folded)?
            else {
                continue;
            };
            let weight = compiled.weight(Bias::new(0).map_err(RunError::Bias)?);
            let edits = convert(compiled, hit.span, &hit.payload, hits.chars, variant);
            let effective: Vec<_> = edits
                .into_iter()
                .filter(|edit| !identical_replacement(hits.chars, edit))
                .collect();
            for edit in effective {
                folded.candidates.push(Candidate::new(
                    edit,
                    hit.rule.clone(),
                    0,
                    weight,
                    constraints.clone(),
                ));
            }
        }
        Ok(folded)
    }

    #[allow(clippy::too_many_arguments, reason = "装配面一次交齐")]
    fn editable_hit(
        &self,
        hit: &crate::r#match::Hit,
        hits: &Hits<'_>,
        sel: &Selection<'_>,
        variant: Option<&str>,
        folded: &mut Folded,
    ) -> Result<Option<(&'_ CompiledRule, Constraints)>, RunError> {
        if hits.opaque.intersects_any(&hit.span) {
            return Ok(None);
        }
        let Some(compiled) = self.compiled(&hit.rule) else {
            return Ok(None);
        };
        let constraints = constraint_of(compiled, hits.built.regions())?;
        if constraints.avoid.covers(&hit.span) {
            return Ok(None);
        }
        if let Some(jurisdiction) = &constraints.jurisdiction
            && !jurisdiction.covers(&hit.span)
        {
            return Ok(None);
        }
        if matches!(hit.payload, HitPayload::Pairs { .. })
            && matches!(compiled.emit, CompiledEmit::None)
        {
            return Ok(None);
        }
        if matches!(hit.payload, HitPayload::PairsUnclosed { .. }) {
            folded
                .findings
                .push(Finding::report(compiled, hit.span, sel.lang, true));
            return Ok(None);
        }
        let only_report = sel.advised.contains(&hit.rule)
            || compiled.status == Status::Trial
            || (sel.threshold.is_some() && !compiled.mechanically_admissible(sel.threshold));
        if only_report {
            self.report_only_hit(compiled, hit, hits, sel, variant, folded);
            return Ok(None);
        }
        if matches!(compiled.emit, CompiledEmit::None) {
            folded
                .reports
                .push(SolvedReport::new(hit.rule.clone(), hit.span));
            folded
                .findings
                .push(Finding::report(compiled, hit.span, sel.lang, true));
            return Ok(None);
        }
        Ok(Some((compiled, constraints)))
    }

    #[allow(clippy::too_many_arguments, reason = "同参，逐候选转诊断")]
    fn report_only_hit(
        &self,
        compiled: &CompiledRule,
        hit: &crate::r#match::Hit,
        hits: &Hits<'_>,
        sel: &Selection<'_>,
        variant: Option<&str>,
        folded: &mut Folded,
    ) {
        if matches!(compiled.emit, CompiledEmit::None) {
            folded
                .reports
                .push(SolvedReport::new(hit.rule.clone(), hit.span));
            folded
                .findings
                .push(Finding::report(compiled, hit.span, sel.lang, true));
            return;
        }
        let edits = convert(compiled, hit.span, &hit.payload, hits.chars, variant);
        let effective: Vec<_> = edits
            .into_iter()
            .filter(|edit| !identical_replacement(hits.chars, edit))
            .collect();
        for edit in effective {
            folded
                .reports
                .push(SolvedReport::new(hit.rule.clone(), edit.span()));
            folded
                .findings
                .push(Finding::report(compiled, edit.span(), sel.lang, true));
        }
    }
}

struct Hits<'a> {
    list: &'a [crate::r#match::Hit],
    built: &'a crate::scan::Structure,
    opaque: &'a RegionTable,
    chars: &'a [char],
}

#[derive(Default)]
struct Folded {
    candidates: Vec<Candidate>,
    reports: Vec<SolvedReport>,
    findings: Vec<Finding>,
}

pub(super) struct RoundOutcome {
    pub(super) findings: Vec<Finding>,
    verdict: Verdict,
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::super::rule::{
        Budget, CompiledConstraints, CompiledEmit, CompiledRule, Guide, RuleCase, Status,
    };
    use super::{Engine, Field, RunError, Selection};
    use crate::core::ids::RuleId;
    use crate::core::span::Span;
    use crate::core::weight::{Authority, Confidence, Severity};
    use crate::engine::report::Termination;
    use crate::r#match::{CharsBody, Matcher, PatternBody, Scope, TargetLang};
    use crate::scan::class::Sheets;

    fn rule_id(raw: &str) -> RuleId {
        RuleId::parse(raw).unwrap_or_else(|error| panic!("fixture rule id must parse: {error}"))
    }

    fn compiled(raw: &str, body: Matcher, emit: CompiledEmit, status: Status) -> CompiledRule {
        let id = rule_id(raw);
        let rule = crate::r#match::Rule::try_new(id, vec![TargetLang::Zh], Scope::Field, body)
            .unwrap_or_else(|error| panic!("fixture rule must build: {error}"));
        CompiledRule {
            rule,
            version: 1,
            name: "fixture".to_owned(),
            category: "character".to_owned(),
            status,
            severity: Severity::Warning,
            authority: Authority::B,
            confidence: Confidence::new(95)
                .unwrap_or_else(|error| panic!("fixture confidence must be valid: {error}")),
            auto_fixable: true,
            emit,
            constraints: CompiledConstraints::empty(),
            guide: Some(Guide {
                action_zh: "修掉它".to_owned(),
                action_en: "fix it".to_owned(),
            }),
            protects: Vec::new(),
            cases: Vec::new(),
        }
    }

    fn chars_rule(raw: &str, from: char, to: char) -> CompiledRule {
        let body = Matcher::Chars(
            CharsBody::try_new(&[from], None, &Default::default())
                .unwrap_or_else(|error| panic!("fixture body must build: {error}")),
        );
        let mut map = BTreeMap::new();
        map.insert(from, to);
        compiled(
            raw,
            body,
            CompiledEmit::CharMap {
                map,
                pad_after: Vec::new(),
            },
            Status::Active,
        )
    }

    fn pattern_rule(raw: &str, literal: &str) -> CompiledRule {
        let body = Matcher::Pattern(
            PatternBody::try_new(literal, Vec::new(), None, &Default::default())
                .unwrap_or_else(|error| panic!("fixture body must build: {error}")),
        );
        compiled(
            raw,
            body,
            CompiledEmit::Template {
                replacement: "。".to_owned(),
                normalize: BTreeMap::new(),
            },
            Status::Active,
        )
    }

    fn selection<'a>(enabled: &'a [RuleId], advised: &'a [RuleId]) -> Selection<'a> {
        Selection::field(TargetLang::Zh, enabled, advised, None)
    }

    fn budget(rounds: u32, chars: Option<usize>) -> Budget {
        Budget {
            max_rounds: rounds,
            max_chars: chars,
        }
    }

    fn text(raw: &str) -> Vec<char> {
        raw.chars().collect()
    }

    const PATTERN: &str = "CUS-001.custom.a-pattern";
    const CHARS: &str = "CUS-002.custom.a-chars";

    fn fallback_rule(raw: &str, from: char) -> CompiledRule {
        let body = Matcher::Chars(
            CharsBody::try_new(&[from], None, &Default::default())
                .unwrap_or_else(|error| panic!("fixture body must build: {error}")),
        );
        let mut rule = compiled(raw, body, CompiledEmit::None, Status::Active);
        rule.constraints.fallback = true;
        rule
    }

    #[test]
    fn fallback_findings_yield_to_other_rules_claims() {
        let complement = fallback_rule("CUS-001.custom.a-fallback", '！');
        let specific = pattern_rule(PATTERN, "。。");
        let rules = vec![complement, specific];
        let enabled = [rule_id("CUS-001.custom.a-fallback"), rule_id(PATTERN)];
        let sel = selection(&enabled, &[]);
        let sheets = Sheets::minimal();
        let engine = Engine::new(&rules, &[], &sheets);
        let findings = engine
            .audit(&Field::plain("写完了！。。"), &sel)
            .unwrap_or_else(|error| panic!("audit must run: {error}"));
        assert_eq!(
            findings.len(),
            2,
            "the exclamation mark stands beside the period run's fix"
        );
        assert_eq!(findings[0].rule().as_str(), "CUS-001.custom.a-fallback");
        assert_eq!((findings[0].start(), findings[0].end()), (3, 4));
        assert_eq!(findings[1].rule().as_str(), PATTERN);
    }

    #[test]
    fn fallback_findings_yield_when_a_fix_lands_on_their_position() {
        let complement = fallback_rule("CUS-001.custom.a-fallback", '！');
        let specific = pattern_rule(PATTERN, "！！");
        let rules = vec![complement, specific];
        let enabled = [rule_id("CUS-001.custom.a-fallback"), rule_id(PATTERN)];
        let sel = selection(&enabled, &[]);
        let sheets = Sheets::minimal();
        let engine = Engine::new(&rules, &[], &sheets);
        let findings = engine
            .audit(&Field::plain("写完了！好！！"), &sel)
            .unwrap_or_else(|error| panic!("audit must run: {error}"));
        assert_eq!(
            findings.len(),
            2,
            "the claimed marks yield, the lone mark and the fix stand"
        );
        assert_eq!(findings[0].rule().as_str(), "CUS-001.custom.a-fallback");
        assert_eq!((findings[0].start(), findings[0].end()), (3, 4));
        assert_eq!(findings[1].rule().as_str(), PATTERN);
        assert_eq!((findings[1].start(), findings[1].end()), (5, 7));
    }

    #[test]
    fn fallback_rules_carry_the_declared_flag_into_solving() {
        let rule = fallback_rule("CUS-001.custom.a-fallback", '！');
        assert!(rule.constraints.fallback);
        let plain = chars_rule(CHARS, '　', ' ');
        assert!(!plain.constraints.fallback);
    }

    #[test]
    fn audit_folds_fixable_hits_into_findings_on_input_coordinates() {
        let space = chars_rule(CHARS, '　', ' ');
        let rules = vec![space];
        let enabled = [rule_id(CHARS)];
        let sel = selection(&enabled, &[]);
        let sheets = Sheets::minimal();
        let engine = Engine::new(&rules, &[], &sheets);
        let findings = engine
            .audit(&Field::plain("光泽　测试"), &sel)
            .unwrap_or_else(|error| panic!("audit must run: {error}"));
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule().as_str(), CHARS);
        assert_eq!((findings[0].start(), findings[0].end()), (2, 3));
        assert!(
            !findings[0].advisory(),
            "an unadvised fixable hit is not advisory"
        );
        assert_eq!(findings[0].action(), Some("修掉它"));
    }

    #[test]
    fn audit_marks_advised_hits_as_advisory() {
        let space = chars_rule(CHARS, '　', ' ');
        let rules = vec![space];
        let advised = [rule_id(CHARS)];
        let sel = selection(&[], &advised);
        let sheets = Sheets::minimal();
        let engine = Engine::new(&rules, &[], &sheets);
        let findings = engine
            .audit(&Field::plain("甲　乙"), &sel)
            .unwrap_or_else(|error| panic!("audit must run: {error}"));
        assert_eq!(findings.len(), 1);
        assert!(findings[0].advisory(), "advised rules only report");
    }

    #[test]
    fn audit_skips_hits_inside_external_regions() {
        let space = chars_rule(CHARS, '　', ' ');
        let rules = vec![space];
        let enabled = [rule_id(CHARS)];
        let sel = selection(&enabled, &[]);
        let sheets = Sheets::minimal();
        let engine = Engine::new(&rules, &[], &sheets);
        let field = Field::with_opaque("光泽　测试", &[(2, 3)])
            .unwrap_or_else(|error| panic!("fixture opaque must be valid: {error}"));
        let findings = engine
            .audit(&field, &sel)
            .unwrap_or_else(|error| panic!("audit must run: {error}"));
        assert!(
            findings.is_empty(),
            "findings never sit inside opaque regions"
        );
    }

    #[test]
    fn normalize_converges_through_several_rounds_and_delivers_the_final_text() {
        let rule = pattern_rule(PATTERN, "。。");
        let rules = vec![rule];
        let enabled = [rule_id(PATTERN)];
        let sel = selection(&enabled, &[]);
        let sheets = Sheets::minimal();
        let engine = Engine::new(&rules, &[], &sheets);
        let outcome = engine
            .normalize(&Field::plain("写完了。。。。。"), &sel, budget(4, None))
            .unwrap_or_else(|error| panic!("normalize must run: {error}"));
        let final_text: String = outcome.text().iter().collect();
        assert_eq!(final_text, "写完了。");
        assert_eq!(outcome.termination(), Termination::Converged);
        assert!(outcome.findings().is_empty(), "the final text is clean");
    }

    #[test]
    fn converged_normalization_carries_net_changes_that_replay_to_the_final_text() {
        let rule = pattern_rule(PATTERN, "。。");
        let rules = vec![rule];
        let enabled = [rule_id(PATTERN)];
        let sel = selection(&enabled, &[]);
        let sheets = Sheets::minimal();
        let engine = Engine::new(&rules, &[], &sheets);
        let outcome = engine
            .normalize(&Field::plain("写完了。。。。。"), &sel, budget(4, None))
            .unwrap_or_else(|error| panic!("normalize must run: {error}"));
        let original: Vec<char> = "写完了。。。。。".chars().collect();
        assert_eq!(outcome.edits().len(), 1, "the rounds net out to one change");
        let change = &outcome.edits()[0];
        assert_eq!(
            change.rule().as_str(),
            PATTERN,
            "the owner rides the change"
        );
        let before: String = change.before().iter().collect();
        let after: String = change.after().iter().collect();
        assert_eq!((before.as_str(), after.as_str()), ("。。。。。", "。"));
        let net = crate::engine::apply::NetChange::try_new(
            &original,
            change.span(),
            change.after().to_vec(),
        )
        .unwrap_or_else(|error| panic!("the change must rebuild: {error}"));
        let replayed = crate::engine::apply::replay(&original, &[net])
            .unwrap_or_else(|error| panic!("the change must replay: {error}"));
        assert_eq!(
            replayed,
            outcome.text(),
            "replay reaches the delivered final text"
        );
    }

    #[test]
    fn normalize_reverts_to_the_original_and_reaudits_when_the_budget_exhausts() {
        let rule = pattern_rule(PATTERN, "。。");
        let rules = vec![rule];
        let enabled = [rule_id(PATTERN)];
        let sel = selection(&enabled, &[]);
        let sheets = Sheets::minimal();
        let engine = Engine::new(&rules, &[], &sheets);
        let outcome = engine
            .normalize(&Field::plain("写完了。。。。。"), &sel, budget(2, None))
            .unwrap_or_else(|error| panic!("normalize must run: {error}"));
        assert_eq!(outcome.termination(), Termination::Exhausted);
        assert_eq!(
            outcome.text(),
            &text("写完了。。。。。")[..],
            "exhausted runs revert the fixes"
        );
        assert_eq!(
            outcome.findings().len(),
            2,
            "both original hits are re-reported"
        );
        assert_eq!(
            (outcome.findings()[0].start(), outcome.findings()[0].end()),
            (3, 5),
            "findings sit on the reverted original"
        );
        assert_eq!(
            (outcome.findings()[1].start(), outcome.findings()[1].end()),
            (5, 7)
        );
    }

    #[test]
    fn normalize_silences_the_identity_replacement() {
        let rule = chars_rule(CHARS, 'a', 'a');
        let rules = vec![rule];
        let enabled = [rule_id(CHARS)];
        let sel = selection(&enabled, &[]);
        let sheets = Sheets::minimal();
        let engine = Engine::new(&rules, &[], &sheets);
        let outcome = engine
            .normalize(&Field::plain("a甲"), &sel, budget(4, None))
            .unwrap_or_else(|error| panic!("normalize must run: {error}"));
        assert_eq!(outcome.termination(), Termination::Converged);
        assert!(
            outcome.findings().is_empty(),
            "the identity hit stays silent"
        );
    }

    #[test]
    fn normalize_judges_only_when_the_field_exceeds_the_char_budget() {
        let rule = chars_rule(CHARS, '　', ' ');
        let rules = vec![rule];
        let enabled = [rule_id(CHARS)];
        let sel = selection(&enabled, &[]);
        let sheets = Sheets::minimal();
        let engine = Engine::new(&rules, &[], &sheets);
        let outcome = engine
            .normalize(&Field::plain("光泽　测试"), &sel, budget(4, Some(3)))
            .unwrap_or_else(|error| panic!("normalize must run: {error}"));
        assert_eq!(
            outcome.text(),
            &text("光泽　测试")[..],
            "over-budget fields stay untouched"
        );
        assert_eq!(
            outcome.findings().len(),
            1,
            "over-budget fields are still judged"
        );
    }

    #[test]
    fn external_regions_follow_edits_and_still_protect_their_content() {
        let rule = pattern_rule(PATTERN, "。。");
        let rules = vec![rule];
        let enabled = [rule_id(PATTERN)];
        let sel = selection(&enabled, &[]);
        let sheets = Sheets::minimal();
        let engine = Engine::new(&rules, &[], &sheets);
        let field = Field::with_opaque("甲。。　乙", &[(4, 5)])
            .unwrap_or_else(|error| panic!("fixture opaque must be valid: {error}"));
        let outcome = engine
            .normalize(&field, &sel, budget(4, None))
            .unwrap_or_else(|error| panic!("normalize must run: {error}"));
        let final_text: String = outcome.text().iter().collect();
        assert_eq!(
            final_text, "甲。　乙",
            "the fullwidth space moved and stayed protected"
        );
        assert!(outcome.findings().is_empty());
    }

    #[test]
    fn run_cases_drives_every_case_through_its_own_rule() {
        let mut passing = chars_rule(CHARS, '　', ' ');
        passing.cases.push(RuleCase {
            name: "converts".to_owned(),
            input: "甲　乙".to_owned(),
            expect: Some("甲 乙".to_owned()),
            expect_no_change: false,
            expect_diagnostics: None,
            target_variant: None,
        });
        let mut failing = chars_rule("CUS-004.custom.a-failing", '　', ' ');
        failing.cases.push(RuleCase {
            name: "mismatched".to_owned(),
            input: "甲　乙".to_owned(),
            expect: Some("甲　乙".to_owned()),
            expect_no_change: false,
            expect_diagnostics: None,
            target_variant: None,
        });
        let rules = vec![passing, failing];
        let sheets = Sheets::minimal();
        let engine = Engine::new(&rules, &[], &sheets);
        let results = engine.run_cases(budget(super::DEFAULT_MAX_ROUNDS, None));
        assert_eq!(results.len(), 2);
        assert!(results[0].pass, "the matching expectation passes");
        assert!(!results[1].pass, "the mismatching expectation fails");
        assert!(
            results[1]
                .detail
                .as_deref()
                .is_some_and(|detail| detail.contains("expected")),
            "the failure names the expectation"
        );
    }

    #[test]
    fn declared_diagnostics_count_is_judged_against_delivered_findings() {
        let mut rule = chars_rule(CHARS, '　', ' ');
        rule.cases.push(RuleCase {
            name: "count matches".to_owned(),
            input: "甲　乙".to_owned(),
            expect: Some("甲 乙".to_owned()),
            expect_no_change: false,
            expect_diagnostics: Some(0),
            target_variant: None,
        });
        rule.cases.push(RuleCase {
            name: "count diverges".to_owned(),
            input: "甲　乙".to_owned(),
            expect: Some("甲 乙".to_owned()),
            expect_no_change: false,
            expect_diagnostics: Some(2),
            target_variant: None,
        });
        let rules = vec![rule];
        let sheets = Sheets::minimal();
        let engine = Engine::new(&rules, &[], &sheets);
        let results = engine.run_cases(budget(super::DEFAULT_MAX_ROUNDS, None));
        assert_eq!(results.len(), 2);
        assert!(results[0].pass, "the matching count passes");
        assert!(!results[1].pass, "the diverging count fails");
        assert!(
            results[1]
                .detail
                .as_deref()
                .is_some_and(|detail| detail.contains("diagnostics")),
            "the failure names the diagnostics count"
        );
    }

    fn quote_pair_rule(raw: &str) -> CompiledRule {
        let family = crate::scan::pairing::Family::double_quotes(('“', '”'));
        let body = Matcher::Pairs(
            crate::r#match::PairsGroup::try_new(vec![
                crate::r#match::PairsBody::try_new("double", family, false)
                    .unwrap_or_else(|error| panic!("fixture pair body must build: {error}")),
            ])
            .unwrap_or_else(|error| panic!("fixture pair group must build: {error}")),
        );
        let mut map = BTreeMap::new();
        map.insert("double".to_owned(), ('“', '”'));
        compiled(
            raw,
            body,
            CompiledEmit::PairMap { map, atomic: true },
            Status::Active,
        )
    }

    #[test]
    fn advised_identity_pairs_stay_silent() {
        let rule = quote_pair_rule("C2-022.punctuation.quote-straight");
        let rules = vec![rule];
        let advised = [rule_id("C2-022.punctuation.quote-straight")];
        let sel = selection(&[], &advised);
        let sheets = Sheets::minimal();
        let engine = Engine::new(&rules, &[], &sheets);
        let findings = engine
            .audit(&Field::plain("他说“好的。”之后走了。"), &sel)
            .unwrap_or_else(|error| panic!("audit must run: {error}"));
        assert!(
            findings.is_empty(),
            "a correctly paired curly quote has no candidate and no diagnostic: {findings:?}"
        );
    }

    #[test]
    fn advised_straight_pairs_report_per_candidate() {
        let rule = quote_pair_rule("C2-022.punctuation.quote-straight");
        let rules = vec![rule];
        let advised = [rule_id("C2-022.punctuation.quote-straight")];
        let sel = selection(&[], &advised);
        let sheets = Sheets::minimal();
        let engine = Engine::new(&rules, &[], &sheets);
        let findings = engine
            .audit(&Field::plain("他说:\"好的。\"之后走了。"), &sel)
            .unwrap_or_else(|error| panic!("audit must run: {error}"));
        assert!(
            !findings.is_empty(),
            "a straight pair has candidates and turns into diagnostics: {findings:?}"
        );
        assert!(
            findings.iter().all(|finding| finding.advisory()),
            "advised findings stay advisory: {findings:?}"
        );
    }

    #[test]
    fn run_error_messages_name_the_failed_stage() {
        let message = RunError::Structure(crate::scan::StructureError::ExternalOutOfBounds {
            span: Span::new(1, 2)
                .unwrap_or_else(|error| panic!("fixture span must be valid: {error}")),
            length: 1,
        })
        .to_string();
        assert!(
            message.contains("structure"),
            "the stage is named: {message}"
        );
    }
}
