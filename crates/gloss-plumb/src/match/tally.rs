//! 全文计票匹配器：整篇文档上按声明键计票，两派写法并存且少数派成派时，报
//! 出少数派各要素的区间——缩进一致、日期风格一致一类全文统计的判定面。票面
//! 与归属逐要素折算：每个带键要素一票，票值由要素序列匹配器的键值投影给出
//! （scalar_rows）——与序列谓词同源，不另养一份归属表；计票两步——逐派计数
//! 与逐要素归属计数必须一致（性质“计票一致”）。开票条件全不满足即静默：只
//! 有一派、最高票并列（无明确多数派）、任一派票数不足每派下限、少数派占比
//! 超过千分门槛。门槛是千分数，与全分包一致不用浮点；整篇作用面只判不改。

use crate::core::span::Span;
use crate::scan::document::DocumentElements;

use super::key_rows::{scalar_key_applies, scalar_rows};
use super::sequence::{ElementName, KeyName};

pub const DEFAULT_MIN_EACH: u32 = 2;
pub const DEFAULT_MAX_MINORITY_PERMILLE: u32 = 500;

const PERMILLE: u64 = 1000;

#[derive(Debug, Clone)]
pub struct TallyBody {
    element: ElementName,
    key: KeyName,
    min_each: u32,
    max_minority_permille: u32,
    camps: Option<Vec<u32>>,
}

impl TallyBody {
    pub fn try_new(
        element: ElementName,
        key: KeyName,
        min_each: u32,
        max_minority_permille: u32,
        camps: Option<Vec<u32>>,
    ) -> Result<Self, TallyError> {
        if key == KeyName::Number || !scalar_key_applies(element, key) {
            return Err(TallyError::KeyNotScalable { element, key });
        }
        if min_each == 0 {
            return Err(TallyError::MinEachZero);
        }
        if max_minority_permille == 0 || max_minority_permille > PERMILLE as u32 {
            return Err(TallyError::MinorityThresholdOutOfRange {
                permille: max_minority_permille,
            });
        }
        if let Some(list) = &camps
            && list.is_empty()
        {
            return Err(TallyError::CampsEmpty);
        }
        Ok(Self {
            element,
            key,
            min_each,
            max_minority_permille,
            camps,
        })
    }

    pub fn element(&self) -> ElementName {
        self.element
    }

    pub fn key(&self) -> KeyName {
        self.key
    }

    pub fn min_each(&self) -> u32 {
        self.min_each
    }

    pub fn max_minority_permille(&self) -> u32 {
        self.max_minority_permille
    }

    pub fn declared_camps(&self) -> Option<&[u32]> {
        self.camps.as_deref()
    }

    pub fn camps(&self, doc: &DocumentElements) -> Vec<(u32, usize)> {
        count_camps(&self.votes(doc))
    }

    pub fn run(&self, doc: &DocumentElements) -> Vec<Span> {
        let rows = scalar_rows(self.element, self.key, doc);
        let mut spans: Vec<Span> = Vec::new();
        let mut votes: Vec<u32> = Vec::new();
        for (span, value) in rows.spans().iter().zip(rows.values()) {
            if self.camps.as_ref().is_none_or(|list| list.contains(value)) {
                spans.push(*span);
                votes.push(*value);
            }
        }
        let counts = count_camps(&votes);
        let (leading, leaders) = leading_camp(&counts);
        let Some(majority) = leading.filter(|_| leaders == 1) else {
            return Vec::new();
        };
        let majority_count = counts
            .iter()
            .find(|&&(camp, _)| camp == majority)
            .map(|&(_, count)| count)
            .unwrap_or(0);
        let minority: Vec<Span> = spans
            .iter()
            .zip(votes.iter())
            .filter(|&(_, &vote)| vote != majority)
            .map(|(span, _)| *span)
            .collect();
        let minority_count = minority.len();
        let floor = self.min_each as usize;
        if floor > majority_count || floor > minority_count {
            return Vec::new();
        }
        let total = votes.len();
        if minority_count as u64 * PERMILLE > u64::from(self.max_minority_permille) * total as u64 {
            return Vec::new();
        }
        minority
    }

    fn votes(&self, doc: &DocumentElements) -> Vec<u32> {
        let rows = scalar_rows(self.element, self.key, doc);
        match &self.camps {
            None => rows.values().to_vec(),
            Some(list) => rows
                .values()
                .iter()
                .filter(|&value| list.contains(value))
                .copied()
                .collect(),
        }
    }
}

pub(crate) fn count_camps(values: &[u32]) -> Vec<(u32, usize)> {
    let mut camps: Vec<(u32, usize)> = Vec::new();
    for &vote in values {
        match camps.iter_mut().find(|(camp, _)| camp == &vote) {
            Some((_, count)) => *count += 1,
            None => camps.push((vote, 1)),
        }
    }
    camps
}

fn leading_camp(counts: &[(u32, usize)]) -> (Option<u32>, usize) {
    let Some(&(_, top)) = counts.iter().max_by_key(|&(_, count)| count) else {
        return (None, 0);
    };
    let leaders = counts.iter().filter(|&(_, count)| *count == top).count();
    let camp = counts
        .iter()
        .find(|&(_, count)| *count == top)
        .map(|&(camp, _)| camp);
    (camp, leaders)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TallyError {
    KeyNotScalable { element: ElementName, key: KeyName },
    MinEachZero,
    MinorityThresholdOutOfRange { permille: u32 },
    CampsEmpty,
}

impl core::fmt::Display for TallyError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::KeyNotScalable { element, key } => {
                write!(f, "the key {key:?} carries no vote on {element:?} elements")
            }
            Self::MinEachZero => write!(f, "the per-camp floor must be at least one"),
            Self::MinorityThresholdOutOfRange { permille } => {
                write!(
                    f,
                    "the minority threshold {permille} permille is outside 1 to 1000"
                )
            }
            Self::CampsEmpty => write!(f, "the declared camp list must not be empty"),
        }
    }
}

impl std::error::Error for TallyError {}

#[cfg(test)]
mod tests {
    use crate::core::span::Span;
    use crate::scan::document::{self, HeadingMark};

    use super::*;

    fn scanned(raw: &str) -> DocumentElements {
        let chars: Vec<char> = raw.chars().collect();
        document::scan_document(&chars, &[], &[])
            .unwrap_or_else(|error| panic!("fixture scan must build: {error}"))
    }

    fn body(element: ElementName, key: KeyName, min_each: u32, permille: u32) -> TallyBody {
        TallyBody::try_new(element, key, min_each, permille, None)
            .unwrap_or_else(|error| panic!("fixture tally body must build: {error}"))
    }

    fn body_with_camps(
        element: ElementName,
        key: KeyName,
        min_each: u32,
        permille: u32,
        camps: Vec<u32>,
    ) -> TallyBody {
        TallyBody::try_new(element, key, min_each, permille, Some(camps))
            .unwrap_or_else(|error| panic!("fixture tally body must build: {error}"))
    }

    #[test]
    fn tally_reports_the_qualifying_minority_elements() {
        let doc = scanned("1、甲\n1、乙\n1、丙\n一、丁\n一、戊\n");
        let tally = body(ElementName::Item, KeyName::Marker, 2, 500);
        let spans = tally.run(&doc);
        assert_eq!(spans.len(), 2, "the two han-marked items are the minority");
        assert_eq!((spans[0].start(), spans[0].end()), (12, 15));
        assert_eq!((spans[1].start(), spans[1].end()), (16, 19));
        assert_eq!(tally.camps(&doc), vec![(1, 3), (2, 2)]);
    }

    #[test]
    fn tally_stays_silent_without_a_clear_majority() {
        let doc = scanned("1、甲\n1、乙\n一、丙\n一、丁\n");
        let tally = body(ElementName::Item, KeyName::Marker, 2, 500);
        assert!(tally.run(&doc).is_empty(), "a tie names no majority camp");
    }

    #[test]
    fn tally_stays_silent_when_a_camp_misses_the_per_camp_floor() {
        let doc = scanned("1、甲\n1、乙\n1、丙\n一、丁\n");
        let tally = body(ElementName::Item, KeyName::Marker, 2, 500);
        assert!(
            tally.run(&doc).is_empty(),
            "one stray item is no second style"
        );
    }

    #[test]
    fn tally_respects_the_permille_ceiling_on_the_minority_share() {
        let doc = scanned("1、甲\n1、乙\n1、丙\n1、丁\n1、戊\n一、己\n一、庚\n一、辛\n一、壬\n");
        let loose = body(ElementName::Item, KeyName::Marker, 2, 500);
        assert_eq!(
            loose.run(&doc).len(),
            4,
            "four ninths sits under five hundred permille"
        );
        let tight = body(ElementName::Item, KeyName::Marker, 2, 400);
        assert!(
            tight.run(&doc).is_empty(),
            "four ninths exceeds four hundred permille"
        );
    }

    #[test]
    fn declared_camps_keep_off_list_values_off_the_ballot() {
        let doc = scanned(
            "　　（一）加强领导；\n　　（二）落实责任；\n    （三）督促检查。\n（一）顶格对照。\n",
        );
        let open = body(ElementName::Item, KeyName::Indent, 1, 500);
        assert!(
            !open.run(&doc).is_empty(),
            "without declared camps the zero-indent item joins the vote"
        );
        let listed = body_with_camps(ElementName::Item, KeyName::Indent, 1, 500, vec![2, 4]);
        assert_eq!(
            listed.run(&doc).len(),
            1,
            "with declared camps only the two listed indent forms vote; \
             the top-aligned item stays off the ballot and the minority spans report"
        );
        let rejected =
            TallyBody::try_new(ElementName::Item, KeyName::Indent, 1, 500, Some(Vec::new()));
        assert!(matches!(rejected, Err(TallyError::CampsEmpty)));
    }

    #[test]
    fn constructor_refuses_unscalable_keys_and_out_of_range_parameters() {
        let rejected = TallyBody::try_new(ElementName::Heading, KeyName::Number, 2, 500, None);
        assert!(matches!(rejected, Err(TallyError::KeyNotScalable { .. })));
        let rejected = TallyBody::try_new(ElementName::Toc, KeyName::Marker, 2, 500, None);
        assert!(matches!(rejected, Err(TallyError::KeyNotScalable { .. })));
        let rejected = TallyBody::try_new(ElementName::Item, KeyName::Marker, 0, 500, None);
        assert!(matches!(rejected, Err(TallyError::MinEachZero)));
        let rejected = TallyBody::try_new(ElementName::Item, KeyName::Marker, 2, 0, None);
        assert!(matches!(
            rejected,
            Err(TallyError::MinorityThresholdOutOfRange { permille: 0 })
        ));
        let rejected = TallyBody::try_new(ElementName::Item, KeyName::Marker, 2, 1001, None);
        assert!(matches!(
            rejected,
            Err(TallyError::MinorityThresholdOutOfRange { permille: 1001 })
        ));
        let message = TallyError::MinorityThresholdOutOfRange { permille: 1001 }.to_string();
        assert!(
            message.contains("1000"),
            "the message names the bound: {message}"
        );
        let kept = body(ElementName::Heading, KeyName::Level, 1, 1000);
        assert_eq!((kept.min_each(), kept.max_minority_permille()), (1, 1000));
        assert_eq!(kept.element(), ElementName::Heading);
        assert_eq!(kept.key(), KeyName::Level);
    }

    #[test]
    fn tallied_levels_read_marks_and_the_inferred_pattern_level() {
        let chars: Vec<char> = "第一章 总则\n2.1 布局\n".chars().collect();
        let marks = [HeadingMark::new(
            Span::new(0, 6).unwrap_or_else(|error| panic!("fixture span: {error}")),
            1,
        )];
        let doc = document::scan_document(&chars, &[], &marks)
            .unwrap_or_else(|error| panic!("fixture scan must build: {error}"));
        let tally = body(ElementName::Heading, KeyName::Level, 1, 1000);
        assert_eq!(
            tally.camps(&doc),
            vec![(1, 1), (2, 1)],
            "the marked row votes with its declared level, the pattern row with the \
             segment count inferred from its number vector; the chapter row stays off \
             the ballot without a mark"
        );
    }
}

#[cfg(test)]
mod prop {
    use super::{ElementName, KeyName, TallyBody, scalar_rows};
    use crate::scan::document;
    use proptest::prelude::*;

    fn document_text() -> impl Strategy<Value = String> {
        let token = prop_oneof![
            2 => Just("1.2 ".to_owned()),
            2 => Just("一、".to_owned()),
            2 => Just("（1）".to_owned()),
            2 => Just("3、".to_owned()),
            2 => Just("5. ".to_owned()),
            2 => Just("- ".to_owned()),
            2 => Just("图2-1 ".to_owned()),
            2 => Just("如表3所示".to_owned()),
            2 => Just("目次".to_owned()),
            2 => Just("职责　　8".to_owned()),
            3 => prop::char::range('一', '龥').prop_map(|ch| ch.to_string()),
            2 => prop::char::range('0', '9').prop_map(|ch| ch.to_string()),
            2 => Just("。".to_owned()),
            1 => Just("　".to_owned()),
            2 => Just("\n".to_owned()),
        ];
        prop::collection::vec(token, 0..40).prop_map(|tokens| tokens.join(""))
    }

    fn combos() -> impl Strategy<Value = (ElementName, KeyName)> {
        prop_oneof![
            Just((ElementName::Item, KeyName::Marker)),
            Just((ElementName::Item, KeyName::Indent)),
            Just((ElementName::Item, KeyName::FinalPunct)),
            Just((ElementName::Heading, KeyName::DotForm)),
            Just((ElementName::Heading, KeyName::Ordinal)),
            Just((ElementName::Heading, KeyName::Level)),
            Just((ElementName::Caption, KeyName::Kind)),
            Just((ElementName::Caption, KeyName::Ending)),
            Just((ElementName::Toc, KeyName::Leader)),
            Just((ElementName::Reference, KeyName::Object)),
        ]
    }

    proptest! {
        #[test]
        fn tally_camps_count_exactly_the_per_element_attribution(
            raw in document_text(),
            (element, key) in combos(),
        ) {
            let chars: Vec<char> = raw.chars().collect();
            let doc = document::scan_document(&chars, &[], &[])
                .unwrap_or_else(|error| panic!("scan must build on arbitrary documents: {error}"));
            let tally = TallyBody::try_new(element, key, 1, 1000, None)
                .unwrap_or_else(|error| panic!("registered combos must build: {error}"));
            let rows = scalar_rows(element, key, &doc);
            let mut folded = std::collections::BTreeMap::new();
            for &vote in rows.values() {
                *folded.entry(vote).or_insert(0usize) += 1;
            }
            let camps = tally.camps(&doc);
            prop_assert_eq!(
                camps.iter().copied().collect::<std::collections::BTreeMap<u32, usize>>(),
                folded,
                "the two-camp counts equal the per-element attribution counts"
            );
            let attributed: usize = camps.iter().map(|(_, count)| *count).sum();
            prop_assert_eq!(attributed, rows.values().len(), "every element votes exactly once");
        }
    }
}
