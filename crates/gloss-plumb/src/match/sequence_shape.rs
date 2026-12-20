//! 序列匹配体的构造相称面：要素、谓词、键、种类过滤、段数界与深度上限的
//! 组合核验，相称矩阵在此逐组合拒绝（编号向量谓词认编号要素、层级谓词认标
//! 题、运行面谓词认列举项、对不上认目次引注题注三表），过滤值落在题注种类
//! 与引注对象两个封闭词表内，参数越界（计数为零、段数界倒置、上限随非层级
//! 谓词）同样拒绝；相称错误类型带文字诊断，供装载边界的折算环转成带文件与
//! 字段的匹配体错误。本件不折算、不运行，运行归要素序列匹配器（sequence）。

use super::sequence::{ElementName, KeyName, KindFilter, PredicateName};

pub(super) fn numbered_shape(
    element: ElementName,
    key: Option<KeyName>,
    predicate: PredicateName,
) -> Result<(), SequenceError> {
    if !matches!(
        element,
        ElementName::Heading | ElementName::Caption | ElementName::Reference
    ) {
        return Err(SequenceError::ElementMismatch { element, predicate });
    }
    if key != Some(KeyName::Number) {
        return Err(SequenceError::KeyMismatch { predicate, key });
    }
    Ok(())
}

pub(super) fn level_shape(
    element: ElementName,
    key: Option<KeyName>,
    predicate: PredicateName,
) -> Result<(), SequenceError> {
    if element != ElementName::Heading {
        return Err(SequenceError::ElementMismatch { element, predicate });
    }
    if key != Some(KeyName::Level) {
        return Err(SequenceError::KeyMismatch { predicate, key });
    }
    Ok(())
}

pub(super) fn run_shape(
    element: ElementName,
    key: Option<KeyName>,
    predicate: PredicateName,
    expected: Option<u32>,
) -> Result<(), SequenceError> {
    if element != ElementName::Item {
        return Err(SequenceError::ElementMismatch { element, predicate });
    }
    if key != Some(KeyName::Marker) {
        return Err(SequenceError::KeyMismatch { predicate, key });
    }
    if predicate == PredicateName::Count && expected.is_none() {
        return Err(SequenceError::CountNeedsExpected);
    }
    if predicate == PredicateName::Dangling && expected.is_some() {
        return Err(SequenceError::ExpectedStray);
    }
    Ok(())
}

pub(super) fn counterpart_shape(
    element: ElementName,
    key: Option<KeyName>,
    expected: Option<u32>,
) -> Result<(), SequenceError> {
    if !matches!(
        element,
        ElementName::Toc | ElementName::Reference | ElementName::Caption
    ) {
        return Err(SequenceError::ElementMismatch {
            element,
            predicate: PredicateName::Mismatch,
        });
    }
    if key.is_some() {
        return Err(SequenceError::KeyOnMismatch);
    }
    if expected.is_some() {
        return Err(SequenceError::ExpectedStray);
    }
    Ok(())
}

pub(super) fn kind_shape(
    element: ElementName,
    predicate: PredicateName,
    of_kind: Option<KindFilter>,
) -> Result<(), SequenceError> {
    let Some(filter) = of_kind else {
        return Ok(());
    };
    let admitted = match element {
        ElementName::Caption => {
            matches!(
                filter,
                KindFilter::Figure | KindFilter::Table | KindFilter::Formula
            )
        }
        ElementName::Reference => matches!(
            filter,
            KindFilter::Figure | KindFilter::Table | KindFilter::Formula | KindFilter::Section
        ),
        _ => false,
    };
    let judged = matches!(
        predicate,
        PredicateName::Mismatch
            | PredicateName::Gap
            | PredicateName::Repeat
            | PredicateName::Regress
    );
    if !admitted || !judged {
        return Err(SequenceError::KindOnElement { element, filter });
    }
    Ok(())
}

pub(super) fn segment_shape(
    predicate: PredicateName,
    min_segments: Option<u32>,
    max_segments: Option<u32>,
) -> Result<(), SequenceError> {
    if (min_segments.is_some() || max_segments.is_some())
        && !matches!(
            predicate,
            PredicateName::Gap
                | PredicateName::Repeat
                | PredicateName::Regress
                | PredicateName::Mismatch
        )
    {
        return Err(SequenceError::SegmentsOnPredicate { predicate });
    }
    if let (Some(min), Some(max)) = (min_segments, max_segments)
        && min > max
    {
        return Err(SequenceError::SegmentBoundsReversed { min, max });
    }
    Ok(())
}

pub(super) fn ceiling_shape(
    element: ElementName,
    predicate: PredicateName,
    key: Option<KeyName>,
    ceiling: Option<u32>,
) -> Result<(), SequenceError> {
    let Some(_) = ceiling else {
        return Ok(());
    };
    if element != ElementName::Heading
        || predicate != PredicateName::Skip
        || key != Some(KeyName::Level)
    {
        return Err(SequenceError::CeilingOnPredicate { element, predicate });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SequenceError {
    ElementMismatch {
        element: ElementName,
        predicate: PredicateName,
    },
    KeyMismatch {
        predicate: PredicateName,
        key: Option<KeyName>,
    },
    CountNeedsExpected,
    ExpectedStray,
    ExpectedZero,
    KeyOnMismatch,
    KindOnElement {
        element: ElementName,
        filter: KindFilter,
    },
    SegmentsOnPredicate {
        predicate: PredicateName,
    },
    SegmentBoundsReversed {
        min: u32,
        max: u32,
    },
    CeilingOnPredicate {
        element: ElementName,
        predicate: PredicateName,
    },
}

impl core::fmt::Display for SequenceError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::ElementMismatch { element, predicate } => write!(
                f,
                "the {predicate:?} predicate does not judge {element:?} elements"
            ),
            Self::KeyMismatch { predicate, key } => {
                write!(
                    f,
                    "the {predicate:?} predicate does not read the key {key:?}"
                )
            }
            Self::CountNeedsExpected => {
                write!(
                    f,
                    "the count predicate must declare the expected run length"
                )
            }
            Self::ExpectedStray => {
                write!(f, "the expected length rides on the count predicate only")
            }
            Self::ExpectedZero => write!(f, "the expected length must be at least one"),
            Self::KeyOnMismatch => write!(f, "the mismatch predicate reads no key"),
            Self::KindOnElement { element, filter } => {
                write!(
                    f,
                    "the {filter:?} kind filter does not apply to {element:?} elements here"
                )
            }
            Self::SegmentsOnPredicate { predicate } => {
                write!(
                    f,
                    "the segment bounds ride on the vector predicates only, not {predicate:?}"
                )
            }
            Self::SegmentBoundsReversed { min, max } => {
                write!(
                    f,
                    "the segment bounds are reversed: min {min} above max {max}"
                )
            }
            Self::CeilingOnPredicate { element, predicate } => {
                write!(
                    f,
                    "the depth ceiling rides on the heading level predicate only, not {predicate:?} on {element:?}"
                )
            }
        }
    }
}

impl std::error::Error for SequenceError {}
