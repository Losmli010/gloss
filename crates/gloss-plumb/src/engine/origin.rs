//! 原点映射：终稿字符位到原文系的逐位映射。未动的字符位回到自身下标，替换
//! 段内的字符统一回到被替换跨度的起点——替换与删除的产物都有原文锚点，跨
//! 轮报告与验收判据据此把终稿系坐标折回原文系。映射对终稿每个位置全函数，
//! 越界查寻交回空；映射随终稿长度线性，下标序列单调不减。

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginMap {
    positions: Vec<usize>,
}

impl OriginMap {
    pub(crate) fn new(positions: Vec<usize>) -> Self {
        Self { positions }
    }

    pub fn origin(&self, index: usize) -> Option<usize> {
        self.positions.get(index).copied()
    }

    pub fn len(&self) -> usize {
        self.positions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    pub fn positions(&self) -> &[usize] {
        &self.positions
    }
}

#[cfg(test)]
mod tests {
    use crate::core::edit::{DisjointEdits, Edit};
    use crate::engine::apply::apply;

    fn edit(start: usize, end: usize, replacement: &str) -> Edit {
        let span = crate::core::span::Span::new(start, end)
            .unwrap_or_else(|error| panic!("fixture span must be valid: {error}"));
        Edit::new(span, replacement.chars().collect())
            .unwrap_or_else(|error| panic!("fixture edit must be valid: {error}"))
    }

    fn applied(text: &str, edits: Vec<Edit>) -> crate::engine::apply::Application {
        let proven = DisjointEdits::try_new(edits)
            .unwrap_or_else(|error| panic!("fixture edits must be disjoint: {error}"));
        let chars: Vec<char> = text.chars().collect();
        apply(&chars, &proven).unwrap_or_else(|error| panic!("fixture text must apply: {error}"))
    }

    fn origins(text: &str, edits: Vec<Edit>) -> Vec<Option<usize>> {
        let application = applied(text, edits);
        (0..application.text().len())
            .map(|index| application.origin().origin(index))
            .collect()
    }

    #[test]
    fn without_edits_every_position_maps_to_itself() {
        let application = applied("光泽ab", Vec::new());
        assert_eq!(
            origins("光泽ab", Vec::new()),
            vec![Some(0), Some(1), Some(2), Some(3)],
            "an untouched field keeps its own coordinates"
        );
        assert_eq!(application.origin().len(), application.text().len());
        assert!(!application.origin().is_empty());
    }

    #[test]
    fn replacement_characters_collapse_onto_the_span_start() {
        assert_eq!(
            origins("光泽ab", vec![edit(1, 3, "，")]),
            vec![Some(0), Some(1), Some(3)],
            "the replacement block anchors at the replaced start, the tail shifts back"
        );
    }

    #[test]
    fn deletions_shift_the_tail_back_to_its_origin() {
        assert_eq!(
            origins("光泽ab", vec![edit(1, 3, "")]),
            vec![Some(0), Some(3)],
            "a deletion leaves the survivors anchored at their own origins"
        );
    }

    #[test]
    fn lookup_past_the_final_length_returns_none() {
        let application = applied("ab", vec![edit(0, 1, "甲")]);
        assert_eq!(
            application.origin().origin(0),
            Some(0),
            "the replacement anchors at the span start"
        );
        assert_eq!(
            application.origin().origin(1),
            Some(1),
            "the kept tail anchors at itself"
        );
        assert_eq!(application.origin().origin(2), None);
    }

    #[test]
    fn positions_read_back_in_final_order() {
        let application = applied("ab", vec![edit(0, 1, "甲")]);
        assert_eq!(application.origin().positions(), &[0, 1]);
    }
}

#[cfg(test)]
mod prop {
    use crate::engine::apply::apply;
    use crate::engine::samples::text_and_disjoint_edits;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn origins_match_the_walk_spec_ascend_and_stay_in_bounds(
            (text, proven) in text_and_disjoint_edits(),
        ) {
            let application = apply(&text, &proven)
                .unwrap_or_else(|error| panic!("in-bounds fixtures must apply: {error}"));
            let map = application.origin();
            prop_assert_eq!(map.len(), application.text().len(), "every final position has an origin");
            let mut expected: Vec<usize> = Vec::new();
            let mut origin_cursor = 0usize;
            for change in application.changes() {
                let span = change.span();
                expected.extend(origin_cursor..span.start());
                expected.extend(core::iter::repeat_n(span.start(), change.after().len()));
                origin_cursor = span.end();
            }
            expected.extend(origin_cursor..text.len());
            prop_assert_eq!(map.positions(), &expected[..], "origins follow the walk spec");
            for pair in map.positions().windows(2) {
                prop_assert!(pair[0] <= pair[1], "origins ascend with the final position");
            }
            prop_assert!(
                map.positions().iter().all(|origin| *origin <= text.len()),
                "origins stay inside the source bounds"
            );
        }
    }
}
