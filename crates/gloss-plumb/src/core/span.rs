//! 半开区间：字符下标坐标系里的跨度与区域。两端私有，构造时校验起点不超
//! 终点，空区间合法——只用于定位，不作候选；候选的非空性由编辑件的构造
//! 保证。
//!
//! 两条代数：包含是区间完全落在区域内且含端点；相交是两个非空区间严格重
//! 叠，首尾相接不算，空区间与任何区间都不相交。全序按起点与终点升序，区
//! 域表与调度排序直接使用这个次序。

use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Span {
    start: usize,
    end: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpanError {
    Reversed { start: usize, end: usize },
}

impl fmt::Display for SpanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self::Reversed { start, end } = self;
        write!(f, "span start {start} is after end {end}")
    }
}

impl std::error::Error for SpanError {}

impl Span {
    pub fn new(start: usize, end: usize) -> Result<Self, SpanError> {
        if start > end {
            return Err(SpanError::Reversed { start, end });
        }
        Ok(Self { start, end })
    }

    pub fn start(&self) -> usize {
        self.start
    }

    pub fn end(&self) -> usize {
        self.end
    }

    pub fn len(&self) -> usize {
        self.end - self.start
    }

    pub fn is_empty(&self) -> bool {
        self.end == self.start
    }

    pub fn contains(&self, position: usize) -> bool {
        self.start <= position && position < self.end
    }

    pub fn contains_span(&self, other: &Span) -> bool {
        self.start <= other.start && other.end <= self.end
    }

    pub fn intersects(&self, other: &Span) -> bool {
        !self.is_empty() && !other.is_empty() && self.start < other.end && other.start < self.end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(start: usize, end: usize) -> Span {
        Span::new(start, end).unwrap_or_else(|error| panic!("fixture span must be valid: {error}"))
    }

    fn rejected(start: usize, end: usize) -> SpanError {
        Span::new(start, end)
            .err()
            .unwrap_or_else(|| panic!("fixture span [{start}, {end}) must be rejected"))
    }

    #[test]
    fn validated_constructor_accepts_half_open_and_empty_spans() {
        let full = span(3, 8);
        assert_eq!(full.start(), 3);
        assert_eq!(full.end(), 8);
        assert_eq!(full.len(), 5);
        assert!(!full.is_empty());

        let empty = span(5, 5);
        assert_eq!(empty.len(), 0);
        assert!(empty.is_empty());
        assert!(span(0, 0).is_empty(), "an empty span at the origin as well");
    }

    #[test]
    fn validated_constructor_rejects_reversed_ends() {
        assert_eq!(rejected(5, 3), SpanError::Reversed { start: 5, end: 3 });
        assert!(rejected(usize::MAX, 1).to_string().contains("after"));
    }

    #[test]
    fn containment_requires_full_coverage_including_endpoints() {
        let area = span(3, 8);
        assert!(area.contains_span(&span(3, 8)), "a region contains itself");
        assert!(area.contains_span(&span(4, 7)));
        assert!(area.contains_span(&span(3, 5)));
        assert!(area.contains_span(&span(5, 8)));
        assert!(area.contains_span(&span(5, 5)), "a locating point inside");
        assert!(!area.contains_span(&span(2, 8)), "start escapes the region");
        assert!(!area.contains_span(&span(3, 9)), "end escapes the region");
        assert!(!area.contains_span(&span(4, 9)));
        assert!(!area.contains_span(&span(1, 2)));
    }

    #[test]
    fn position_membership_is_half_open() {
        let area = span(3, 8);
        assert!(area.contains(3));
        assert!(area.contains(7));
        assert!(!area.contains(8), "the end boundary is outside");
        assert!(!area.contains(2));
        assert!(!span(5, 5).contains(5), "an empty span covers no position");
    }

    #[test]
    fn intersection_requires_strict_overlap() {
        assert!(span(3, 6).intersects(&span(5, 8)), "strict overlap counts");
        assert!(span(1, 9).intersects(&span(3, 5)), "containment overlaps");
        assert!(
            !span(3, 5).intersects(&span(5, 8)),
            "touching spans do not overlap"
        );
        assert!(
            !span(1, 2).intersects(&span(3, 5)),
            "disjoint spans do not overlap"
        );
    }

    #[test]
    fn empty_interval_intersects_nothing() {
        assert!(!span(5, 5).intersects(&span(3, 8)));
        assert!(!span(3, 8).intersects(&span(5, 5)));
        assert!(!span(5, 5).intersects(&span(5, 5)));
    }

    #[test]
    fn order_sorts_by_start_then_end() {
        let mut spans = [span(3, 5), span(1, 9), span(3, 4), span(1, 2)];
        spans.sort_unstable();
        assert_eq!(spans, [span(1, 2), span(1, 9), span(3, 4), span(3, 5)]);
        assert_eq!(span(0, usize::MAX).len(), usize::MAX);
    }
}

#[cfg(test)]
mod prop {
    use super::Span;
    use proptest::prelude::*;

    fn spans() -> impl Strategy<Value = (Span, Span)> {
        (
            0usize..=1000usize,
            0usize..=1000usize,
            0usize..=1000usize,
            0usize..=1000usize,
        )
            .prop_map(|(first_start, first_len, second_start, second_len)| {
                (
                    Span::new(first_start, first_start + first_len).unwrap_or_else(|error| {
                        panic!("bounded fixture spans stay valid: {error}")
                    }),
                    Span::new(second_start, second_start + second_len).unwrap_or_else(|error| {
                        panic!("bounded fixture spans stay valid: {error}")
                    }),
                )
            })
    }

    proptest! {
        #[test]
        fn intersection_is_symmetric(
            (first, second) in spans(),
        ) {
            prop_assert_eq!(
                first.intersects(&second),
                second.intersects(&first),
                "intersection must treat both operands alike"
            );
        }
    }
}
