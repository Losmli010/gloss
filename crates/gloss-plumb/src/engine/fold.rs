//! 命中折算：匹配层命中到裁决层候选的单向折算——按产出形态折成候选编辑，
//! 折算不出目标的命中交回空集，由运行入口降级为只报发现。避让声明按区域名
//! 折成结构层的区域种类并集（重叠并段），跨度上限与禁斥对端随行携带；外部
//! 区域随机械修正前移：整段在修正之前的按长度差平移，与修正部分重叠的丢弃
//! （修正后的文本由产出规则负责合规），被修正完整覆盖的按长度差伸缩端点；
//! 任何换算存疑都丢弃，宁可少保护区，不可错位保护区。

use super::apply::NetChange;
use super::rule::{AvoidName, CompiledEmit, CompiledRule};
use crate::core::edit::Edit;
use crate::core::span::Span;
use crate::engine::run::RunError;
use crate::r#match::{HitPayload, Matcher};
use crate::scan::{RegionKind, RegionMap};
use crate::solve::Constraints;
use crate::solve::region::RegionTable;

pub(super) fn convert(
    compiled: &CompiledRule,
    span: Span,
    payload: &HitPayload,
    chars: &[char],
) -> Vec<Edit> {
    if span.is_empty() {
        return Vec::new();
    }
    let replacement = |text: &str| Edit::new(span, text.chars().collect());
    match (&compiled.emit, payload) {
        (CompiledEmit::CharMap { map }, HitPayload::Char { found }) => match map.get(found) {
            Some(target) => Edit::new(span, vec![*target]).into_iter().collect(),
            None => Vec::new(),
        },
        (
            CompiledEmit::Template {
                replacement: text,
                normalize,
            },
            _,
        ) if normalize.is_empty() => replacement(text).into_iter().collect(),
        (CompiledEmit::KeyedMap { map }, HitPayload::Term { index }) => {
            let Matcher::Terms(body) = compiled.rule.body() else {
                return Vec::new();
            };
            let Some(term) = body.keys().get(*index) else {
                return Vec::new();
            };
            let Some(target) = map.get(term) else {
                return Vec::new();
            };
            replacement(target).into_iter().collect()
        }
        (CompiledEmit::PairMap { map, atomic }, HitPayload::Pairs { family }) => {
            pair_edits(map.get(family), span, chars, *atomic)
        }
        (
            CompiledEmit::Variants {
                default, variants, ..
            },
            _,
        ) => match variants.get(default) {
            Some(text) => replacement(text).into_iter().collect(),
            None => Vec::new(),
        },
        _ => Vec::new(),
    }
}

fn pair_edits(
    target: Option<&(char, char)>,
    span: Span,
    chars: &[char],
    atomic: bool,
) -> Vec<Edit> {
    let Some((open, close)) = target else {
        return Vec::new();
    };
    let (start, end) = (span.start(), span.end());
    if end - start < 2 || end > chars.len() {
        return Vec::new();
    }
    if atomic {
        let Some(inner) = chars.get(start + 1..end - 1) else {
            return Vec::new();
        };
        let mut text = Vec::with_capacity(end - start);
        text.push(*open);
        text.extend(inner.iter().copied());
        text.push(*close);
        Edit::new(span, text).into_iter().collect()
    } else {
        let head = Span::new(start, start + 1);
        let tail = Span::new(end - 1, end);
        let edits = [
            head.ok().and_then(|s| Edit::new(s, vec![*open]).ok()),
            tail.ok().and_then(|s| Edit::new(s, vec![*close]).ok()),
        ];
        edits.into_iter().flatten().collect()
    }
}

pub(super) fn constraint_of(
    compiled: &CompiledRule,
    regions: &RegionMap,
) -> Result<Constraints, RunError> {
    let declared = &compiled.constraints;
    let mut spans: Vec<Span> = declared
        .avoids
        .iter()
        .flat_map(|name| avoid_kinds(*name))
        .flat_map(|kind| regions.table(*kind).iter().copied())
        .collect();
    spans.sort_unstable();
    let mut merged: Vec<Span> = Vec::with_capacity(spans.len());
    for span in spans {
        match merged.last_mut() {
            Some(last) if span.start() <= last.end() => {
                if span.end() > last.end()
                    && let Ok(joined) = Span::new(last.start(), span.end())
                {
                    *last = joined;
                }
            }
            _ => merged.push(span),
        }
    }
    Ok(Constraints {
        avoid: RegionTable::try_new(merged).map_err(RunError::Region)?,
        jurisdiction: None,
        whitelist: RegionTable::default(),
        span_cap: declared.max_span,
        forbids: declared.forbids.clone(),
        mutex_group: declared.group.clone(),
        fallback: false,
    })
}

fn avoid_kinds(name: AvoidName) -> &'static [RegionKind] {
    match name {
        AvoidName::LatinSpan => &[RegionKind::LatinSpan],
        AvoidName::LatinGap => &[RegionKind::LatinGap],
        AvoidName::Url => &[RegionKind::Url],
        AvoidName::Ratio => &[RegionKind::Range],
        AvoidName::LatinBridge => &[RegionKind::LatinSpan, RegionKind::LatinGap],
        AvoidName::CodeSpan => &[RegionKind::External],
        AvoidName::RefsSpan => &[RegionKind::External],
        AvoidName::ParenAnnot => &[RegionKind::BracketPair],
        AvoidName::QuoteAnnot => &[RegionKind::QuotePair],
    }
}

pub(super) fn external_shift(external: &[Span], changes: &[NetChange]) -> Vec<Span> {
    let mut out = Vec::new();
    for region in external {
        let (mut start, mut end) = (region.start() as isize, region.end() as isize);
        let mut keep = true;
        for change in changes {
            let (from, upto) = (change.span().start() as isize, change.span().end() as isize);
            let shift = change.after().len() as isize - change.before().len() as isize;
            if upto <= start {
                start += shift;
                end += shift;
            } else if from >= end {
                break;
            } else if from <= start && upto >= end {
                end += shift;
            } else {
                keep = false;
                break;
            }
        }
        if keep
            && start >= 0
            && start <= end
            && let Ok(span) = Span::new(start as usize, end as usize)
        {
            out.push(span);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::external_shift;
    use crate::core::span::Span;
    use crate::engine::apply::NetChange;

    fn span(start: usize, end: usize) -> Span {
        Span::new(start, end).unwrap_or_else(|error| panic!("fixture span must be valid: {error}"))
    }

    fn change(original: &str, start: usize, end: usize, after: &str) -> NetChange {
        NetChange::try_new(
            &original.chars().collect::<Vec<_>>(),
            span(start, end),
            after.chars().collect(),
        )
        .unwrap_or_else(|error| panic!("fixture net change must build: {error}"))
    }

    fn shifted(regions: &[(usize, usize)], changes: &[NetChange]) -> Vec<(usize, usize)> {
        let external: Vec<Span> = regions
            .iter()
            .map(|&(start, end)| span(start, end))
            .collect();
        external_shift(&external, changes)
            .iter()
            .map(|span| (span.start(), span.end()))
            .collect()
    }

    #[test]
    fn regions_after_a_shrinking_edit_move_left() {
        let edit = change("。。ab", 0, 2, "。");
        assert_eq!(shifted(&[(4, 5)], &[edit]), vec![(3, 4)]);
    }

    #[test]
    fn regions_before_an_edit_stay_put() {
        let edit = change("ab。。", 2, 4, "x");
        assert_eq!(shifted(&[(0, 2)], &[edit]), vec![(0, 2)]);
    }

    #[test]
    fn regions_covered_by_an_expanding_edit_stretch_with_it() {
        let edit = change("ab", 0, 2, "xyz");
        assert_eq!(shifted(&[(0, 2)], &[edit]), vec![(0, 3)]);
    }

    #[test]
    fn regions_partially_overlapping_an_edit_are_dropped() {
        let edit = change("ab", 0, 2, "xyz");
        assert!(shifted(&[(1, 3)], &[edit]).is_empty());
    }

    #[test]
    fn regions_survive_several_edits_with_cumulative_shifts() {
        let first = change("x。。x。。x", 1, 3, "。");
        let second = change("x。。x。。x", 4, 6, "。");
        assert_eq!(shifted(&[(7, 8)], &[first, second]), vec![(5, 6)]);
    }
}
