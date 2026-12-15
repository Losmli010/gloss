//! 验收判据：修复前后的两次审计投影与两份文本到三档结论的纯判定。清零：点
//! 名的规则在修复后的审计里零诊断，且诊断无增、未点名文本未动、外部区域未
//! 动；改善：诊断只减不增，未点名文本与外部区域未动——采纳为新的底座继续
//! 修；劣化：其余情形，这一轮丢弃，底座不动。点名消失按规则计，不按跨度相
//! 交判——修复轮会改变长度、后续点名位置随之漂移，按旧坐标比对会漏判残余
//! 违约；规则级消除对漂移免疫。诊断有增、未点名文本有变或外部区域有变时既
//! 不判清零也不判改善。缘由（改后仍带着的诊断）只带规则号与位置，不带任何
//! 文本。未点名段的对齐是文本层面的包含判据——点名跨度之外的字面段按前缀
//! 锚、后缀锚加最左可行匹配保序出现，不追踪编辑本身：中段最左匹配在构造型
//! 输入上两个方向都可能出错，替换文偶然复写相邻原文时可误放行，字面自重叠
//! 时可误拒收，两个方向都不承诺；同输入两次判定逐位相同。

use std::collections::BTreeMap;

use crate::core::ids::RuleId;
use crate::core::span::Span;
use crate::engine::fold::merge_spans;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedDiagnostic {
    pub rule: RuleId,
    pub span: Span,
}

impl NamedDiagnostic {
    pub fn new(rule: RuleId, span: Span) -> Self {
        Self { rule, span }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Cleared,
    Improved,
    Worse,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Acceptance {
    pub outcome: Outcome,
    pub remaining: Vec<NamedDiagnostic>,
}

pub struct Assessment<'a> {
    pub named: &'a [NamedDiagnostic],
    pub before: &'a [NamedDiagnostic],
    pub after: &'a [NamedDiagnostic],
    pub before_text: &'a [char],
    pub after_text: &'a [char],
    pub before_external: &'a [Span],
    pub after_external: &'a [Span],
}

pub fn accept(a: &Assessment<'_>) -> Acceptance {
    let zones = named_zones(a.named, a.before_text.len());
    let untouched = outside_unchanged(a.before_text, a.after_text, &zones);
    let external = external_unchanged(
        a.before_text,
        a.before_external,
        a.after_text,
        a.after_external,
    );
    let growth = counts_grew(a.before, a.after);
    let shrunk = a.after.len() < a.before.len();
    let named_gone = a
        .named
        .iter()
        .all(|entry| a.after.iter().all(|left| left.rule != entry.rule));
    let outcome = if named_gone && !growth && untouched && external {
        Outcome::Cleared
    } else if !growth && shrunk && untouched && external {
        Outcome::Improved
    } else {
        Outcome::Worse
    };
    let mut remaining = a.after.to_vec();
    remaining.sort_by(|left, right| {
        left.rule
            .cmp(&right.rule)
            .then_with(|| left.span.cmp(&right.span))
    });
    Acceptance { outcome, remaining }
}

fn named_zones(named: &[NamedDiagnostic], bound: usize) -> Vec<Span> {
    let spans: Vec<Span> = named
        .iter()
        .filter_map(|entry| {
            let start = entry.span.start().min(bound);
            let end = entry.span.end().min(bound);
            Span::new(start, end)
                .ok()
                .filter(|zone| zone.start() < zone.end())
        })
        .collect();
    merge_spans(spans)
}

fn counts_grew(before: &[NamedDiagnostic], after: &[NamedDiagnostic]) -> bool {
    let mut delta: BTreeMap<&RuleId, isize> = BTreeMap::new();
    for entry in before {
        *delta.entry(&entry.rule).or_default() += 1;
    }
    for entry in after {
        *delta.entry(&entry.rule).or_default() -= 1;
    }
    delta.values().any(|&shift| shift < 0)
}

fn outside_unchanged(before: &[char], after: &[char], zones: &[Span]) -> bool {
    let Some(first) = zones.first() else {
        return before == after;
    };
    let head = before.get(..first.start()).unwrap_or(&[]);
    if after.get(..head.len()) != Some(head) {
        return false;
    }
    let mut lo = head.len();
    let tail = zones
        .last()
        .and_then(|last| before.get(last.end()..))
        .unwrap_or(&[]);
    let hi = if tail.is_empty() {
        after.len()
    } else {
        let Some(suffix_at) = after.len().checked_sub(tail.len()) else {
            return false;
        };
        if after.get(suffix_at..) != Some(tail) {
            return false;
        }
        suffix_at
    };
    if hi < lo {
        return false;
    }
    for (left, right) in zones.iter().zip(zones.iter().skip(1)) {
        let literal = before.get(left.end()..right.start()).unwrap_or(&[]);
        if literal.is_empty() {
            continue;
        }
        let Some(upper) = hi.checked_sub(literal.len()) else {
            return false;
        };
        let Some(at) = (lo..=upper).find(|&probe| contains_at(after, probe, literal)) else {
            return false;
        };
        lo = at + literal.len();
    }
    true
}

fn contains_at(haystack: &[char], at: usize, needle: &[char]) -> bool {
    haystack
        .get(at..at.saturating_add(needle.len()))
        .is_some_and(|window| window == needle)
}

fn region_contents<'a>(text: &'a [char], regions: &[Span]) -> Vec<Option<&'a [char]>> {
    let mut slices: Vec<Option<&'a [char]>> = regions
        .iter()
        .map(|region| text.get(region.start()..region.end()))
        .collect();
    slices.sort_unstable();
    slices
}

fn external_unchanged(
    before_text: &[char],
    before_external: &[Span],
    after_text: &[char],
    after_external: &[Span],
) -> bool {
    region_contents(before_text, before_external) == region_contents(after_text, after_external)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::ids::RuleId;

    const SPACING: &str = "CUS-003.custom.pangu-spacing";
    const FOREIGN: &str = "CUS-005.custom.container-mixed";

    fn rule(raw: &str) -> RuleId {
        RuleId::parse(raw).unwrap_or_else(|error| panic!("fixture rule id must parse: {error}"))
    }

    fn span(start: usize, end: usize) -> Span {
        Span::new(start, end).unwrap_or_else(|error| panic!("fixture span must be valid: {error}"))
    }

    fn spot(raw: &str, start: usize, end: usize) -> NamedDiagnostic {
        NamedDiagnostic::new(rule(raw), span(start, end))
    }

    fn chars(raw: &str) -> Vec<char> {
        raw.chars().collect()
    }

    fn judged(
        named: &[NamedDiagnostic],
        before: &[NamedDiagnostic],
        after: &[NamedDiagnostic],
        before_text: &[char],
        after_text: &[char],
    ) -> Acceptance {
        accept(&Assessment {
            named,
            before,
            after,
            before_text,
            after_text,
            before_external: &[],
            after_external: &[],
        })
    }

    #[test]
    fn cleared_when_every_named_spot_is_fixed_and_nothing_else_moves() {
        let named = vec![spot(SPACING, 2, 3)];
        let before = named.clone();
        let verdict = judged(&named, &before, &[], &chars("ab　cd"), &chars("ab cd"));
        assert_eq!(
            verdict.outcome,
            Outcome::Cleared,
            "the named spacing is fixed, the untouched frame rides intact"
        );
        assert!(verdict.remaining.is_empty(), "nothing remains");
    }

    #[test]
    fn improved_when_a_named_spot_survives_shifted_by_an_earlier_fix() {
        let named = vec![spot(SPACING, 1, 2), spot(SPACING, 3, 4)];
        let before = named.clone();
        let after = vec![spot(SPACING, 2, 3)];
        let verdict = judged(
            &named,
            &before,
            &after,
            &chars("甲　乙　丙"),
            &chars("甲乙　丙"),
        );
        assert_eq!(
            verdict.outcome,
            Outcome::Improved,
            "the surviving spot drifted left out of its old span; clearing here would \
             adopt a half-repaired reply"
        );
        assert_eq!(verdict.remaining, after);
    }

    #[test]
    fn improved_adopts_a_round_that_only_edits_named_spans() {
        let named = vec![spot(SPACING, 1, 2), spot(FOREIGN, 3, 4)];
        let before = named.clone();
        let after = vec![spot(FOREIGN, 3, 4)];
        let verdict = judged(
            &named,
            &before,
            &after,
            &chars("甲　乙　丙"),
            &chars("甲 乙　丙"),
        );
        assert_eq!(
            verdict.outcome,
            Outcome::Improved,
            "one of two named spots fixed, the rest untouched"
        );
        assert_eq!(verdict.remaining, after, "the rest rides as the reasons");
    }

    #[test]
    fn worse_when_the_edit_lands_outside_the_named_spans() {
        let named = vec![spot(FOREIGN, 1, 2)];
        let before = named.clone();
        let verdict = judged(&named, &before, &[], &chars("aXa"), &chars("bXa"));
        assert_eq!(
            verdict.outcome,
            Outcome::Worse,
            "the head char moved though nothing named covers it"
        );
    }

    #[test]
    fn improved_survives_length_changes_inside_the_named_spans() {
        let named = vec![spot(SPACING, 1, 2)];
        let before = vec![spot(SPACING, 1, 2), spot(SPACING, 3, 4)];
        let after = vec![spot(SPACING, 4, 5)];
        let verdict = judged(
            &named,
            &before,
            &after,
            &chars("甲　乙　丙"),
            &chars("甲某某乙　丙"),
        );
        assert_eq!(
            verdict.outcome,
            Outcome::Improved,
            "the zone grew by one char, the tail anchor still finds the surviving spot"
        );
        assert_eq!(verdict.remaining, after);
    }

    #[test]
    fn untouched_frame_reads_as_textual_containment_not_edit_tracking() {
        let named = vec![spot(SPACING, 1, 2), spot(SPACING, 3, 4)];
        let before = named.clone();
        let verdict = judged(
            &named,
            &before,
            &[],
            &chars("甲　好　丙"),
            &chars("甲某好丙"),
        );
        assert_eq!(
            verdict.outcome,
            Outcome::Cleared,
            "outside chars survive in order (the mid literal matched inside the zone \
             replacement); the frame is a textual containment check, not edit tracking"
        );
    }

    #[test]
    fn worse_when_an_external_region_is_rewritten() {
        let before_external = vec![span(1, 2)];
        let verdict = accept(&Assessment {
            named: &[],
            before: &[],
            after: &[],
            before_text: &chars("axb"),
            after_text: &chars("ayb"),
            before_external: &before_external,
            after_external: &before_external,
        });
        assert_eq!(
            verdict.outcome,
            Outcome::Worse,
            "the guarded region's content changed without a name"
        );
    }

    #[test]
    fn worse_while_named_diagnostics_persist() {
        let named = vec![spot(SPACING, 2, 3)];
        let before = named.clone();
        let after = named.clone();
        let verdict = judged(&named, &before, &after, &chars("ab　cd"), &chars("ab　cd"));
        assert_eq!(
            verdict.outcome,
            Outcome::Worse,
            "nothing decreased and the named spot still stands"
        );
    }

    #[test]
    fn cleared_keeps_the_unnamed_leftovers_in_the_reasons() {
        let named = vec![spot(SPACING, 1, 2)];
        let before = vec![spot(SPACING, 1, 2), spot(FOREIGN, 3, 4)];
        let after = vec![spot(FOREIGN, 3, 4)];
        let verdict = judged(
            &named,
            &before,
            &after,
            &chars("甲　乙丙"),
            &chars("甲 乙丙"),
        );
        assert_eq!(
            verdict.outcome,
            Outcome::Cleared,
            "everything named is gone; the unnamed leftover was never asked for"
        );
        assert_eq!(
            verdict.remaining, after,
            "the leftover rides as the reasons"
        );
    }
}

#[cfg(test)]
mod prop {
    use super::*;
    use crate::core::ids::RuleId;
    use proptest::prelude::prop::char as pchar;
    use proptest::prelude::prop::collection as pc;
    use proptest::prelude::*;

    type Pieces = (
        Vec<char>,
        Vec<char>,
        Vec<NamedDiagnostic>,
        Vec<NamedDiagnostic>,
        Vec<NamedDiagnostic>,
        Vec<Span>,
        Vec<Span>,
    );

    fn rule(index: usize) -> RuleId {
        let pool = [
            "CUS-003.custom.pangu-spacing",
            "CUS-005.custom.container-mixed",
            "C2-022.punctuation.quote-straight",
        ];
        RuleId::parse(pool[index % pool.len()])
            .unwrap_or_else(|error| panic!("fixture rule id must parse: {error}"))
    }

    fn text() -> impl Strategy<Value = Vec<char>> {
        pc::vec(
            prop_oneof![Just('　'), Just('，'), pchar::range('a', 'z')],
            0..=10,
        )
    }

    fn diagnostics() -> impl Strategy<Value = Vec<NamedDiagnostic>> {
        pc::vec((0usize..3, 0usize..=10, 1usize..=4), 0..=4).prop_map(|pieces| {
            pieces
                .into_iter()
                .map(|(index, start, len)| {
                    let span = Span::new(start, start + len)
                        .unwrap_or_else(|error| panic!("bounded fixtures stay valid: {error}"));
                    NamedDiagnostic::new(rule(index), span)
                })
                .collect()
        })
    }

    fn spans() -> impl Strategy<Value = Vec<Span>> {
        pc::vec((0usize..=10, 1usize..=4), 0..=3).prop_map(|pieces| {
            pieces
                .into_iter()
                .map(|(start, len)| {
                    Span::new(start, start + len)
                        .unwrap_or_else(|error| panic!("bounded fixtures stay valid: {error}"))
                })
                .collect()
        })
    }

    fn pieces() -> impl Strategy<Value = Pieces> {
        (
            text(),
            text(),
            diagnostics(),
            diagnostics(),
            diagnostics(),
            spans(),
            spans(),
        )
    }

    fn judged(input: &Pieces) -> Acceptance {
        accept(&Assessment {
            named: &input.2,
            before: &input.3,
            after: &input.4,
            before_text: &input.0,
            after_text: &input.1,
            before_external: &input.5,
            after_external: &input.6,
        })
    }

    proptest! {
        #[test]
        fn cleared_verdicts_only_when_named_diagnostics_are_gone(input in pieces()) {
            let verdict = judged(&input);
            if verdict.outcome == Outcome::Cleared {
                for entry in &input.2 {
                    let gone = input.4.iter().all(|left| left.rule != entry.rule);
                    prop_assert!(
                        gone,
                        "a named rule still reports diagnostics after a cleared verdict, \
                         wherever they drifted"
                    );
                }
            }
        }

        #[test]
        fn identical_rounds_clear_only_when_nothing_was_named(input in (text(), diagnostics())) {
            let named = input.1.clone();
            let before = named.clone();
            let after = named.clone();
            let regions = vec![
                Span::new(0, 1).unwrap_or_else(|error| panic!("bounded fixtures stay valid: {error}")),
            ];
            let round = (
                input.0.clone(),
                input.0.clone(),
                named,
                before,
                after,
                regions.clone(),
                regions,
            );
            let expected = if input.1.is_empty() {
                Outcome::Cleared
            } else {
                Outcome::Worse
            };
            prop_assert_eq!(
                judged(&round).outcome,
                expected,
                "a no-op round with named diagnostics is never cleared"
            );
        }

        #[test]
        fn grown_diagnostics_are_never_accepted(input in (text(), spans())) {
            let mut spots = input.1.clone();
            let fallback = Span::new(0, 1)
                .unwrap_or_else(|error| panic!("bounded fixtures stay valid: {error}"));
            while spots.len() < 3 {
                spots.push(fallback);
            }
            let span_at = |at: usize| spots[at];
            let before = vec![
                NamedDiagnostic::new(rule(0), span_at(0)),
                NamedDiagnostic::new(rule(1), span_at(1)),
                NamedDiagnostic::new(rule(2), span_at(2)),
            ];
            let after = vec![
                NamedDiagnostic::new(rule(0), span_at(0)),
                NamedDiagnostic::new(rule(0), span_at(1)),
            ];
            let grown = (
                input.0.clone(),
                input.0.clone(),
                Vec::new(),
                before,
                after,
                input.1.clone(),
                input.1,
            );
            prop_assert_eq!(
                judged(&grown).outcome,
                Outcome::Worse,
                "a rule gaining a diagnostic blocks the pass even while the total shrinks"
            );
        }

        #[test]
        fn edits_outside_named_spans_are_never_accepted(input in pieces()) {
            let mut moved = input.0.clone();
            let stray = if moved.first() == Some(&'x') { '，' } else { 'x' };
            match moved.first_mut() {
                Some(slot) => *slot = stray,
                None => moved.push(stray),
            }
            let named = vec![NamedDiagnostic::new(
                rule(0),
                Span::new(1, 2).unwrap_or_else(|error| panic!("bounded fixtures stay valid: {error}")),
            )];
            let before = named.clone();
            let case = (
                input.0.clone(),
                moved,
                named,
                before,
                Vec::new(),
                input.5.clone(),
                input.5.clone(),
            );
            prop_assert_eq!(judged(&case).outcome, Outcome::Worse, "the stray edit blocks both passes");
        }

        #[test]
        fn changed_external_regions_are_never_accepted(input in (text(), spans())) {
            let mut guarded = input.1.clone();
            let span = Span::new(0, 1)
                .unwrap_or_else(|error| panic!("bounded fixtures stay valid: {error}"));
            guarded.push(span);
            let case = (
                input.0.clone(),
                input.0.clone(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                input.1.clone(),
                guarded,
            );
            prop_assert_eq!(
                judged(&case).outcome,
                Outcome::Worse,
                "the region change blocks both passes"
            );
        }

        #[test]
        fn verdicts_repeat_on_identical_assessments(input in pieces()) {
            prop_assert_eq!(judged(&input), judged(&input), "same input, same verdict");
        }
    }
}
