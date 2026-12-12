//! 约束分流与兜底让开：裁决之前的逐候选分诊。判据次序沿用验证过的次序，
//! 硬避让在最前——它是求解层的强制，不靠逐条规则声明：候选与外部区域有
//! 任何一个字符重叠就让开。随后依次是避让（完全落入声明区域即弃）、限定
//! （声明辖区后，辖区之外即弃，空辖区即无处可动手）、保护区（完全落入即
//! 降级为只报的诊断）、白名单（完全落入他方登记区即让）、跨度上限（超限
//! 降级为只报的诊断——发现成立，改法太大）。被丢弃的候选不能占位，所以
//! 分流必须在调度之前。兜底让开一次过：标了兜底的规则，让开其他规则已
//! 报出或已改掉的字符位——参照面取分流后的修正候选与降级诊断，加只报
//! 规则的既报出；让开偏向静默，宁可少报，不可与更具体的规则重复报出。

use std::collections::HashSet;

use super::region::RegionTable;
use super::{Candidate, Diagnostic, DiagnosticReason, RelinquishReason, Relinquished, Report};
use crate::core::ids::RuleId;
use crate::core::span::Span;

#[derive(Debug, Clone, Default)]
pub(crate) struct Triage {
    pub fixes: Vec<Candidate>,
    pub diagnostics: Vec<Diagnostic>,
    pub relinquished: Vec<Relinquished>,
    pub fallback_rules: HashSet<RuleId>,
}

pub(crate) fn triage(
    candidates: Vec<Candidate>,
    external: &RegionTable,
    protected: &RegionTable,
) -> Triage {
    let mut outcome = Triage::default();
    for candidate in candidates {
        let span = candidate.edit().span();
        if candidate.constraints().fallback {
            outcome.fallback_rules.insert(candidate.rule().clone());
        }
        if external.intersects_any(&span) {
            outcome.relinquish(candidate, RelinquishReason::HardAvoid);
        } else if candidate.constraints().avoid.covers(&span) {
            outcome.relinquish(candidate, RelinquishReason::Avoided);
        } else if let Some(jurisdiction) = &candidate.constraints().jurisdiction
            && !jurisdiction.covers(&span)
        {
            outcome.relinquish(candidate, RelinquishReason::OutsideJurisdiction);
        } else if protected.covers(&span) {
            outcome.diagnostics.push(Diagnostic {
                rule: candidate.rule().clone(),
                span,
                reason: DiagnosticReason::ProtectedZone,
            });
        } else if candidate.constraints().whitelist.covers(&span) {
            outcome.relinquish(candidate, RelinquishReason::Whitelisted);
        } else if let Some(cap) = candidate.constraints().span_cap
            && span.len() > cap
        {
            outcome.diagnostics.push(Diagnostic {
                rule: candidate.rule().clone(),
                span,
                reason: DiagnosticReason::SpanCap { cap },
            });
        } else {
            outcome.fixes.push(candidate);
        }
    }
    outcome
}

pub(crate) fn yield_fallbacks(triage: &mut Triage, reports: &[Report]) {
    let mut claims: Vec<(RuleId, Span)> = triage
        .fixes
        .iter()
        .map(|candidate| (candidate.rule().clone(), candidate.edit().span()))
        .collect();
    claims.extend(
        triage
            .diagnostics
            .iter()
            .map(|diagnostic| (diagnostic.rule.clone(), diagnostic.span)),
    );
    claims.extend(
        reports
            .iter()
            .map(|report| (report.rule().clone(), report.span())),
    );

    let claimed_by_others = |rule: &RuleId, span: Span| {
        claims
            .iter()
            .any(|(claim_rule, claim_span)| claim_rule != rule && claim_span.intersects(&span))
    };

    let mut kept = Vec::with_capacity(triage.fixes.len());
    for candidate in triage.fixes.drain(..) {
        let span = candidate.edit().span();
        if candidate.constraints().fallback && claimed_by_others(candidate.rule(), span) {
            triage.relinquished.push(Relinquished {
                rule: candidate.rule().clone(),
                span,
                reason: RelinquishReason::FallbackClaimed,
            });
        } else {
            kept.push(candidate);
        }
    }
    triage.fixes = kept;

    let mut standing = Vec::with_capacity(triage.diagnostics.len());
    for diagnostic in triage.diagnostics.drain(..) {
        if triage.fallback_rules.contains(&diagnostic.rule)
            && claimed_by_others(&diagnostic.rule, diagnostic.span)
        {
            triage.relinquished.push(Relinquished {
                rule: diagnostic.rule.clone(),
                span: diagnostic.span,
                reason: RelinquishReason::FallbackClaimed,
            });
        } else {
            standing.push(diagnostic);
        }
    }
    triage.diagnostics = standing;
}

impl Triage {
    fn relinquish(&mut self, candidate: Candidate, reason: RelinquishReason) {
        self.relinquished.push(Relinquished {
            rule: candidate.rule().clone(),
            span: candidate.edit().span(),
            reason,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::edit::Edit;
    use crate::core::weight::{Authority, Bias, Confidence, Severity, Weight};
    use crate::solve::Constraints;

    fn span(start: usize, end: usize) -> Span {
        Span::new(start, end).unwrap_or_else(|error| panic!("fixture span must be valid: {error}"))
    }

    fn rule(raw: &str) -> RuleId {
        RuleId::parse(raw).unwrap_or_else(|error| panic!("fixture rule id must parse: {error}"))
    }

    fn table(spans: Vec<Span>) -> RegionTable {
        RegionTable::try_new(spans)
            .unwrap_or_else(|error| panic!("fixture table must be well-formed: {error}"))
    }

    fn candidate(raw: &str, start: usize, end: usize) -> Candidate {
        let edit = Edit::new(span(start, end), vec!['x'])
            .unwrap_or_else(|error| panic!("fixture edit must be valid: {error}"));
        let weight = Weight::compute(
            Severity::Error,
            Confidence::new(100)
                .unwrap_or_else(|error| panic!("fixture confidence must be valid: {error}")),
            Authority::A,
            Bias::new(0).unwrap_or_else(|error| panic!("fixture bias must be valid: {error}")),
        );
        Candidate::new(edit, rule(raw), 0, weight, Constraints::default())
    }

    fn triage_of(candidates: Vec<Candidate>) -> Triage {
        triage(candidates, &RegionTable::default(), &RegionTable::default())
    }

    #[test]
    fn hard_avoidance_yields_on_any_shared_position() {
        let external = table(vec![span(9, 13)]);
        let shared = candidate("C5-032.mixed.paren-latin-strip", 10, 12);
        let outcome = triage(vec![shared], &external, &RegionTable::default());
        assert!(outcome.fixes.is_empty());
        assert_eq!(outcome.relinquished[0].reason, RelinquishReason::HardAvoid);
        let touching = candidate("C5-032.mixed.paren-latin-strip", 13, 15);
        let outcome = triage(vec![touching], &external, &RegionTable::default());
        assert_eq!(
            outcome.fixes.len(),
            1,
            "touching shares nothing, the fix stands"
        );
    }

    #[test]
    fn declared_avoid_drops_fully_contained_candidates() {
        let avoid = table(vec![span(3, 8)]);
        let constraints = Constraints {
            avoid: avoid.clone(),
            ..Constraints::default()
        };
        let inside = {
            let base = candidate("C1-001.character.zero-width-space", 4, 6);
            Candidate::new(
                base.edit().clone(),
                base.rule().clone(),
                0,
                base.weight(),
                constraints.clone(),
            )
        };
        let outcome = triage_of(vec![inside]);
        assert_eq!(outcome.relinquished[0].reason, RelinquishReason::Avoided);
        let crossing = {
            let base = candidate("C1-001.character.zero-width-space", 2, 9);
            Candidate::new(
                base.edit().clone(),
                base.rule().clone(),
                0,
                base.weight(),
                constraints,
            )
        };
        let outcome = triage_of(vec![crossing]);
        assert_eq!(
            outcome.fixes.len(),
            1,
            "avoid judges containment, not intersection"
        );
    }

    #[test]
    fn jurisdiction_bounds_the_rule_to_its_declared_regions() {
        let inside_constraints = Constraints {
            jurisdiction: Some(table(vec![span(5, 10)])),
            ..Constraints::default()
        };
        let empty_constraints = Constraints {
            jurisdiction: Some(RegionTable::default()),
            ..Constraints::default()
        };
        let build = |constraints: &Constraints, start: usize, end: usize| {
            let base = candidate("C5-007.mixed.ellipsis-in-bridge", start, end);
            Candidate::new(
                base.edit().clone(),
                base.rule().clone(),
                0,
                base.weight(),
                constraints.clone(),
            )
        };
        let inside = triage_of(vec![build(&inside_constraints, 6, 9)]);
        assert_eq!(inside.fixes.len(), 1);
        let outside = triage_of(vec![build(&inside_constraints, 1, 4)]);
        assert_eq!(
            outside.relinquished[0].reason,
            RelinquishReason::OutsideJurisdiction
        );
        let barren = triage_of(vec![build(&empty_constraints, 6, 9)]);
        assert!(
            barren.fixes.is_empty() && barren.diagnostics.is_empty(),
            "a declared but empty jurisdiction leaves nowhere to work"
        );
    }

    #[test]
    fn protected_zones_and_span_caps_demote_instead_of_dropping() {
        let protected = table(vec![span(2, 6)]);
        let in_zone = candidate("C2-039.numeral.hyphen-in-identifier", 3, 5);
        let outcome = triage(vec![in_zone], &RegionTable::default(), &protected);
        assert!(outcome.fixes.is_empty() && outcome.relinquished.is_empty());
        assert_eq!(outcome.diagnostics.len(), 1);
        assert_eq!(
            outcome.diagnostics[0].reason,
            DiagnosticReason::ProtectedZone
        );
        let capped = Constraints {
            span_cap: Some(4),
            ..Constraints::default()
        };
        let too_wide = {
            let base = candidate("C2-022.punctuation.quote-straight", 1, 7);
            Candidate::new(
                base.edit().clone(),
                base.rule().clone(),
                0,
                base.weight(),
                capped.clone(),
            )
        };
        let at_cap = {
            let base = candidate("C2-022.punctuation.quote-straight", 1, 5);
            Candidate::new(
                base.edit().clone(),
                base.rule().clone(),
                0,
                base.weight(),
                capped,
            )
        };
        let outcome = triage_of(vec![too_wide, at_cap]);
        assert_eq!(outcome.diagnostics.len(), 1);
        assert_eq!(
            outcome.diagnostics[0].reason,
            DiagnosticReason::SpanCap { cap: 4 },
            "the finding stands, the fix was too big"
        );
        assert_eq!(outcome.fixes.len(), 1, "at-cap spans still fix");
    }

    #[test]
    fn whitelist_yields_and_the_check_order_sticks() {
        let whitelisted = Constraints {
            whitelist: table(vec![span(1, 4)]),
            ..Constraints::default()
        };
        let registered = {
            let base = candidate("CUS-008.custom.bare-terms", 1, 4);
            Candidate::new(
                base.edit().clone(),
                base.rule().clone(),
                0,
                base.weight(),
                whitelisted,
            )
        };
        let outcome = triage_of(vec![registered]);
        assert_eq!(
            outcome.relinquished[0].reason,
            RelinquishReason::Whitelisted
        );
        let layered = Constraints {
            avoid: table(vec![span(1, 4)]),
            whitelist: table(vec![span(1, 4)]),
            ..Constraints::default()
        };
        let both = {
            let base = candidate("C2-022.punctuation.quote-straight", 2, 3);
            Candidate::new(
                base.edit().clone(),
                base.rule().clone(),
                0,
                base.weight(),
                layered,
            )
        };
        let outcome = triage_of(vec![both]);
        assert_eq!(
            outcome.relinquished[0].reason,
            RelinquishReason::Avoided,
            "avoid is judged before the whitelist"
        );
    }

    #[test]
    fn fallback_rules_yield_to_other_rules_claims() {
        let specific = candidate("C2-022.punctuation.quote-straight", 3, 8);
        let complement = {
            let base = candidate("CUS-001.custom.allow-complement", 4, 6);
            Candidate::new(
                base.edit().clone(),
                base.rule().clone(),
                0,
                base.weight(),
                Constraints {
                    fallback: true,
                    ..Constraints::default()
                },
            )
        };
        let alone = {
            let base = candidate("CUS-001.custom.allow-complement", 20, 22);
            Candidate::new(
                base.edit().clone(),
                base.rule().clone(),
                0,
                base.weight(),
                Constraints {
                    fallback: true,
                    ..Constraints::default()
                },
            )
        };
        let mut outcome = triage_of(vec![complement, alone, specific.clone()]);
        yield_fallbacks(&mut outcome, &[]);
        assert_eq!(
            outcome.fixes.len(),
            2,
            "the unclaimed fallback stays, the claimed one yields"
        );
        assert_eq!(
            outcome.relinquished[0].reason,
            RelinquishReason::FallbackClaimed
        );
        let competing = candidate("CUS-001.custom.allow-complement", 3, 8);
        let mut outcome = triage_of(vec![competing, specific]);
        yield_fallbacks(&mut outcome, &[]);
        assert_eq!(
            outcome.fixes.len(),
            2,
            "a plain rule does not yield even on a shared span"
        );
    }

    #[test]
    fn fallback_yields_to_reports_and_demoted_diagnostics() {
        let complement = {
            let base = candidate("CUS-001.custom.allow-complement", 3, 6);
            Candidate::new(
                base.edit().clone(),
                base.rule().clone(),
                0,
                base.weight(),
                Constraints {
                    fallback: true,
                    ..Constraints::default()
                },
            )
        };
        let mut outcome = triage_of(vec![complement]);
        let reports = vec![Report::new(rule("C5-034.mixed.latin-stray"), span(5, 9))];
        yield_fallbacks(&mut outcome, &reports);
        assert!(outcome.fixes.is_empty(), "a report claims the position too");
        assert_eq!(
            outcome.relinquished[0].reason,
            RelinquishReason::FallbackClaimed
        );
        assert_eq!(outcome.fallback_rules.len(), 1);
    }

    #[test]
    fn fallback_diagnostics_yield_like_candidates() {
        let protected = table(vec![span(2, 6)]);
        let build = |fallback: bool| {
            let base = candidate("CUS-001.custom.allow-complement", 3, 5);
            Candidate::new(
                base.edit().clone(),
                base.rule().clone(),
                0,
                base.weight(),
                Constraints {
                    fallback,
                    ..Constraints::default()
                },
            )
        };
        let mut outcome = triage(vec![build(true)], &RegionTable::default(), &protected);
        let reports = vec![Report::new(
            rule("C2-022.punctuation.quote-straight"),
            span(4, 7),
        )];
        yield_fallbacks(&mut outcome, &reports);
        assert!(
            outcome.diagnostics.is_empty(),
            "the demoted fallback finding yields to the report"
        );
        assert_eq!(
            outcome.relinquished[0].reason,
            RelinquishReason::FallbackClaimed
        );
        let mut outcome = triage(vec![build(false)], &RegionTable::default(), &protected);
        yield_fallbacks(&mut outcome, &reports);
        assert_eq!(
            outcome.diagnostics.len(),
            1,
            "a plain rule's demoted finding stands"
        );
    }
}

#[cfg(test)]
mod prop {
    use super::*;
    use crate::core::edit::Edit;
    use crate::core::weight::{Authority, Bias, Confidence, Severity, Weight};
    use crate::solve::{Audit, Constraints};
    use proptest::prelude::*;

    const RULE_POOL: [&str; 4] = [
        "C1-001.character.zero-width-space",
        "C2-022.punctuation.quote-straight",
        "C5-032.mixed.paren-latin-strip",
        "CUS-001.custom.allow-complement",
    ];

    fn positioned_spans() -> impl Strategy<Value = Vec<Span>> {
        proptest::collection::vec((0usize..=40, 1usize..=12), 0..=6).prop_map(|pieces| {
            pieces
                .into_iter()
                .map(|(start, len)| {
                    Span::new(start, start + len)
                        .unwrap_or_else(|error| panic!("bounded fixture spans stay valid: {error}"))
                })
                .collect()
        })
    }

    fn well_formed_spans() -> impl Strategy<Value = Vec<Span>> {
        proptest::collection::vec((0usize..=40, 1usize..=12), 0..=5).prop_map(|pieces| {
            let mut spans = Vec::with_capacity(pieces.len());
            let mut cursor = 0usize;
            for (gap, len) in pieces {
                cursor += gap;
                spans.push(
                    Span::new(cursor, cursor + len).unwrap_or_else(|error| {
                        panic!("bounded fixture spans stay valid: {error}")
                    }),
                );
                cursor += len;
            }
            spans
        })
    }

    fn table_of(spans: Vec<Span>) -> RegionTable {
        RegionTable::try_new(spans)
            .unwrap_or_else(|error| panic!("strategy tables stay well-formed: {error}"))
    }

    fn audits() -> impl Strategy<Value = Audit> {
        (
            well_formed_spans(),
            positioned_spans(),
            well_formed_spans(),
            positioned_spans(),
            proptest::collection::vec(0u8..4, 0..=6),
        )
            .prop_map(
                |(external_spans, candidate_spans, avoid_spans, report_spans, owners)| {
                    let rules: Vec<RuleId> = RULE_POOL
                        .iter()
                        .map(|raw| RuleId::parse(raw).expect("pool ids parse"))
                        .collect();
                    let weight = Weight::compute(
                        Severity::Warning,
                        Confidence::new(80).expect("fixture"),
                        Authority::C,
                        Bias::new(0).expect("fixture"),
                    );
                    let avoid = table_of(avoid_spans);
                    let candidates: Vec<Candidate> = candidate_spans
                        .iter()
                        .zip(owners.iter())
                        .map(|(span, owner)| candidate_of(&rules, *owner, *span, weight, &avoid))
                        .collect();
                    let reports = report_spans
                        .iter()
                        .zip(rules.iter().cycle())
                        .map(|(span, rule)| Report::new(rule.clone(), *span))
                        .collect();
                    Audit {
                        candidates,
                        reports,
                        external: table_of(external_spans),
                        protected: RegionTable::default(),
                    }
                },
            )
    }

    fn candidate_of(
        rules: &[RuleId],
        owner: u8,
        span: Span,
        weight: Weight,
        avoid: &RegionTable,
    ) -> Candidate {
        let edit = Edit::new(span, vec!['x']).expect("strategy spans are non-empty");
        let rule = rules[owner as usize].clone();
        let constraints = match owner as usize {
            0 => Constraints {
                avoid: avoid.clone(),
                ..Constraints::default()
            },
            3 => Constraints {
                fallback: true,
                ..Constraints::default()
            },
            _ => Constraints::default(),
        };
        Candidate::new(edit, rule, 0, weight, constraints)
    }

    fn landed(verdict: &crate::solve::Verdict) -> Vec<(RuleId, Span)> {
        verdict
            .edits
            .edits()
            .iter()
            .zip(verdict.owners.iter())
            .map(|(edit, rule)| (rule.clone(), edit.span()))
            .collect()
    }

    fn outputs(verdict: &crate::solve::Verdict) -> Vec<(RuleId, Span)> {
        let mut found = landed(verdict);
        found.extend(
            verdict
                .diagnostics
                .iter()
                .map(|diagnostic| (diagnostic.rule.clone(), diagnostic.span)),
        );
        found
    }

    proptest! {
        #[test]
        fn hard_avoidance_keeps_landed_fixes_off_external_regions(
            audit in audits(),
        ) {
            let verdict = crate::solve::solve(audit.clone())
                .unwrap_or_else(|error| panic!("audits without extra constraints must solve: {error}"));
            for edit in verdict.edits.edits() {
                prop_assert!(
                    !audit.external.intersects_any(&edit.span()),
                    "a landed fix must not share a position with an external region"
                );
            }
        }

        #[test]
        fn declared_avoid_keeps_outputs_off_the_avoid_regions(
            audit in audits(),
        ) {
            let verdict = crate::solve::solve(audit.clone())
                .unwrap_or_else(|error| panic!("audits without extra constraints must solve: {error}"));
            let avoid = audit
                .candidates
                .iter()
                .find(|candidate| !candidate.constraints().avoid.is_empty())
                .map(|candidate| (candidate.rule().clone(), candidate.constraints().avoid.clone()));
            if let Some((avoid_rule, regions)) = avoid {
                for (rule, span) in outputs(&verdict) {
                    if rule == avoid_rule {
                        prop_assert!(
                            !regions.covers(&span),
                            "a rule's output must not land inside its own avoid region"
                        );
                    }
                }
            }
        }

        #[test]
        fn fallback_outputs_never_share_positions_with_other_rules_claims(
            audit in audits(),
        ) {
            let fallback_rules: Vec<RuleId> = audit
                .candidates
                .iter()
                .filter(|candidate| candidate.constraints().fallback)
                .map(|candidate| candidate.rule().clone())
                .collect();
            let verdict = crate::solve::solve(audit.clone())
                .unwrap_or_else(|error| panic!("audits without extra constraints must solve: {error}"));
            let claims: Vec<(RuleId, Span)> = landed(&verdict)
                .into_iter()
                .chain(
                    verdict
                        .diagnostics
                        .iter()
                        .map(|diagnostic| (diagnostic.rule.clone(), diagnostic.span)),
                )
                .chain(
                    audit
                        .reports
                        .iter()
                        .map(|report| (report.rule().clone(), report.span())),
                )
                .collect();
            for (rule, span) in outputs(&verdict) {
                if fallback_rules.contains(&rule) {
                    for (claim_rule, claim_span) in &claims {
                        prop_assert!(
                            claim_rule == &rule || !claim_span.intersects(&span),
                            "a fallback output must not share a position with another rule's claim"
                        );
                    }
                }
            }
        }
    }
}
