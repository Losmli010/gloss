//! 应用与回放：只收已证不相交的净变更，倒序回放落出终稿。应用只认已证不
//! 相交类型——任意两条区间不相交由构造保证，本件不再设防；应用入口一次走
//! 出终稿、净变更与原点映射三样，净变更按原文区间升序携带替换前文本，替换
//! 前文本由原文切片给出，切片等于替换前文本由构造成立。回放是独立的倒序
//! 装配：按跨度降序逐一替换，靠后的跨度先落，靠前的坐标不受扰动——与正向
//! 装配殊途同归，一致性由性质与证明骨架核验。净变更可经公开构造散拼，回放
//! 入口显式核收两面：跨度越出原文、任意两条严格重叠，都交回类型化错误，不
//! 静默截断，不崩溃。

use core::cmp::Reverse;
use core::fmt;

use super::origin::OriginMap;
use crate::core::edit::{DisjointEdits, Edit};
use crate::core::span::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetChange {
    span: Span,
    before: Vec<char>,
    after: Vec<char>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyError {
    OutOfBounds { span: Span, length: usize },
    Overlapping { first: Span, second: Span },
}

impl fmt::Display for ApplyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfBounds { span, length } => write!(
                f,
                "net change span [{}, {}) is beyond the {}-character original",
                span.start(),
                span.end(),
                length
            ),
            Self::Overlapping { first, second } => write!(
                f,
                "net change spans [{}, {}) and [{}, {}) overlap",
                first.start(),
                first.end(),
                second.start(),
                second.end()
            ),
        }
    }
}

impl std::error::Error for ApplyError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Application {
    text: Vec<char>,
    changes: Vec<NetChange>,
    origin: OriginMap,
}

impl NetChange {
    pub fn try_new(original: &[char], span: Span, after: Vec<char>) -> Result<Self, ApplyError> {
        let before = original
            .get(span.start()..span.end())
            .ok_or(ApplyError::OutOfBounds {
                span,
                length: original.len(),
            })?
            .to_vec();
        Ok(Self {
            span,
            before,
            after,
        })
    }

    pub fn span(&self) -> Span {
        self.span
    }

    pub fn before(&self) -> &[char] {
        &self.before
    }

    pub fn after(&self) -> &[char] {
        &self.after
    }
}

impl Application {
    pub fn text(&self) -> &[char] {
        &self.text
    }

    pub fn changes(&self) -> &[NetChange] {
        &self.changes
    }

    pub fn origin(&self) -> &OriginMap {
        &self.origin
    }

    pub fn into_parts(self) -> (Vec<char>, Vec<NetChange>, OriginMap) {
        (self.text, self.changes, self.origin)
    }
}

pub fn net_changes(original: &[char], edits: &DisjointEdits) -> Result<Vec<NetChange>, ApplyError> {
    let mut ordered: Vec<&Edit> = edits.edits().iter().collect();
    ordered.sort_unstable_by_key(|edit| edit.span());
    let mut changes = Vec::with_capacity(ordered.len());
    for edit in ordered {
        changes.push(NetChange::try_new(
            original,
            edit.span(),
            edit.replacement().to_vec(),
        )?);
    }
    Ok(changes)
}

pub fn replay(original: &[char], changes: &[NetChange]) -> Result<Vec<char>, ApplyError> {
    for change in changes {
        if change.span().end() > original.len() {
            return Err(ApplyError::OutOfBounds {
                span: change.span(),
                length: original.len(),
            });
        }
    }
    let mut text = original.to_vec();
    let mut ordered: Vec<&NetChange> = changes.iter().collect();
    ordered.sort_by_key(|change| Reverse(change.span()));
    for pair in ordered.windows(2) {
        if let [first, second] = pair
            && second.span().intersects(&first.span())
        {
            return Err(ApplyError::Overlapping {
                first: second.span(),
                second: first.span(),
            });
        }
    }
    for change in ordered {
        let span = change.span();
        drop(text.splice(span.start()..span.end(), change.after().iter().copied()));
    }
    Ok(text)
}

pub fn apply(original: &[char], edits: &DisjointEdits) -> Result<Application, ApplyError> {
    let changes = net_changes(original, edits)?;
    let mut text = Vec::with_capacity(original.len());
    let mut positions = Vec::with_capacity(original.len());
    let mut cursor = 0usize;
    for change in &changes {
        let span = change.span();
        copy_kept(original, cursor, span.start(), &mut text, &mut positions);
        positions.extend(core::iter::repeat_n(span.start(), change.after().len()));
        text.extend(change.after().iter().copied());
        cursor = span.end();
    }
    copy_kept(original, cursor, original.len(), &mut text, &mut positions);
    Ok(Application {
        text,
        changes,
        origin: OriginMap::new(positions),
    })
}

fn copy_kept(
    original: &[char],
    from: usize,
    upto: usize,
    text: &mut Vec<char>,
    positions: &mut Vec<usize>,
) {
    for index in from..upto {
        if let Some(ch) = original.get(index) {
            text.push(*ch);
            positions.push(index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::edit::Edit;

    fn span(start: usize, end: usize) -> Span {
        Span::new(start, end).unwrap_or_else(|error| panic!("fixture span must be valid: {error}"))
    }

    fn edit(start: usize, end: usize, replacement: &str) -> Edit {
        Edit::new(span(start, end), replacement.chars().collect())
            .unwrap_or_else(|error| panic!("fixture edit must be valid: {error}"))
    }

    fn text(raw: &str) -> Vec<char> {
        raw.chars().collect()
    }

    fn applied(raw: &str, edits: Vec<Edit>) -> Application {
        let proven = DisjointEdits::try_new(edits)
            .unwrap_or_else(|error| panic!("fixture edits must be disjoint: {error}"));
        apply(&text(raw), &proven)
            .unwrap_or_else(|error| panic!("fixture text must apply: {error}"))
    }

    #[test]
    fn net_change_constructor_derives_before_from_the_original() {
        let source = text("光泽ab");
        let change = NetChange::try_new(&source, span(1, 3), vec!['，'])
            .unwrap_or_else(|error| panic!("fixture change must build: {error}"));
        assert_eq!(change.span().start(), 1);
        assert_eq!(change.span().end(), 3);
        assert_eq!(change.before(), &['泽', 'a']);
        assert_eq!(change.after(), &['，']);
    }

    #[test]
    fn net_change_constructor_rejects_spans_beyond_the_original() {
        let source = text("ab");
        let error = NetChange::try_new(&source, span(1, 5), Vec::new())
            .err()
            .unwrap_or_else(|| panic!("out-of-bounds change must be rejected"));
        assert_eq!(
            error,
            ApplyError::OutOfBounds {
                span: span(1, 5),
                length: 2
            }
        );
        assert!(
            error.to_string().contains("beyond"),
            "the message names the failure"
        );
    }

    #[test]
    fn net_changes_are_ascending_and_carry_the_original_slices() {
        let application = applied("光泽ab，xy。", vec![edit(6, 8, "。"), edit(1, 3, "甲乙")]);
        let changes = application.changes();
        assert_eq!(changes.len(), 2);
        assert_eq!(
            changes[0].span().start(),
            1,
            "changes ascend by original span"
        );
        assert_eq!(changes[0].before(), &['泽', 'a']);
        assert_eq!(changes[0].after(), &['甲', '乙']);
        assert_eq!(changes[1].span(), span(6, 8));
        assert_eq!(changes[1].before(), &['y', '。']);
    }

    #[test]
    fn replay_restores_the_expected_final_text() {
        let source = text("光泽ab，xy。");
        let proven =
            DisjointEdits::try_new(vec![edit(6, 8, "。"), edit(1, 3, "甲乙"), edit(4, 5, "")])
                .unwrap_or_else(|error| panic!("fixture edits must be disjoint: {error}"));
        let application = apply(&source, &proven)
            .unwrap_or_else(|error| panic!("fixture text must apply: {error}"));
        let replayed = replay(&source, application.changes())
            .unwrap_or_else(|error| panic!("fixture changes must replay: {error}"));
        let expected: Vec<char> = "光甲乙bx。".chars().collect();
        assert_eq!(replayed, expected);
        assert_eq!(application.text(), &expected[..]);
    }

    #[test]
    fn replay_is_independent_of_the_given_order() {
        let source = text("光泽ab，xy。");
        let application = applied(
            "光泽ab，xy。",
            vec![edit(6, 8, "。"), edit(1, 3, "甲乙"), edit(4, 5, "")],
        );
        let mut shuffled: Vec<NetChange> = application.changes().to_vec();
        shuffled.reverse();
        let replayed = replay(&source, &shuffled)
            .unwrap_or_else(|error| panic!("fixture changes must replay: {error}"));
        assert_eq!(
            replayed,
            application.text(),
            "order of the changes is irrelevant"
        );
    }

    #[test]
    fn replay_rejects_spans_beyond_the_original() {
        let source = text("ab");
        let changes = vec![
            NetChange::try_new(&text("abcdefgh"), span(6, 8), vec!['。'])
                .unwrap_or_else(|error| panic!("fixture change must build: {error}")),
        ];
        let error = replay(&source, &changes)
            .err()
            .unwrap_or_else(|| panic!("out-of-bounds replay must be rejected"));
        assert_eq!(
            error,
            ApplyError::OutOfBounds {
                span: span(6, 8),
                length: 2
            }
        );
    }

    #[test]
    fn replay_rejects_overlapping_net_changes() {
        let source = text("光泽ab，x");
        let changes = vec![
            NetChange::try_new(&source, span(1, 3), vec!['，'])
                .unwrap_or_else(|error| panic!("fixture change must build: {error}")),
            NetChange::try_new(&source, span(2, 5), vec!['乙'])
                .unwrap_or_else(|error| panic!("fixture change must build: {error}")),
        ];
        let error = replay(&source, &changes)
            .err()
            .unwrap_or_else(|| panic!("overlapping replay must be rejected"));
        assert_eq!(
            error,
            ApplyError::Overlapping {
                first: span(1, 3),
                second: span(2, 5)
            }
        );
        assert!(
            error.to_string().contains("overlap"),
            "the message names the failure"
        );
        let touching = vec![
            NetChange::try_new(&source, span(1, 3), vec!['，'])
                .unwrap_or_else(|error| panic!("fixture change must build: {error}")),
            NetChange::try_new(&source, span(3, 4), vec!['乙'])
                .unwrap_or_else(|error| panic!("fixture change must build: {error}")),
        ];
        let replayed = replay(&source, &touching)
            .unwrap_or_else(|error| panic!("touching changes must replay: {error}"));
        let expected: Vec<char> = "光，乙，x".chars().collect();
        assert_eq!(replayed, expected, "touching spans are disjoint and replay");
    }

    #[test]
    fn apply_lands_edits_and_maps_origins_together() {
        let application = applied("光泽ab", vec![edit(1, 3, "甲乙丙")]);
        let expected: Vec<char> = "光甲乙丙b".chars().collect();
        assert_eq!(application.text(), &expected[..]);
        assert_eq!(application.origin().positions(), &[0, 1, 1, 1, 3]);
    }

    #[test]
    fn apply_of_an_empty_edit_set_is_the_identity() {
        let application = applied("ab", Vec::new());
        assert_eq!(application.text(), &text("ab")[..]);
        assert!(application.changes().is_empty());
        assert_eq!(application.origin().positions(), &[0, 1]);
        let (text, changes, origin) = application.into_parts();
        assert_eq!(text, vec!['a', 'b']);
        assert!(changes.is_empty());
        assert_eq!(origin.len(), 2);
    }
}

#[cfg(test)]
mod prop {
    use super::{Span, apply, net_changes, replay};
    use crate::engine::samples::text_and_disjoint_edits;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn reverse_replay_restores_the_applied_text(
            (text, proven) in text_and_disjoint_edits(),
        ) {
            let application = apply(&text, &proven)
                .unwrap_or_else(|error| panic!("in-bounds fixtures must apply: {error}"));
            let replayed = replay(&text, application.changes())
                .unwrap_or_else(|error| panic!("derived net changes must replay: {error}"));
            prop_assert_eq!(
                replayed,
                application.text(),
                "reverse replay of the net changes must reach the same final text"
            );
        }

        #[test]
        fn net_changes_slice_the_original_exactly_and_stay_ordered(
            (text, proven) in text_and_disjoint_edits(),
        ) {
            let changes = net_changes(&text, &proven)
                .unwrap_or_else(|error| panic!("in-bounds fixtures must net out: {error}"));
            let mut previous: Option<Span> = None;
            for change in &changes {
                let span = change.span();
                prop_assert_eq!(
                    change.before(),
                    text.get(span.start()..span.end()).unwrap_or_else(|| panic!("bounded fixture slice")),
                    "the carried pre-image equals the original slice"
                );
                if let Some(before) = previous {
                    prop_assert!(before < span, "net changes ascend and never share a span");
                }
                previous = Some(span);
            }
        }

        #[test]
        fn applications_are_identical_on_identical_runs(
            (text, proven) in text_and_disjoint_edits(),
        ) {
            let first = apply(&text, &proven)
                .unwrap_or_else(|error| panic!("in-bounds fixtures must apply: {error}"));
            let second = apply(&text, &proven)
                .unwrap_or_else(|error| panic!("in-bounds fixtures must apply: {error}"));
            prop_assert_eq!(format!("{first:?}"), format!("{second:?}"), "byte-identical trace");
            prop_assert_eq!(first, second, "same input, same application");
        }
    }
}
