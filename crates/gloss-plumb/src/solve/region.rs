//! 区域表：裁决层只看区间与权重，区域以跨度表进入裁决——外部区域与保护区
//! 由入口装配成全局表，避让、限定、白名单随各候选的约束携带。表在构造时
//! 校验：跨度按起点与终点升序，任意两条不相交，首尾相接合法；校验不过交
//! 回类型化错误，不静默排序——乱序与重叠是装配侧的缺陷，裁决层拒收而非
//! 代修。判据两把：完全落入其一，供避让、限定、白名单与保护区共用；有任
//! 一字符重叠，供硬避让专用——外部区域按相交判，候选与区域有任何重叠就
//! 让开。空跨度只用于定位，落在表里不覆盖任何字符位，合法。

use core::fmt;

use crate::core::span::Span;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RegionTable {
    spans: Vec<Span>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegionError {
    Unordered { previous: Span, next: Span },
    Overlap { previous: Span, next: Span },
}

impl fmt::Display for RegionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unordered { previous, next } => write!(
                f,
                "region table is unordered: [{}, {}) comes after [{}, {})",
                previous.start(),
                previous.end(),
                next.start(),
                next.end(),
            ),
            Self::Overlap { previous, next } => write!(
                f,
                "region table overlaps: [{}, {}) and [{}, {})",
                previous.start(),
                previous.end(),
                next.start(),
                next.end(),
            ),
        }
    }
}

impl std::error::Error for RegionError {}

impl RegionTable {
    pub fn try_new(spans: Vec<Span>) -> Result<Self, RegionError> {
        let mut iter = spans.iter().zip(spans.iter().skip(1));
        for (previous, next) in iter.by_ref() {
            if next < previous {
                return Err(RegionError::Unordered {
                    previous: *previous,
                    next: *next,
                });
            }
            if next.start() < previous.end() {
                return Err(RegionError::Overlap {
                    previous: *previous,
                    next: *next,
                });
            }
        }
        Ok(Self { spans })
    }

    pub fn spans(&self) -> &[Span] {
        &self.spans
    }

    pub fn len(&self) -> usize {
        self.spans.len()
    }

    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    pub fn covers(&self, span: &Span) -> bool {
        self.spans.iter().any(|area| area.contains_span(span))
    }

    pub fn intersects_any(&self, span: &Span) -> bool {
        self.spans.iter().any(|area| area.intersects(span))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(start: usize, end: usize) -> Span {
        Span::new(start, end).unwrap_or_else(|error| panic!("fixture span must be valid: {error}"))
    }

    fn table(spans: Vec<Span>) -> RegionTable {
        RegionTable::try_new(spans)
            .unwrap_or_else(|error| panic!("fixture table must be well-formed: {error}"))
    }

    #[test]
    fn validated_constructor_accepts_sorted_disjoint_and_touching_tables() {
        let well_formed = table(vec![span(1, 3), span(3, 5), span(8, 9)]);
        assert_eq!(well_formed.len(), 3);
        let single = table(vec![span(0, 4)]);
        assert_eq!(single.len(), 1);
        assert!(table(Vec::new()).is_empty(), "an empty table is a table");
        let located = table(vec![span(2, 2), span(5, 8)]);
        assert_eq!(located.len(), 2, "an empty span locates without covering");
    }

    #[test]
    fn validated_constructor_rejects_unordered_and_overlapping_tables() {
        let unordered = RegionTable::try_new(vec![span(5, 8), span(1, 3)]);
        assert_eq!(
            unordered,
            Err(RegionError::Unordered {
                previous: span(5, 8),
                next: span(1, 3),
            })
        );
        let overlapping = RegionTable::try_new(vec![span(1, 5), span(4, 8)]);
        assert_eq!(
            overlapping,
            Err(RegionError::Overlap {
                previous: span(1, 5),
                next: span(4, 8),
            })
        );
        let duplicated = RegionTable::try_new(vec![span(1, 5), span(1, 5)]);
        assert!(duplicated.is_err(), "a repeated span overlaps itself");
        assert!(
            unordered.unwrap_err().to_string().contains("unordered"),
            "the unordered message names the failure"
        );
    }

    #[test]
    fn covers_requires_full_containment_of_one_member() {
        let areas = table(vec![span(3, 8), span(10, 12)]);
        assert!(areas.covers(&span(3, 8)), "a member covers itself");
        assert!(areas.covers(&span(4, 6)));
        assert!(areas.covers(&span(5, 5)), "a locating point inside");
        assert!(!areas.covers(&span(2, 8)), "start escapes every member");
        assert!(!areas.covers(&span(8, 10)), "a gap between members");
        assert!(!areas.covers(&span(11, 13)), "end escapes the member");
    }

    #[test]
    fn intersects_any_requires_one_shared_character_position() {
        let areas = table(vec![span(3, 8), span(10, 12)]);
        assert!(
            areas.intersects_any(&span(7, 9)),
            "one shared position counts"
        );
        assert!(areas.intersects_any(&span(1, 4)));
        assert!(areas.intersects_any(&span(11, 12)));
        assert!(
            !areas.intersects_any(&span(8, 10)),
            "touching shares no position"
        );
        assert!(!areas.intersects_any(&span(12, 15)), "beyond every member");
        assert!(
            !areas.intersects_any(&span(4, 4)),
            "an empty span shares none"
        );
    }

    #[test]
    fn reads_return_the_construction_spans_in_order() {
        let areas = table(vec![span(6, 9), span(12, 13)]);
        assert_eq!(areas.spans(), &[span(6, 9), span(12, 13)]);
    }
}

#[cfg(test)]
mod prop {
    use super::RegionTable;
    use crate::core::span::Span;
    use proptest::prelude::*;

    fn well_formed_spans() -> impl Strategy<Value = Vec<Span>> {
        proptest::collection::vec((0usize..=40, 1usize..=20), 0..=8).prop_map(|pieces| {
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

    proptest! {
        #[test]
        fn tables_stay_ordered_and_pairwise_disjoint(
            spans in well_formed_spans(),
        ) {
            let areas = RegionTable::try_new(spans)
                .unwrap_or_else(|error| panic!("well-formed fixtures must construct: {error}"));
            let mut pairwise_disjoint = true;
            let mut ordered = true;
            let mut previous: Option<Span> = None;
            for span in areas.spans() {
                if let Some(before) = previous {
                    ordered &= before < *span;
                    pairwise_disjoint &= before.end() <= span.start();
                }
                previous = Some(*span);
            }
            prop_assert!(ordered, "members must ascend by start and end");
            prop_assert!(
                pairwise_disjoint,
                "members must not share any character position"
            );
        }
    }
}
