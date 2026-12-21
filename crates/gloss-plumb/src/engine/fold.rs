//! 命中折算：匹配层命中到裁决层候选的单向折算——按产出形态折成候选编辑，
//! 折算不出目标的命中交回空集，由运行入口降级为只报发现。模板按命名捕获组
//! 展开，值先过归一变换再填槽，模板引用的组未参与命中即折算不出（空集）；
//! 多方案按缺省方案优先取第一个可展开者，用例显式点名方案时只取点名者。
//! 范围体的左右端文本按命中载荷从原文提取。避让声明按区域名折成结构层的
//! 区域种类并集（重叠并段），跨度上限与禁斥对端随行携带；外部区域随机械
//! 修正前移：整段在修正之前的按长度差平移，与修正部分重叠的丢弃（修正后
//! 的文本由产出规则负责合规），被修正完整覆盖的按长度差伸缩端点；任何换
//! 算存疑都丢弃，宁可少保护区，不可错位保护区。

use std::collections::BTreeMap;

use super::apply::NetChange;
use super::normalize;
use super::rule::{AvoidName, CompiledEmit, CompiledRule, NormalizeName};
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
    variant: Option<&str>,
) -> Vec<Edit> {
    if span.is_empty() {
        return Vec::new();
    }
    let edit_of = |text: String| {
        let identical = chars
            .get(span.start()..span.end())
            .is_some_and(|slice| slice.iter().copied().eq(text.chars()));
        if identical {
            None
        } else {
            Edit::new(span, text.chars().collect()).ok()
        }
    };
    match (&compiled.emit, payload) {
        (CompiledEmit::CharMap { map, pad_after }, HitPayload::Char { found }) => {
            char_map_edit(map, pad_after, span, *found, chars)
        }
        (
            CompiledEmit::Template {
                replacement: text,
                normalize,
            },
            payload,
        ) => {
            let values = template_values(payload, chars);
            expand_template(text, normalize, values)
                .and_then(edit_of)
                .into_iter()
                .collect()
        }
        (CompiledEmit::KeyedMap { map }, HitPayload::Term { index }) => {
            keyed_edit(compiled, map, *index)
                .and_then(edit_of)
                .into_iter()
                .collect()
        }
        (CompiledEmit::PairMap { map, atomic }, HitPayload::Pairs { family }) => {
            pair_edits(map.get(family), span, chars, *atomic)
        }
        (
            CompiledEmit::Variants {
                default, variants, ..
            },
            payload,
        ) => variant_edit(default, variants, payload, chars, variant)
            .and_then(edit_of)
            .into_iter()
            .collect(),
        _ => Vec::new(),
    }
}

fn char_map_edit(
    map: &BTreeMap<char, char>,
    pad_after: &[char],
    span: Span,
    found: char,
    chars: &[char],
) -> Vec<Edit> {
    match map.get(&found) {
        Some(target) if *target != found => {
            let mut replacement = vec![*target];
            if pad_after.contains(&found) && needs_pad(chars, span.end()) {
                replacement.push(' ');
            }
            Edit::new(span, replacement).into_iter().collect()
        }
        _ => Vec::new(),
    }
}

fn needs_pad(chars: &[char], end: usize) -> bool {
    match chars.get(end) {
        None => false,
        Some(&ch) => !(ch.is_whitespace() || ch == '\n'),
    }
}

fn keyed_edit(
    compiled: &CompiledRule,
    map: &BTreeMap<String, String>,
    index: usize,
) -> Option<String> {
    let Matcher::Terms(body) = compiled.rule.body() else {
        return None;
    };
    let term = body.keys().get(index)?;
    map.get(term).cloned()
}

fn variant_edit(
    default: &str,
    variants: &BTreeMap<String, String>,
    payload: &HitPayload,
    chars: &[char],
    variant: Option<&str>,
) -> Option<String> {
    let values = template_values(payload, chars);
    let order: Vec<&str> = match variant {
        Some(picked) if variants.contains_key(picked) => vec![picked],
        Some(_) => Vec::new(),
        None => {
            let mut order = vec![default];
            order.extend(
                variants
                    .keys()
                    .map(String::as_str)
                    .filter(|id| *id != default),
            );
            order
        }
    };
    order.iter().find_map(|id| {
        variants
            .get(*id)
            .and_then(|text| expand_template(text, &BTreeMap::new(), values.clone()))
    })
}

fn template_values(payload: &HitPayload, chars: &[char]) -> BTreeMap<String, String> {
    let mut values = BTreeMap::new();
    match payload {
        HitPayload::Pattern { captures } => {
            for (name, text) in captures {
                values.insert(name.clone(), text.clone());
            }
        }
        HitPayload::Range { left, right, .. } => {
            let slice = |bounds: &Span| -> String {
                chars
                    .get(bounds.start()..bounds.end())
                    .map(|slice| slice.iter().collect())
                    .unwrap_or_default()
            };
            values.insert("left".to_owned(), slice(left));
            values.insert("right".to_owned(), slice(right));
        }
        _ => {}
    }
    values
}

fn expand_template(
    template: &str,
    normalize: &BTreeMap<String, NormalizeName>,
    values: BTreeMap<String, String>,
) -> Option<String> {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let tail = &rest[open + 1..];
        let close = tail.find('}')?;
        let name = &tail[..close];
        if name.is_empty()
            || !name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return None;
        }
        let raw = values.get(name)?;
        let transformed = match normalize.get(name) {
            Some(fn_name) => normalize::apply(*fn_name, raw),
            None => raw.clone(),
        };
        out.push_str(&transformed);
        rest = &tail[close + 1..];
    }
    out.push_str(rest);
    Some(out)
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
    let jurisdiction = if declared.within.is_empty() {
        None
    } else {
        let mut within: Vec<Span> = declared
            .within
            .iter()
            .flat_map(|name| avoid_kinds(*name))
            .flat_map(|kind| regions.table(*kind).iter().copied())
            .collect();
        within.sort_unstable();
        Some(RegionTable::try_new(merge_spans(within)).map_err(RunError::Region)?)
    };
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
        jurisdiction,
        whitelist: RegionTable::default(),
        span_cap: declared.max_span,
        forbids: declared.forbids.clone(),
        mutex_group: declared.group.clone(),
        fallback: declared.fallback,
    })
}

fn avoid_kinds(name: AvoidName) -> &'static [RegionKind] {
    match name {
        AvoidName::LatinSpan => &[RegionKind::LatinSpan],
        AvoidName::LatinGap => &[RegionKind::LatinGap],
        AvoidName::Sentence => &[RegionKind::Sentence],
        AvoidName::Url => &[RegionKind::Url],
        AvoidName::Ratio => &[RegionKind::Range],
        AvoidName::LatinBridge => &[RegionKind::LatinBridge],
        AvoidName::CodeSpan => &[RegionKind::External],
        AvoidName::RefsSpan => &[RegionKind::External],
        AvoidName::ParenAnnot => &[RegionKind::ParenAnnot],
        AvoidName::QuoteAnnot => &[RegionKind::QuoteAnnot],
        AvoidName::SingleLetter => &[RegionKind::SingleLetter],
        AvoidName::BareTerms => &[RegionKind::BareTerm],
        AvoidName::MeasureMark => &[RegionKind::MeasureMark],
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

pub(super) fn identical_replacement(chars: &[char], edit: &Edit) -> bool {
    chars
        .get(edit.span().start()..edit.span().end())
        .is_some_and(|slice| slice.iter().copied().eq(edit.replacement().iter().copied()))
}

pub(crate) fn merge_spans(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by_key(|span| (span.start(), span.end()));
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
    merged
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
