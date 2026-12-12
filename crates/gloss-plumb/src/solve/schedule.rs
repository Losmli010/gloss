//! 四步裁决：去重、互斥组、禁斥、加权区间调度——沿用验证过的次序，区间
//! 图上动态规划给精确最优。全程只看排序键与跨度：权重降序起头，同权重按
//! 起点、终点、规则号、方案号，替换字节做末位消歧——全序且确定，不依赖
//! 输入先后。去重按跨度与替换逐位同则并；互斥组按组名与跨度分桶，同桶留
//! 最高；禁斥按任一方向声明成对消解，留权高者；调度按右端点排序后动态
//! 规划，六十四位整数累计不溢出。被排除的候选逐条带缘由进放弃清单；选中
//! 集的互不相交由调度保证，交已证不相交的校验装配。

use std::collections::{HashMap, HashSet};

use super::{Candidate, RelinquishReason, Relinquished};
use crate::core::edit::Edit;
use crate::core::ids::RuleId;
use crate::core::span::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub span: Span,
    pub weight: u32,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Scheduled {
    pub chosen: Vec<Edit>,
    pub owners: Vec<RuleId>,
    pub relinquished: Vec<Relinquished>,
}

pub(crate) fn adjudicate(fixes: Vec<Candidate>) -> Scheduled {
    let mut ranked = fixes;
    ranked.sort_by(Candidate::precedes);
    let mut outcome = Scheduled::default();
    let unique = dedupe(ranked, &mut outcome.relinquished);
    let grouped = resolve_mutex(unique, &mut outcome.relinquished);
    let survivors = resolve_forbids(grouped, &mut outcome.relinquished);
    schedule_selection(survivors, &mut outcome);
    outcome
}

fn dedupe(ranked: Vec<Candidate>, dropped: &mut Vec<Relinquished>) -> Vec<Candidate> {
    let mut kept: HashMap<(Span, Vec<char>), RuleId> = HashMap::new();
    let mut unique = Vec::with_capacity(ranked.len());
    for candidate in ranked {
        let span = candidate.edit().span();
        let key = (span, candidate.edit().replacement().to_vec());
        match kept.get(&key) {
            Some(kept_rule) => dropped.push(Relinquished {
                rule: candidate.rule().clone(),
                span,
                reason: RelinquishReason::Duplicate {
                    kept: kept_rule.clone(),
                },
            }),
            None => {
                kept.insert(key, candidate.rule().clone());
                unique.push(candidate);
            }
        }
    }
    unique
}

fn resolve_mutex(ranked: Vec<Candidate>, dropped: &mut Vec<Relinquished>) -> Vec<Candidate> {
    let mut winners: HashMap<(String, Span), usize> = HashMap::new();
    let mut kept: Vec<Option<Candidate>> = Vec::with_capacity(ranked.len());
    for candidate in ranked {
        let span = candidate.edit().span();
        let slot = candidate
            .constraints()
            .mutex_group
            .as_ref()
            .map(|group| (group.clone(), span));
        let winner = slot.as_ref().and_then(|key| winners.get(key).copied());
        match winner {
            Some(index) => dropped.push(Relinquished {
                rule: candidate.rule().clone(),
                span,
                reason: RelinquishReason::MutexGroup {
                    kept: kept
                        .get(index)
                        .and_then(|slot| slot.as_ref())
                        .map_or_else(|| candidate.rule().clone(), |held| held.rule().clone()),
                },
            }),
            None => {
                if let Some(key) = slot {
                    winners.insert(key, kept.len());
                }
                kept.push(Some(candidate));
            }
        }
    }
    kept.into_iter().flatten().collect()
}

fn resolve_forbids(ranked: Vec<Candidate>, dropped: &mut Vec<Relinquished>) -> Vec<Candidate> {
    let forbids = |from: &Candidate, target: &Candidate| {
        from.constraints()
            .forbids
            .iter()
            .any(|forbidden| forbidden == target.rule())
    };
    let mut lost: HashSet<usize> = HashSet::new();
    for (first, earlier) in ranked.iter().enumerate() {
        if lost.contains(&first) {
            continue;
        }
        for (second, later) in ranked.iter().enumerate() {
            if second <= first || lost.contains(&second) || !earlier.edit().overlaps(later.edit()) {
                continue;
            }
            if forbids(earlier, later) || forbids(later, earlier) {
                lost.insert(second);
                dropped.push(Relinquished {
                    rule: later.rule().clone(),
                    span: later.edit().span(),
                    reason: RelinquishReason::Forbidden {
                        kept: earlier.rule().clone(),
                    },
                });
            }
        }
    }
    ranked
        .into_iter()
        .enumerate()
        .filter(|(position, _)| !lost.contains(position))
        .map(|(_, candidate)| candidate)
        .collect()
}

fn schedule_selection(survivors: Vec<Candidate>, outcome: &mut Scheduled) {
    let entries: Vec<Entry> = survivors
        .iter()
        .map(|candidate| Entry {
            span: candidate.edit().span(),
            weight: candidate.weight().value(),
        })
        .collect();
    let taken: HashSet<usize> = max_weight_disjoint(&entries).into_iter().collect();
    for (position, candidate) in survivors.into_iter().enumerate() {
        if taken.contains(&position) {
            outcome.chosen.push(candidate.edit().clone());
            outcome.owners.push(candidate.rule().clone());
        } else {
            outcome.relinquished.push(Relinquished {
                rule: candidate.rule().clone(),
                span: candidate.edit().span(),
                reason: RelinquishReason::LostWeight,
            });
        }
    }
}

pub fn max_weight_disjoint(entries: &[Entry]) -> Vec<usize> {
    let count = entries.len();
    if count == 0 {
        return Vec::new();
    }
    let mut ordered: Vec<[usize; 4]> = entries
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            [
                entry.span.end(),
                entry.span.start(),
                index,
                usize::try_from(entry.weight).unwrap_or(0),
            ]
        })
        .collect();
    ordered.sort_unstable();
    let ends: Vec<usize> = ordered.iter().map(|row| row[0]).collect();

    let mut best: Vec<u64> = Vec::with_capacity(count + 1);
    let mut took: Vec<bool> = Vec::with_capacity(count + 1);
    best.push(0);
    took.push(false);
    for row in ordered.iter() {
        let skip = best.last().copied().unwrap_or(0);
        let back = ends.partition_point(|&end| end <= row[1]);
        let take = best
            .get(back)
            .copied()
            .unwrap_or(0)
            .saturating_add(u64::try_from(row[3]).unwrap_or(0));
        let better = take > skip;
        best.push(if better { take } else { skip });
        took.push(better);
    }

    let mut chosen: Vec<usize> = Vec::new();
    let mut cursor = count;
    while cursor > 0 {
        if took.get(cursor).copied().unwrap_or(false)
            && let Some(row) = ordered.get(cursor - 1)
        {
            chosen.push(row[2]);
            cursor = ends.partition_point(|&end| end <= row[1]);
            continue;
        }
        cursor -= 1;
    }
    chosen.reverse();
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::edit::Edit;
    use crate::core::ids::RuleId;
    use crate::core::weight::{Authority, Bias, Confidence, Severity, Weight};
    use crate::solve::Constraints;

    fn rule(raw: &str) -> RuleId {
        RuleId::parse(raw).unwrap_or_else(|error| panic!("fixture rule id must parse: {error}"))
    }

    fn span(start: usize, end: usize) -> Span {
        Span::new(start, end).unwrap_or_else(|error| panic!("fixture span must be valid: {error}"))
    }

    fn weight(percent: u8) -> Weight {
        Weight::compute(
            Severity::Error,
            Confidence::new(percent)
                .unwrap_or_else(|error| panic!("fixture confidence must be valid: {error}")),
            Authority::B,
            Bias::new(0).unwrap_or_else(|error| panic!("fixture bias must be valid: {error}")),
        )
    }

    fn candidate(raw: &str, start: usize, end: usize, text: &str, percent: u8) -> Candidate {
        let edit = Edit::new(span(start, end), text.chars().collect())
            .unwrap_or_else(|error| panic!("fixture edit must be valid: {error}"));
        Candidate::new(edit, rule(raw), 0, weight(percent), Constraints::default())
    }

    fn grouped(raw: &str, group: &str, start: usize, end: usize, text: &str) -> Candidate {
        with_constraints(
            candidate(raw, start, end, text, 90),
            Constraints {
                mutex_group: Some(group.to_owned()),
                ..Constraints::default()
            },
        )
    }

    fn with_constraints(base: Candidate, constraints: Constraints) -> Candidate {
        Candidate::new(
            base.edit().clone(),
            base.rule().clone(),
            base.scheme(),
            base.weight(),
            constraints,
        )
    }

    fn chosen_spans(outcome: &Scheduled) -> Vec<(usize, usize)> {
        outcome
            .chosen
            .iter()
            .map(|edit| (edit.span().start(), edit.span().end()))
            .collect()
    }

    fn reasons(outcome: &Scheduled) -> Vec<(usize, usize, &RelinquishReason)> {
        outcome
            .relinquished
            .iter()
            .map(|entry| (entry.span.start(), entry.span.end(), &entry.reason))
            .collect()
    }

    #[test]
    fn duplicates_collapse_onto_the_higher_ranked_candidate() {
        let strong = candidate("C2-022.punctuation.quote-straight", 3, 6, "，", 98);
        let weak = candidate("CUS-001.custom.allow-complement", 3, 6, "，", 60);
        let outcome = adjudicate(vec![weak, strong]);
        assert_eq!(chosen_spans(&outcome), vec![(3, 6)]);
        assert_eq!(
            reasons(&outcome),
            vec![(
                3,
                6,
                &RelinquishReason::Duplicate {
                    kept: rule("C2-022.punctuation.quote-straight"),
                }
            )]
        );
    }

    #[test]
    fn mutex_groups_keep_one_per_group_per_span() {
        let first = grouped("C3-040.numeral.ratio-colon-mix", "ratio", 2, 5, "比");
        let second = grouped("C3-041.numeral.ratio-colon-mix", "ratio", 2, 5, "∶");
        let elsewhere = grouped("C3-040.numeral.ratio-colon-mix", "ratio", 8, 11, "点");
        let outcome = adjudicate(vec![second, elsewhere, first]);
        assert_eq!(
            chosen_spans(&outcome),
            vec![(2, 5), (8, 11)],
            "same group at a different span is not mutex"
        );
        let lost = outcome
            .relinquished
            .iter()
            .filter(|entry| matches!(entry.reason, RelinquishReason::MutexGroup { .. }))
            .count();
        assert_eq!(lost, 1, "one loser inside the shared bucket");
    }

    #[test]
    fn forbids_resolve_pairwise_in_either_declaration_direction() {
        let declarer = with_constraints(
            candidate("C2-022.punctuation.quote-straight", 1, 4, "a", 98),
            Constraints {
                forbids: vec![rule("CUS-001.custom.allow-complement")],
                ..Constraints::default()
            },
        );
        let victim = candidate("CUS-001.custom.allow-complement", 2, 6, "b", 60);
        let counter = with_constraints(
            candidate("CUS-001.custom.allow-complement", 10, 12, "c", 40),
            Constraints {
                forbids: vec![rule("C2-022.punctuation.quote-straight")],
                ..Constraints::default()
            },
        );
        let stronger = candidate("C2-022.punctuation.quote-straight", 9, 13, "d", 98);
        let outcome = adjudicate(vec![victim, stronger, counter, declarer]);
        assert_eq!(
            chosen_spans(&outcome),
            vec![(1, 4), (9, 13)],
            "both declarers face their counterparts, weight keeps the higher"
        );
        let forbidden: Vec<(usize, usize, &RuleId)> = outcome
            .relinquished
            .iter()
            .filter_map(|entry| match &entry.reason {
                RelinquishReason::Forbidden { kept } => {
                    Some((entry.span.start(), entry.span.end(), kept))
                }
                _ => None,
            })
            .collect();
        let straight = rule("C2-022.punctuation.quote-straight");
        assert_eq!(
            forbidden,
            vec![(2, 6, &straight), (10, 12, &straight)],
            "the victim loses to its declarer, the weaker counter declarer loses too"
        );
        assert_eq!(
            outcome.relinquished.len(),
            forbidden.len(),
            "no other candidate was dropped"
        );
    }

    #[test]
    fn scheduling_picks_the_exact_optimum_on_a_known_case() {
        let wide = candidate("C1-001.character.zero-width-space", 0, 10, "w", 90);
        let left = candidate("C2-022.punctuation.quote-straight", 0, 5, "l", 90);
        let right = candidate("C2-023.punctuation.quote-straight-single", 5, 10, "r", 90);
        let outcome = adjudicate(vec![wide, left, right]);
        assert_eq!(
            chosen_spans(&outcome).len(),
            2,
            "two fifties beat one ninety over the same line"
        );
        assert_eq!(outcome.chosen.len() + outcome.relinquished.len(), 3);
    }

    #[test]
    fn adjudication_is_deterministic_regardless_of_input_order() {
        let one = candidate("C2-022.punctuation.quote-straight", 1, 4, "a", 90);
        let two = candidate("C2-023.punctuation.quote-straight-single", 3, 6, "b", 90);
        let forward = adjudicate(vec![one.clone(), two.clone()]);
        let backward = adjudicate(vec![two, one]);
        assert_eq!(
            chosen_spans(&forward),
            chosen_spans(&backward),
            "same input in either order, same chosen set"
        );
        assert_eq!(reasons(&forward), reasons(&backward));
    }

    #[test]
    fn selection_returns_original_indices_of_the_optimum() {
        let entries = [
            Entry {
                span: span(0, 3),
                weight: 900,
            },
            Entry {
                span: span(2, 5),
                weight: 800,
            },
            Entry {
                span: span(4, 7),
                weight: 900,
            },
        ];
        assert_eq!(
            max_weight_disjoint(&entries),
            vec![0, 2],
            "the touching pair outweighs the middle"
        );
        assert!(max_weight_disjoint(&[]).is_empty());
        let lone = [Entry {
            span: span(1, 2),
            weight: 500,
        }];
        assert_eq!(max_weight_disjoint(&lone), vec![0]);
    }
}

#[cfg(test)]
mod prop {
    use super::*;
    use proptest::prelude::*;

    fn entries() -> impl Strategy<Value = Vec<Entry>> {
        proptest::collection::vec((0usize..=60, 1usize..=30, 1u32..=20_000), 0..=8).prop_map(
            |pieces| {
                pieces
                    .into_iter()
                    .map(|(start, len, weight)| Entry {
                        span: Span::new(start, start + len).unwrap_or_else(|error| {
                            panic!("bounded fixture spans stay valid: {error}")
                        }),
                        weight,
                    })
                    .collect()
            },
        )
    }

    fn subset_weight(entries: &[Entry], mask: usize) -> Option<u64> {
        let mut total = 0u64;
        let mut picked: Vec<Span> = Vec::new();
        for (position, entry) in entries.iter().enumerate() {
            if mask & (1 << position) == 0 {
                continue;
            }
            if picked.iter().any(|span| span.intersects(&entry.span)) {
                return None;
            }
            picked.push(entry.span);
            total += u64::from(entry.weight);
        }
        Some(total)
    }

    proptest! {
        #[test]
        fn scheduling_is_optimal_against_every_disjoint_subset(
            entries in entries(),
        ) {
            let chosen = max_weight_disjoint(&entries);
            let mut chosen_weight = 0u64;
            let mut pairwise_disjoint = true;
            for (first, at_first) in chosen.iter().enumerate() {
                chosen_weight += u64::from(entries[*at_first].weight);
                for at_second in &chosen[first + 1..] {
                    pairwise_disjoint &= !entries[*at_first]
                        .span
                        .intersects(&entries[*at_second].span);
                }
            }
            prop_assert!(pairwise_disjoint, "the chosen set must itself be disjoint");
            let mut best_subset = 0u64;
            for mask in 0..(1usize << entries.len()) {
                best_subset = best_subset.max(subset_weight(&entries, mask).unwrap_or(0));
            }
            prop_assert_eq!(
                chosen_weight,
                best_subset,
                "the schedule must reach the best disjoint subset exactly"
            );
        }
    }
}
