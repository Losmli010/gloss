//! 编辑：区间加替换的候选与“已证不相交”的校验构造。候选的跨度非空——
//! 空区间只用于定位，纯插入按约定改写成相邻一个字符的替换，候选的非空性
//! 由构造保证，调度与应用不再各自设防。
//!
//! 相交判断委托区间代数：两条候选当且仅当跨度严格重叠时相交，首尾相接的
//! 相邻编辑合法。“已证不相交”只从候选集合构造：构造器校验任意两条跨度
//! 不相交，通过后应用函数只认这个类型——任意两条区间不相交这件事由运行
//! 期断言变成类型。校验按起点排序后只查相邻对：起点有序时，任何一对相交
//! 必有相邻的一对相交；输入顺序原样保留，应用侧的倒序回放不改动次序。

use core::fmt;

use super::span::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    span: Span,
    replacement: Vec<char>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditError {
    EmptySpan,
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self::EmptySpan = self;
        write!(f, "an edit candidate needs a non-empty span")
    }
}

impl std::error::Error for EditError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisjointEdits {
    edits: Vec<Edit>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisjointError {
    Overlap(Span, Span),
}

impl fmt::Display for DisjointError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self::Overlap(first, second) = self;
        write!(
            f,
            "candidate spans [{}, {}) and [{}, {}) overlap",
            first.start(),
            first.end(),
            second.start(),
            second.end()
        )
    }
}

impl std::error::Error for DisjointError {}

impl Edit {
    pub fn new(span: Span, replacement: Vec<char>) -> Result<Self, EditError> {
        if span.is_empty() {
            return Err(EditError::EmptySpan);
        }
        Ok(Self { span, replacement })
    }

    pub fn span(&self) -> Span {
        self.span
    }

    pub fn replacement(&self) -> &[char] {
        &self.replacement
    }

    pub fn overlaps(&self, other: &Edit) -> bool {
        self.span.intersects(&other.span)
    }
}

impl DisjointEdits {
    pub fn try_new(edits: Vec<Edit>) -> Result<Self, DisjointError> {
        let mut ordered: Vec<&Edit> = edits.iter().collect();
        ordered.sort_unstable_by_key(|edit| edit.span());
        for pair in ordered.windows(2) {
            if let [first, second] = pair
                && second.span().start() < first.span().end()
            {
                return Err(DisjointError::Overlap(first.span(), second.span()));
            }
        }
        Ok(Self { edits })
    }

    pub fn edits(&self) -> &[Edit] {
        &self.edits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(start: usize, end: usize, replacement: &str) -> Edit {
        let span = Span::new(start, end)
            .unwrap_or_else(|error| panic!("fixture span must be valid: {error}"));
        Edit::new(span, replacement.chars().collect())
            .unwrap_or_else(|error| panic!("fixture edit must be valid: {error}"))
    }

    fn disjoint(edits: Vec<Edit>) -> DisjointEdits {
        DisjointEdits::try_new(edits)
            .unwrap_or_else(|error| panic!("fixture edits must be disjoint: {error}"))
    }

    #[test]
    fn edit_requires_a_non_empty_span() {
        let empty =
            Span::new(5, 5).unwrap_or_else(|error| panic!("fixture span must be valid: {error}"));
        assert_eq!(
            Edit::new(empty, Vec::new()),
            Err(EditError::EmptySpan),
            "empty spans locate, they are not candidates"
        );
    }

    #[test]
    fn edit_keeps_span_and_replacement() {
        let candidate = edit(3, 7, "，");
        assert_eq!(candidate.span().start(), 3, "the span survives unchanged");
        assert_eq!(candidate.span().end(), 7);
        assert_eq!(candidate.replacement(), &['，']);
        assert_eq!(
            edit(3, 7, "").replacement(),
            &[] as &[char],
            "deletion is an empty replacement"
        );
        assert_eq!(edit(3, 7, "ab").replacement(), &['a', 'b']);
    }

    #[test]
    fn overlap_check_delegates_to_interval_algebra() {
        let first = edit(3, 6, "x");
        let touching = edit(6, 9, "y");
        assert!(!first.overlaps(&touching), "touching edits are disjoint");
        let overlapping = edit(5, 8, "z");
        assert!(first.overlaps(&overlapping), "strict overlap counts");
        assert!(first.overlaps(&first), "an edit overlaps its own span");
    }

    #[test]
    fn proven_disjoint_accepts_touching_empty_and_unsorted_sets() {
        let proven = disjoint(vec![edit(6, 9, "y"), edit(3, 6, "x"), edit(12, 13, "z")]);
        assert_eq!(proven.edits().len(), 3);
        let empty: Vec<Edit> = Vec::new();
        assert_eq!(disjoint(empty).edits().len(), 0);
        let touching_pair = disjoint(vec![edit(3, 5, "a"), edit(5, 8, "b")]);
        assert_eq!(touching_pair.edits().len(), 2);
    }

    #[test]
    fn proven_disjoint_rejects_overlapping_pairs_wherever_they_sit() {
        let overlapping =
            DisjointEdits::try_new(vec![edit(3, 6, "x"), edit(10, 12, "y"), edit(5, 8, "z")]);
        assert_eq!(
            overlapping,
            Err(DisjointError::Overlap(
                Span::new(3, 6)
                    .unwrap_or_else(|error| panic!("fixture span must be valid: {error}")),
                Span::new(5, 8)
                    .unwrap_or_else(|error| panic!("fixture span must be valid: {error}")),
            ))
        );
        let reversed = DisjointEdits::try_new(vec![edit(5, 8, "z"), edit(3, 6, "x")]);
        assert!(reversed.is_err(), "order must not hide the overlap");
        assert!(
            reversed
                .err()
                .unwrap_or_else(|| panic!("reversed must err"))
                .to_string()
                .contains("overlap")
        );
    }

    #[test]
    fn proven_disjoint_preserves_input_order_for_replay() {
        let proven = disjoint(vec![edit(10, 12, "b"), edit(1, 3, "a"), edit(20, 24, "c")]);
        let starts: Vec<usize> = proven
            .edits()
            .iter()
            .map(|item| item.span().start())
            .collect();
        assert_eq!(
            starts,
            [10, 1, 20],
            "input order is kept, sorting stays inside the check"
        );
    }
}
