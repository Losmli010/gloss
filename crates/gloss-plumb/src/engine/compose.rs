//! 净变更合成：闭环逐轮净变更向原文坐标系的折算账本。逐轮裁决只证当轮候选
//! 互不相交，轮与轮之间同位重写（后续轮咬住早前轮的产物再改）由分段账本收
//! 拾：原文按段记账，段记原文区间与现文内容（保留段的现文即原文切片，修正
//! 段的现文随修正携带），一轮编辑在现文坐标系里覆盖到的段并成一段、以末位
//! 规则署名，半覆盖的段从切点分裂、其余部分各留原位。段的边界映射按现文序
//! 单调（相邻段的原文区间在接缝处相接），合成结果与净变更同构——原文区间、
//! 改前恒取原文切片、改后取终稿切片，改前切片与回放一致性由应用层的净变更
//! 构造与回放性质背书；账本破缺（越界切分）交回类型化错误，不静默、不崩
//! 溃。同输入逐轮吸收两次逐位相同。

use core::cmp::Reverse;

use super::apply::{ApplyError, NetChange};
use crate::core::ids::RuleId;
use crate::core::span::Span;
use crate::solve::Verdict;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedChange {
    rule: RuleId,
    change: NetChange,
}

impl AppliedChange {
    fn new(
        original: &[char],
        span: Span,
        rule: RuleId,
        after: Vec<char>,
    ) -> Result<Self, ApplyError> {
        let change = NetChange::try_new(original, span, after)?;
        Ok(Self { rule, change })
    }

    pub fn rule(&self) -> &RuleId {
        &self.rule
    }

    pub fn span(&self) -> Span {
        self.change.span()
    }

    pub fn before(&self) -> &[char] {
        self.change.before()
    }

    pub fn after(&self) -> &[char] {
        self.change.after()
    }
}

#[derive(Debug)]
pub(super) struct Composition {
    bound: usize,
    pieces: Vec<Piece>,
}

struct Bite {
    probe_base: usize,
    first: usize,
    origin_start: usize,
    swallow_start: bool,
}

struct Landing {
    last_base: usize,
    origin_end: usize,
    drain_end: usize,
}

impl Composition {
    pub(super) fn new(original_len: usize) -> Self {
        #[allow(
            clippy::expect_used,
            reason = "零起点的账本初段区间静态成立（起点不超终点），失败分支不可达"
        )]
        let origin = Span::new(0, original_len).expect("initial book span always validates");
        Self {
            bound: original_len,
            pieces: vec![Piece::Kept { origin }],
        }
    }

    pub(super) fn absorb(&mut self, verdict: &Verdict) -> Result<(), ApplyError> {
        let mut edits: Vec<(Span, Vec<char>, RuleId)> = verdict
            .edits
            .edits()
            .iter()
            .zip(verdict.owners.iter())
            .map(|(edit, owner)| (edit.span(), edit.replacement().to_vec(), owner.clone()))
            .collect();
        edits.sort_by_key(|entry| Reverse(entry.0));
        let mut pieces = std::mem::take(&mut self.pieces);
        let bound = self.bound;
        for (target, replacement, owner) in edits {
            let mut merged: Vec<char> = Vec::new();
            let bite = bite_start(&mut pieces, bound, target, &mut merged)?;
            merged.extend_from_slice(&replacement);
            let landing = bite_end(&mut pieces, bound, target, &bite, &mut merged)?;
            let origin = Span::new(bite.origin_start, landing.origin_end)
                .map_err(|_| out_of_bounds(target, landing.last_base))?;
            pieces.splice(
                bite.first..landing.drain_end,
                [Piece::Fixed {
                    origin,
                    rule: owner,
                    text: merged,
                }],
            );
        }
        self.pieces = pieces;
        Ok(())
    }

    pub(super) fn step(
        &mut self,
        chars: &mut Vec<char>,
        external: &mut Vec<Span>,
        verdict: &Verdict,
    ) -> Result<bool, ApplyError> {
        let changes = super::apply::net_changes(chars, &verdict.edits)?;
        let application = super::apply::apply(chars, &verdict.edits)?;
        let (text, _, _) = application.into_parts();
        if text == *chars {
            return Ok(false);
        }
        *external = super::fold::external_shift(external, &changes);
        self.absorb(verdict)?;
        *chars = text;
        Ok(true)
    }

    pub(super) fn take(&mut self, original: &[char]) -> Result<Vec<AppliedChange>, ApplyError> {
        let pieces = std::mem::take(&mut self.pieces);
        let mut out = Vec::new();
        for piece in pieces {
            let Piece::Fixed { origin, rule, text } = piece else {
                continue;
            };
            out.push(AppliedChange::new(original, origin, rule, text)?);
        }
        Ok(out)
    }
}

fn out_of_bounds(span: Span, length: usize) -> ApplyError {
    ApplyError::OutOfBounds { span, length }
}

fn bite_start(
    pieces: &mut Vec<Piece>,
    bound: usize,
    target: Span,
    merged: &mut Vec<char>,
) -> Result<Bite, ApplyError> {
    let mut probe = 0usize;
    let mut probe_base = 0usize;
    for piece in pieces.iter() {
        if probe_base + piece.width() > target.start() {
            break;
        }
        probe_base += piece.width();
        probe += 1;
    }
    if probe == pieces.len() && target.end() > probe_base {
        return Err(out_of_bounds(target, probe_base));
    }
    let head = target.start() - probe_base;
    let swallow_start = head > 0 && pieces.get(probe).is_some_and(|piece| !piece.is_kept());
    let origin_start;
    let first;
    if swallow_start {
        let piece = pieces
            .get(probe)
            .ok_or_else(|| out_of_bounds(target, probe_base))?;
        let prefix = piece
            .text()
            .get(..head)
            .ok_or_else(|| out_of_bounds(target, probe_base))?;
        merged.extend_from_slice(prefix);
        origin_start = piece.origin().start();
        first = probe;
    } else {
        if head > 0 {
            split_kept(pieces, probe, head, target, probe_base)?;
        }
        first = probe + usize::from(head > 0);
        origin_start = pieces
            .get(first)
            .map_or(bound, |piece| piece.origin().start());
    }
    Ok(Bite {
        probe_base,
        first,
        origin_start,
        swallow_start,
    })
}

fn split_kept(
    pieces: &mut Vec<Piece>,
    at: usize,
    cut: usize,
    target: Span,
    base: usize,
) -> Result<(), ApplyError> {
    let piece = pieces
        .get(at)
        .ok_or_else(|| out_of_bounds(target, base))?
        .clone();
    let tail = piece.tail_from(cut)?;
    match pieces.get_mut(at) {
        Some(slot) => *slot = piece.head(cut)?,
        None => return Err(out_of_bounds(target, base)),
    }
    pieces.insert(at + 1, tail);
    Ok(())
}

fn bite_end(
    pieces: &mut [Piece],
    bound: usize,
    target: Span,
    bite: &Bite,
    merged: &mut Vec<char>,
) -> Result<Landing, ApplyError> {
    let mut last = bite.first;
    let mut last_base = if bite.swallow_start {
        bite.probe_base
    } else {
        target.start()
    };
    for piece in pieces.iter().skip(bite.first) {
        if last_base + piece.width() > target.end() {
            break;
        }
        last_base += piece.width();
        last += 1;
    }
    let mut drain_end = last;
    let origin_end;
    if last < pieces.len() && last_base < target.end() {
        let cut = target.end() - last_base;
        let piece = pieces
            .get(last)
            .ok_or_else(|| out_of_bounds(target, last_base))?;
        if piece.is_kept() {
            origin_end = piece.origin().start() + cut;
            split_tail(pieces, last, cut, target, last_base)?;
        } else {
            origin_end = piece.origin().end();
            let suffix = piece
                .text()
                .get(cut..)
                .ok_or_else(|| out_of_bounds(target, last_base))?;
            merged.extend_from_slice(suffix);
            drain_end = last + 1;
        }
    } else {
        origin_end = pieces
            .get(last)
            .map_or(bound, |piece| piece.origin().start());
    }
    Ok(Landing {
        last_base,
        origin_end,
        drain_end,
    })
}

fn split_tail(
    pieces: &mut [Piece],
    at: usize,
    cut: usize,
    target: Span,
    base: usize,
) -> Result<(), ApplyError> {
    let piece = pieces
        .get(at)
        .ok_or_else(|| out_of_bounds(target, base))?
        .clone();
    let tail = piece.tail_from(cut)?;
    match pieces.get_mut(at) {
        Some(slot) => *slot = tail,
        None => return Err(out_of_bounds(target, base)),
    }
    Ok(())
}

#[derive(Debug, Clone)]
enum Piece {
    Kept {
        origin: Span,
    },
    Fixed {
        origin: Span,
        rule: RuleId,
        text: Vec<char>,
    },
}

impl Piece {
    fn origin(&self) -> Span {
        match self {
            Self::Kept { origin } | Self::Fixed { origin, .. } => *origin,
        }
    }

    fn width(&self) -> usize {
        match self {
            Self::Kept { origin } => origin.len(),
            Self::Fixed { text, .. } => text.len(),
        }
    }

    fn is_kept(&self) -> bool {
        matches!(self, Self::Kept { .. })
    }

    fn text(&self) -> &[char] {
        match self {
            Self::Kept { .. } => &[],
            Self::Fixed { text, .. } => text,
        }
    }

    fn split_error(&self) -> ApplyError {
        ApplyError::OutOfBounds {
            span: self.origin(),
            length: self.width(),
        }
    }

    fn head(&self, cut: usize) -> Result<Piece, ApplyError> {
        let origin = self.origin();
        if cut > self.width() {
            return Err(self.split_error());
        }
        let span =
            Span::new(origin.start(), origin.start() + cut).map_err(|_| self.split_error())?;
        Ok(match self {
            Self::Kept { .. } => Self::Kept { origin: span },
            Self::Fixed { rule, text, .. } => {
                let prefix = text.get(..cut).ok_or_else(|| self.split_error())?.to_vec();
                Self::Fixed {
                    origin: span,
                    rule: rule.clone(),
                    text: prefix,
                }
            }
        })
    }

    fn tail_from(&self, cut: usize) -> Result<Piece, ApplyError> {
        let origin = self.origin();
        if cut > self.width() {
            return Err(self.split_error());
        }
        let span = Span::new(origin.start() + cut, origin.end()).map_err(|_| self.split_error())?;
        Ok(match self {
            Self::Kept { .. } => Self::Kept { origin: span },
            Self::Fixed { rule, text, .. } => {
                let suffix = text.get(cut..).ok_or_else(|| self.split_error())?.to_vec();
                Self::Fixed {
                    origin: span,
                    rule: rule.clone(),
                    text: suffix,
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::edit::{DisjointEdits, Edit};
    use crate::engine::apply::replay;

    fn span(start: usize, end: usize) -> Span {
        Span::new(start, end).unwrap_or_else(|error| panic!("fixture span must be valid: {error}"))
    }

    fn edit(start: usize, end: usize, replacement: &str) -> Edit {
        Edit::new(span(start, end), replacement.chars().collect())
            .unwrap_or_else(|error| panic!("fixture edit must be valid: {error}"))
    }

    fn verdict(edits: Vec<Edit>, owners: &[&str]) -> Verdict {
        let proven = DisjointEdits::try_new(edits)
            .unwrap_or_else(|error| panic!("fixture edits must be disjoint: {error}"));
        Verdict {
            edits: proven,
            owners: owners
                .iter()
                .map(|raw| {
                    RuleId::parse(raw)
                        .unwrap_or_else(|error| panic!("fixture rule must parse: {error}"))
                })
                .collect(),
            diagnostics: Vec::new(),
            relinquished: Vec::new(),
        }
    }

    fn chars(raw: &str) -> Vec<char> {
        raw.chars().collect()
    }

    fn shown(changes: &[AppliedChange]) -> Vec<(String, String, String)> {
        changes
            .iter()
            .map(|change| {
                (
                    change.rule().as_str().to_owned(),
                    change.before().iter().collect(),
                    change.after().iter().collect(),
                )
            })
            .collect()
    }

    fn as_net(original: &[char], changes: &[AppliedChange]) -> Vec<NetChange> {
        changes
            .iter()
            .map(|change| {
                NetChange::try_new(original, change.span(), change.after().to_vec())
                    .unwrap_or_else(|error| panic!("composed change must rebuild: {error}"))
            })
            .collect()
    }

    const SPACING: &str = "CUS-003.custom.pangu-spacing";
    const PERIOD: &str = "C2-002.punctuation.period-run";

    #[test]
    fn one_round_yields_the_rounds_own_net_changes() {
        let source = chars("光泽　测试。。");
        let mut composed = Composition::new(source.len());
        composed
            .absorb(&verdict(
                vec![edit(2, 3, " "), edit(5, 7, "。")],
                &[SPACING, PERIOD],
            ))
            .unwrap_or_else(|error| panic!("in-bounds round must absorb: {error}"));
        let changes = composed
            .take(&source)
            .unwrap_or_else(|error| panic!("in-bounds book must settle: {error}"));
        assert_eq!(
            shown(&changes),
            vec![
                (SPACING.to_owned(), "　".to_owned(), " ".to_owned()),
                (PERIOD.to_owned(), "。。".to_owned(), "。".to_owned()),
            ],
            "a single round composes to its own net changes with owners"
        );
    }

    #[test]
    fn a_later_round_biting_an_earlier_fix_rides_under_one_new_owner() {
        let source = chars("写完了。。。。");
        let mut composed = Composition::new(source.len());
        composed
            .absorb(&verdict(
                vec![edit(3, 5, "。"), edit(5, 7, "。")],
                &[PERIOD, PERIOD],
            ))
            .unwrap_or_else(|error| panic!("in-bounds round must absorb: {error}"));
        composed
            .absorb(&verdict(vec![edit(3, 5, "。")], &[PERIOD]))
            .unwrap_or_else(|error| panic!("in-bounds round must absorb: {error}"));
        let changes = composed
            .take(&source)
            .unwrap_or_else(|error| panic!("in-bounds book must settle: {error}"));
        assert_eq!(
            shown(&changes),
            vec![(PERIOD.to_owned(), "。。。。".to_owned(), "。".to_owned())],
            "the two overlapping rounds net out to one change on original coordinates"
        );
        let replayed = replay(&source, &as_net(&source, &changes))
            .unwrap_or_else(|error| panic!("composed changes must replay: {error}"));
        assert_eq!(replayed, chars("写完了。"), "replay reaches the final text");
    }

    #[test]
    fn a_round_editing_part_of_an_earlier_fix_keeps_the_fix_whole_under_the_new_owner() {
        let source = chars("甲　　乙");
        let mut composed = Composition::new(source.len());
        composed
            .absorb(&verdict(vec![edit(1, 3, "  ")], &[SPACING]))
            .unwrap_or_else(|error| panic!("in-bounds round must absorb: {error}"));
        composed
            .absorb(&verdict(vec![edit(1, 2, " ")], &[PERIOD]))
            .unwrap_or_else(|error| panic!("in-bounds round must absorb: {error}"));
        let changes = composed
            .take(&source)
            .unwrap_or_else(|error| panic!("in-bounds book must settle: {error}"));
        assert_eq!(
            shown(&changes),
            vec![(PERIOD.to_owned(), "　　".to_owned(), "  ".to_owned())],
            "a fix bitten part-way rides whole under the last writer; replay still lands"
        );
        let replayed = replay(&source, &as_net(&source, &changes))
            .unwrap_or_else(|error| panic!("composed changes must replay: {error}"));
        assert_eq!(replayed, chars("甲  乙"), "replay reaches the final text");
    }

    #[test]
    fn kept_frames_around_fixes_stay_untouched_in_the_book() {
        let source = chars("甲　乙。。丙");
        let mut composed = Composition::new(source.len());
        composed
            .absorb(&verdict(
                vec![edit(1, 2, " "), edit(3, 5, "。")],
                &[SPACING, PERIOD],
            ))
            .unwrap_or_else(|error| panic!("in-bounds round must absorb: {error}"));
        let changes = composed
            .take(&source)
            .unwrap_or_else(|error| panic!("in-bounds book must settle: {error}"));
        assert_eq!(changes.len(), 2, "kept frames never surface as changes");
        assert_eq!(changes[0].span().start(), 1);
        assert_eq!(changes[1].span(), span(3, 5));
    }

    #[test]
    fn a_round_biting_part_of_an_earlier_fix_swallows_that_fix_whole() {
        let source = chars("甲乙丙丁");
        let mut composed = Composition::new(source.len());
        composed
            .absorb(&verdict(vec![edit(1, 2, "XYZ")], &[SPACING]))
            .unwrap_or_else(|error| panic!("in-bounds round must absorb: {error}"));
        composed
            .absorb(&verdict(vec![edit(2, 3, "W")], &[PERIOD]))
            .unwrap_or_else(|error| panic!("in-bounds round must absorb: {error}"));
        let changes = composed
            .take(&source)
            .unwrap_or_else(|error| panic!("in-bounds book must settle: {error}"));
        assert_eq!(
            shown(&changes),
            vec![(PERIOD.to_owned(), "乙".to_owned(), "XWZ".to_owned())],
            "the bitten fix rides whole under the last writer with prefix and suffix"
        );
        let replayed = replay(&source, &as_net(&source, &changes))
            .unwrap_or_else(|error| panic!("composed changes must replay: {error}"));
        assert_eq!(
            replayed,
            chars("甲XWZ丙丁"),
            "replay reaches the final text"
        );
    }

    #[test]
    fn an_empty_verdict_leaves_the_book_empty() {
        let source = chars("干净的文本");
        let mut composed = Composition::new(source.len());
        composed
            .absorb(&verdict(Vec::new(), &[]))
            .unwrap_or_else(|error| panic!("an empty round must absorb: {error}"));
        let changes = composed
            .take(&source)
            .unwrap_or_else(|error| panic!("an empty book must settle: {error}"));
        assert!(changes.is_empty());
    }

    #[test]
    fn identical_absorptions_land_on_identical_books() {
        let source = chars("写完了。。。。");
        let round = (vec![edit(3, 5, "。"), edit(5, 7, "。")], [PERIOD, PERIOD]);
        let follow = (vec![edit(3, 5, "。")], [PERIOD]);
        let mut first = Composition::new(source.len());
        let mut second = Composition::new(source.len());
        for book in [&mut first, &mut second] {
            book.absorb(&verdict(round.0.clone(), &round.1))
                .unwrap_or_else(|error| panic!("in-bounds round must absorb: {error}"));
            book.absorb(&verdict(follow.0.clone(), &follow.1))
                .unwrap_or_else(|error| panic!("in-bounds round must absorb: {error}"));
        }
        assert_eq!(
            first
                .take(&source)
                .unwrap_or_else(|error| panic!("first book must settle: {error}")),
            second
                .take(&source)
                .unwrap_or_else(|error| panic!("second book must settle: {error}")),
            "same rounds, same composed changes"
        );
    }
}

#[cfg(test)]
mod prop {
    use super::*;
    use crate::core::edit::{DisjointEdits, Edit};
    use crate::core::span::Span;
    use crate::engine::apply::{NetChange, apply, replay};
    use proptest::prelude::prop::collection as pc;
    use proptest::prelude::*;

    fn owner() -> RuleId {
        RuleId::parse("CUS-003.custom.pangu-spacing")
            .unwrap_or_else(|error| panic!("fixture rule must parse: {error}"))
    }

    fn verdict_of(edits: Vec<Edit>) -> Verdict {
        let proven = DisjointEdits::try_new(edits)
            .unwrap_or_else(|error| panic!("walked fixtures must be disjoint: {error}"));
        let owners: Vec<RuleId> = proven.edits().iter().map(|_| owner()).collect();
        Verdict {
            edits: proven,
            owners,
            diagnostics: Vec::new(),
            relinquished: Vec::new(),
        }
    }

    fn edits_over(pieces: Vec<(usize, usize, usize)>, bound: usize) -> Vec<Edit> {
        let mut edits = Vec::new();
        let mut cursor = 0usize;
        for (gap, len, replacement) in pieces {
            let start = cursor + gap;
            let end = start + len;
            cursor = end;
            if end > bound {
                break;
            }
            let span = Span::new(start, end)
                .unwrap_or_else(|error| panic!("bounded fixtures stay valid: {error}"));
            let after: Vec<char> = "，。！乙丙丁".chars().cycle().take(replacement).collect();
            let edit = Edit::new(span, after)
                .unwrap_or_else(|error| panic!("fixtures stay valid: {error}"));
            edits.push(edit);
        }
        edits
    }

    fn two_rounds() -> impl Strategy<Value = (Vec<char>, Vec<Edit>, Vec<Edit>)> {
        crate::engine::samples::text_and_disjoint_edits().prop_flat_map(|(text, first)| {
            let applied = apply(&text, &first)
                .unwrap_or_else(|error| panic!("in-bounds fixtures must apply: {error}"));
            let bound = applied.text().len();
            (
                Just(text),
                Just(first.edits().to_vec()),
                pc::vec((0usize..=4, 1usize..=4, 0usize..=3), 0..=4)
                    .prop_map(move |pieces| edits_over(pieces, bound)),
            )
        })
    }

    fn as_net(original: &[char], changes: &[AppliedChange]) -> Vec<NetChange> {
        changes
            .iter()
            .map(|change| {
                NetChange::try_new(original, change.span(), change.after().to_vec())
                    .unwrap_or_else(|error| panic!("composed change must rebuild: {error}"))
            })
            .collect()
    }

    proptest! {
        #[test]
        fn composed_changes_of_one_round_replay_to_the_applied_text(
            (text, proven) in crate::engine::samples::text_and_disjoint_edits(),
        ) {
            let mut composed = Composition::new(text.len());
            composed
                .absorb(&verdict_of(proven.edits().to_vec()))
                .unwrap_or_else(|error| panic!("in-bounds rounds must absorb: {error}"));
            let changes = composed
                .take(&text)
                .unwrap_or_else(|error| panic!("in-bounds books must settle: {error}"));
            let replayed = replay(&text, &as_net(&text, &changes))
                .unwrap_or_else(|error| panic!("composed slices must replay: {error}"));
            let direct = apply(&text, &proven)
                .unwrap_or_else(|error| panic!("in-bounds fixtures must apply: {error}"));
            prop_assert_eq!(replayed, direct.text(), "replay of the book reaches the applied text");
        }

        #[test]
        fn two_composed_rounds_replay_from_the_original_to_the_final_text(
            (text, first, second) in two_rounds(),
        ) {
            let first_proven = DisjointEdits::try_new(first.clone())
                .unwrap_or_else(|error| panic!("first round must stay disjoint: {error}"));
            let second_proven = DisjointEdits::try_new(second.clone())
                .unwrap_or_else(|error| panic!("second round must stay disjoint: {error}"));
            let mid = apply(&text, &first_proven)
                .unwrap_or_else(|error| panic!("in-bounds first round must apply: {error}"))
                .text()
                .to_vec();
            let final_text = apply(&mid, &second_proven)
                .unwrap_or_else(|error| panic!("in-bounds second round must apply: {error}"))
                .text()
                .to_vec();
            let mut composed = Composition::new(text.len());
            composed
                .absorb(&verdict_of(first))
                .unwrap_or_else(|error| panic!("first round must absorb: {error}"));
            composed
                .absorb(&verdict_of(second))
                .unwrap_or_else(|error| panic!("second round must absorb: {error}"));
            let changes = composed
                .take(&text)
                .unwrap_or_else(|error| panic!("book must settle: {error}"));
            let replayed = replay(&text, &as_net(&text, &changes))
                .unwrap_or_else(|error| panic!("composed book must replay: {error}"));
            prop_assert_eq!(replayed, final_text, "the book replays the original to the final text");
        }

        #[test]
        fn composed_books_ascend_without_sharing_original_coordinates(
            (text, proven) in crate::engine::samples::text_and_disjoint_edits(),
        ) {
            let mut composed = Composition::new(text.len());
            composed
                .absorb(&verdict_of(proven.edits().to_vec()))
                .unwrap_or_else(|error| panic!("in-bounds rounds must absorb: {error}"));
            let changes = composed
                .take(&text)
                .unwrap_or_else(|error| panic!("in-bounds books must settle: {error}"));
            let mut previous: Option<Span> = None;
            for change in &changes {
                if let Some(before) = previous {
                    prop_assert!(
                        before.end() <= change.span().start(),
                        "books ascend on original coordinates"
                    );
                }
                previous = Some(change.span());
            }
        }

        #[test]
        fn repeated_absorption_of_identical_rounds_stays_identical(
            (text, proven) in crate::engine::samples::text_and_disjoint_edits(),
        ) {
            let mut first = Composition::new(text.len());
            let mut second = Composition::new(text.len());
            for book in [&mut first, &mut second] {
                book.absorb(&verdict_of(proven.edits().to_vec()))
                    .unwrap_or_else(|error| panic!("in-bounds rounds must absorb: {error}"));
            }
            let left = first
                .take(&text)
                .unwrap_or_else(|error| panic!("first book must settle: {error}"));
            let right = second
                .take(&text)
                .unwrap_or_else(|error| panic!("second book must settle: {error}"));
            prop_assert_eq!(left, right, "same rounds, same composed changes");
        }
    }
}
