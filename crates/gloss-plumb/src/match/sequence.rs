//! 要素序列匹配器：规则声明“要素、谓词、参数”，匹配层在要素表上按谓词取
//! 越界要素的区间。要素与谓词与键都是封闭词表：八种序列谓词在此落七种（断
//! 档、重复、回退、越级、悬空、对不上、计数不符），多数派归全文计票匹配器
//! （tally），缺项随文献批次补。序列内六种的判据口径住谓词核（predicates），
//! 本件做两件事：按要素与键把要素表投影成键值序列，与跨表核对——“对不上”
//! 按封闭配对查对应面：目次项对标题（标题文字为目次标题的后缀即对上）、引注
//! 对题注或标题（种类与编号向量都对上才算对上）、题注对引注（反方向查引）。
//! 构造期拒绝不相称的要素、谓词与键组合，运行期全函数：键缺位的要素不参与
//! 序列，键值的票面折算逐型固定。整篇作用面只判不改，产出区间交运行入口折
//! 成只报发现；本层不写日志、不读时钟、不取随机数、不做输入输出。

use serde::Deserialize;

use crate::core::span::Span;
use crate::scan::document::Reference as RefRow;
use crate::scan::document::{
    Caption, CaptionEnd, CaptionKind, DocumentElements, DotForm, Heading, LeaderForm, ListItem,
    MarkerForm, OrdinalForm, RefObject, SentenceEnd, TocEntry,
};

use super::predicates;
use super::sequence_shape::{
    SequenceError, ceiling_shape, counterpart_shape, kind_shape, level_shape, numbered_shape,
    run_shape, segment_shape,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ElementName {
    Heading,
    Item,
    Caption,
    Toc,
    Reference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PredicateName {
    Gap,
    Repeat,
    Regress,
    Skip,
    Dangling,
    Mismatch,
    Count,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyName {
    Number,
    Level,
    Marker,
    Indent,
    FinalPunct,
    DotForm,
    Ordinal,
    Leader,
    Ending,
    Kind,
    Object,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KindFilter {
    Figure,
    Table,
    Formula,
    Section,
}

#[derive(Debug, Clone)]
pub struct SequenceBody {
    element: ElementName,
    predicate: PredicateName,
    key: Option<KeyName>,
    expected: Option<u32>,
    of_kind: Option<KindFilter>,
    min_segments: Option<u32>,
    max_segments: Option<u32>,
    ceiling: Option<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct SequenceParams {
    pub expected: Option<u32>,
    pub of_kind: Option<KindFilter>,
    pub min_segments: Option<u32>,
    pub max_segments: Option<u32>,
    pub ceiling: Option<u32>,
}

impl SequenceBody {
    pub fn try_new(
        element: ElementName,
        predicate: PredicateName,
        key: Option<KeyName>,
        params: SequenceParams,
    ) -> Result<Self, SequenceError> {
        let SequenceParams {
            expected,
            of_kind,
            min_segments,
            max_segments,
            ceiling,
        } = params;
        if expected.is_some_and(|count| count == 0) {
            return Err(SequenceError::ExpectedZero);
        }
        match predicate {
            PredicateName::Gap | PredicateName::Repeat | PredicateName::Regress => {
                numbered_shape(element, key, predicate)?
            }
            PredicateName::Skip => level_shape(element, key, predicate)?,
            PredicateName::Dangling | PredicateName::Count => {
                run_shape(element, key, predicate, expected)?
            }
            PredicateName::Mismatch => counterpart_shape(element, key, expected)?,
        }
        kind_shape(element, predicate, of_kind)?;
        segment_shape(predicate, min_segments, max_segments)?;
        ceiling_shape(element, predicate, key, ceiling)?;
        Ok(Self {
            element,
            predicate,
            key,
            expected,
            of_kind,
            min_segments,
            max_segments,
            ceiling,
        })
    }

    pub fn element(&self) -> ElementName {
        self.element
    }

    pub fn predicate(&self) -> PredicateName {
        self.predicate
    }

    pub fn key(&self) -> Option<KeyName> {
        self.key
    }

    pub fn expected(&self) -> Option<u32> {
        self.expected
    }

    pub fn of_kind(&self) -> Option<KindFilter> {
        self.of_kind
    }

    pub fn min_segments(&self) -> Option<u32> {
        self.min_segments
    }

    pub fn max_segments(&self) -> Option<u32> {
        self.max_segments
    }

    pub fn ceiling(&self) -> Option<u32> {
        self.ceiling
    }

    pub fn run(&self, chars: &[char], doc: &DocumentElements) -> Vec<Span> {
        match self.predicate {
            PredicateName::Gap | PredicateName::Repeat | PredicateName::Regress => {
                let rows = self.vector_rows(doc);
                let slices: Vec<&[u32]> =
                    rows.iter().map(|(_, vector)| vector.as_slice()).collect();
                let hits = match self.predicate {
                    PredicateName::Gap => predicates::gap_positions(&slices),
                    PredicateName::Repeat => predicates::repeat_positions(&slices),
                    _ => predicates::regress_positions(&slices),
                };
                hits.into_iter()
                    .filter_map(|index| rows.get(index).map(|row| row.0))
                    .collect()
            }
            PredicateName::Skip => match self.ceiling {
                Some(depth) => self.run_ceiling(doc, depth),
                None => self.run_scalar(doc, predicates::skip_positions),
            },
            PredicateName::Dangling => self.run_scalar(doc, predicates::dangling_positions),
            PredicateName::Count => self.run_count(doc),
            PredicateName::Mismatch => self.mismatch_spans(chars, doc),
        }
    }

    fn run_scalar(&self, doc: &DocumentElements, judge: fn(&[u32]) -> Vec<usize>) -> Vec<Span> {
        let rows = scalar_rows(self.element, self.key.unwrap_or(KeyName::Marker), doc);
        judge(rows.values())
            .into_iter()
            .filter_map(|index| rows.spans().get(index).copied())
            .collect()
    }

    fn run_ceiling(&self, doc: &DocumentElements, depth: u32) -> Vec<Span> {
        let rows = scalar_rows(self.element, self.key.unwrap_or(KeyName::Level), doc);
        rows.spans()
            .iter()
            .zip(rows.values())
            .filter(|&(_, &level)| level > depth)
            .map(|(span, _)| *span)
            .collect()
    }

    fn run_count(&self, doc: &DocumentElements) -> Vec<Span> {
        let rows = scalar_rows(self.element, self.key.unwrap_or(KeyName::Marker), doc);
        let expected = self.expected.unwrap_or(1);
        predicates::count_positions(rows.values(), expected)
            .into_iter()
            .filter_map(|index| rows.spans().get(index).copied())
            .collect()
    }

    fn vector_rows(&self, doc: &DocumentElements) -> Vec<(Span, Vec<u32>)> {
        let rows: Vec<(Span, Vec<u32>)> = match self.element {
            ElementName::Heading => doc
                .headings()
                .iter()
                .filter(|row| !row.number().is_empty())
                .map(|row| (row.span(), row.number().to_vec()))
                .collect(),
            ElementName::Caption => doc
                .captions()
                .iter()
                .filter(|row| kind_admits(self.of_kind, row.kind()))
                .map(|row| (row.span(), super::counterpart::caption_vector(row)))
                .collect(),
            ElementName::Reference => doc
                .references()
                .iter()
                .filter(|row| object_admits(self.of_kind, row.object()))
                .map(|row| (row.span(), row.number().to_vec()))
                .collect(),
            _ => Vec::new(),
        };
        rows.into_iter()
            .filter(|(_, vector)| {
                self.min_segments
                    .is_none_or(|floor| vector.len() as u32 >= floor)
                    && self
                        .max_segments
                        .is_none_or(|roof| vector.len() as u32 <= roof)
            })
            .collect()
    }

    fn mismatch_spans(&self, chars: &[char], doc: &DocumentElements) -> Vec<Span> {
        let in_bounds = |vector: &[u32]| {
            self.min_segments
                .is_none_or(|floor| vector.len() as u32 >= floor)
                && self
                    .max_segments
                    .is_none_or(|roof| vector.len() as u32 <= roof)
        };
        super::counterpart::mismatch_rows(self.element, self.of_kind, chars, doc)
            .into_iter()
            .filter(|(_, vector)| in_bounds(vector))
            .map(|(span, _)| span)
            .collect()
    }
}

fn kind_admits(filter: Option<KindFilter>, kind: crate::scan::document::CaptionKind) -> bool {
    use crate::scan::document::CaptionKind as K;
    matches!(
        (filter, kind),
        (None, _)
            | (Some(KindFilter::Figure), K::Figure)
            | (Some(KindFilter::Table), K::Table)
            | (Some(KindFilter::Formula), K::Formula)
    )
}

fn object_admits(filter: Option<KindFilter>, object: crate::scan::document::RefObject) -> bool {
    use crate::scan::document::RefObject as O;
    matches!(
        (filter, object),
        (None, _)
            | (Some(KindFilter::Figure), O::Figure)
            | (Some(KindFilter::Table), O::Table)
            | (Some(KindFilter::Formula), O::Formula)
            | (Some(KindFilter::Section), O::Section)
    )
}

#[derive(Default)]
pub(crate) struct KeyRows {
    spans: Vec<Span>,
    values: Vec<u32>,
}

impl KeyRows {
    pub(crate) fn spans(&self) -> &[Span] {
        &self.spans
    }

    pub(crate) fn values(&self) -> &[u32] {
        &self.values
    }

    fn extend(&mut self, rows: impl Iterator<Item = (Span, u32)>) {
        for (span, value) in rows {
            self.spans.push(span);
            self.values.push(value);
        }
    }
}

fn gather<T>(
    rows: &mut KeyRows,
    table: &[T],
    span_of: impl Fn(&T) -> Span,
    vote_of: impl Fn(&T) -> u32,
) {
    rows.extend(table.iter().map(|row| (span_of(row), vote_of(row))));
}

pub(crate) fn scalar_rows(element: ElementName, key: KeyName, doc: &DocumentElements) -> KeyRows {
    use ElementName as E;
    use KeyName as K;

    let mut rows = KeyRows::default();
    match (element, key) {
        (E::Item, K::Marker) => gather(&mut rows, doc.items(), ListItem::span, |row| {
            marker_vote(row.marker())
        }),
        (E::Item, K::Indent) => gather(&mut rows, doc.items(), ListItem::span, ListItem::indent),
        (E::Item, K::FinalPunct) => gather(&mut rows, doc.items(), ListItem::span, |row| {
            punct_vote(row.final_punct())
        }),
        (E::Heading, K::DotForm) => gather(&mut rows, doc.headings(), Heading::span, |row| {
            dot_vote(row.dot_form())
        }),
        (E::Heading, K::Ordinal) => gather(&mut rows, doc.headings(), Heading::span, |row| {
            ordinal_vote(row.ordinal())
        }),
        (E::Heading, K::Level) => rows.extend(
            doc.headings()
                .iter()
                .filter_map(|row| Some((row.span(), row.level()?))),
        ),
        (E::Caption, K::Kind) => gather(&mut rows, doc.captions(), Caption::span, |row| {
            kind_vote(row.kind())
        }),
        (E::Caption, K::Ending) => gather(&mut rows, doc.captions(), Caption::span, |row| {
            ending_vote(row.ending())
        }),
        (E::Toc, K::Leader) => gather(&mut rows, doc.toc_entries(), TocEntry::span, |row| {
            leader_vote(row.leader())
        }),
        (E::Reference, K::Object) => gather(&mut rows, doc.references(), RefRow::span, |row| {
            object_vote(row.object())
        }),
        _ => {}
    }
    rows
}

pub(crate) fn scalar_key_applies(element: ElementName, key: KeyName) -> bool {
    matches!(
        (element, key),
        (ElementName::Item, KeyName::Marker)
            | (ElementName::Item, KeyName::Indent)
            | (ElementName::Item, KeyName::FinalPunct)
            | (ElementName::Heading, KeyName::DotForm)
            | (ElementName::Heading, KeyName::Ordinal)
            | (ElementName::Heading, KeyName::Level)
            | (ElementName::Caption, KeyName::Kind)
            | (ElementName::Caption, KeyName::Ending)
            | (ElementName::Toc, KeyName::Leader)
            | (ElementName::Reference, KeyName::Object)
    )
}

fn marker_vote(form: MarkerForm) -> u32 {
    match form {
        MarkerForm::Digit => 1,
        MarkerForm::Han => 2,
        MarkerForm::Paren => 3,
        MarkerForm::Bullet => 4,
    }
}

fn punct_vote(form: SentenceEnd) -> u32 {
    match form {
        SentenceEnd::Period => 1,
        SentenceEnd::Exclaim => 2,
        SentenceEnd::Question => 3,
        SentenceEnd::Semicolon => 4,
        SentenceEnd::Colon => 5,
        SentenceEnd::Comma => 6,
        SentenceEnd::Dunhao => 7,
        SentenceEnd::Unmarked => 8,
    }
}

fn dot_vote(form: DotForm) -> u32 {
    match form {
        DotForm::Dot => 1,
        DotForm::FullStop => 2,
        DotForm::Dunhao => 3,
        DotForm::CloseParen => 4,
        DotForm::Absent => 5,
    }
}

fn ordinal_vote(form: OrdinalForm) -> u32 {
    match form {
        OrdinalForm::Arabic => 1,
        OrdinalForm::Han => 2,
        OrdinalForm::Paren => 3,
        OrdinalForm::Chapter => 4,
        OrdinalForm::Absent => 5,
    }
}

fn leader_vote(form: LeaderForm) -> u32 {
    match form {
        LeaderForm::Dots => 1,
        LeaderForm::Blanks => 2,
    }
}

fn ending_vote(form: CaptionEnd) -> u32 {
    match form {
        CaptionEnd::Colon => 1,
        CaptionEnd::Space => 2,
        CaptionEnd::Absent => 3,
    }
}

fn kind_vote(form: CaptionKind) -> u32 {
    match form {
        CaptionKind::Figure => 1,
        CaptionKind::Table => 2,
        CaptionKind::Formula => 3,
    }
}

fn object_vote(form: RefObject) -> u32 {
    match form {
        RefObject::Figure => 1,
        RefObject::Table => 2,
        RefObject::Formula => 3,
        RefObject::Section => 4,
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::indexing_slicing,
        reason = "夹具按字符位切片取要素文本，位由同一夹具的扫描结果给出恒在界内"
    )]

    use crate::core::span::Span;
    use crate::scan::document::{self, HeadingMark};

    use super::*;

    fn scanned(raw: &str, marks: &[(usize, usize, u32)]) -> DocumentElements {
        let chars: Vec<char> = raw.chars().collect();
        let marks: Vec<HeadingMark> = marks
            .iter()
            .map(|&(start, end, level)| {
                HeadingMark::new(
                    Span::new(start, end)
                        .unwrap_or_else(|error| panic!("fixture mark must be valid: {error}")),
                    level,
                )
            })
            .collect();
        document::scan_document(&chars, &[], &marks)
            .unwrap_or_else(|error| panic!("fixture scan must build: {error}"))
    }

    fn body(
        element: ElementName,
        predicate: PredicateName,
        key: Option<KeyName>,
        expected: Option<u32>,
    ) -> SequenceBody {
        SequenceBody::try_new(
            element,
            predicate,
            key,
            SequenceParams {
                expected,
                ..SequenceParams::default()
            },
        )
        .unwrap_or_else(|error| panic!("fixture sequence body must build: {error}"))
    }

    fn bounds(chars: &[char], spans: &[Span]) -> Vec<String> {
        spans
            .iter()
            .map(|span| chars[span.start()..span.end()].iter().collect::<String>())
            .collect()
    }

    #[test]
    fn constructor_refuses_elements_the_predicates_do_not_judge() {
        let rejected = SequenceBody::try_new(
            ElementName::Item,
            PredicateName::Repeat,
            Some(KeyName::Number),
            SequenceParams::default(),
        );
        assert!(matches!(
            rejected,
            Err(SequenceError::ElementMismatch { .. })
        ));
        let rejected = SequenceBody::try_new(
            ElementName::Item,
            PredicateName::Skip,
            Some(KeyName::Level),
            SequenceParams::default(),
        );
        assert!(matches!(
            rejected,
            Err(SequenceError::ElementMismatch { .. })
        ));
        let rejected = SequenceBody::try_new(
            ElementName::Item,
            PredicateName::Mismatch,
            Some(KeyName::Marker),
            SequenceParams::default(),
        );
        assert!(matches!(
            rejected,
            Err(SequenceError::ElementMismatch { .. })
        ));
    }

    #[test]
    fn constructor_refuses_keys_the_predicates_do_not_read() {
        let rejected = SequenceBody::try_new(
            ElementName::Heading,
            PredicateName::Repeat,
            Some(KeyName::Level),
            SequenceParams::default(),
        );
        assert!(matches!(rejected, Err(SequenceError::KeyMismatch { .. })));
        let rejected = SequenceBody::try_new(
            ElementName::Toc,
            PredicateName::Mismatch,
            Some(KeyName::Leader),
            SequenceParams::default(),
        );
        assert!(matches!(rejected, Err(SequenceError::KeyOnMismatch)));
        let message = SequenceError::KeyOnMismatch.to_string();
        assert!(
            message.contains("mismatch"),
            "the message names the predicate: {message}"
        );
    }

    #[test]
    fn constructor_refuses_parameter_violations_and_keeps_the_legal_shape() {
        let rejected = SequenceBody::try_new(
            ElementName::Item,
            PredicateName::Count,
            Some(KeyName::Marker),
            SequenceParams {
                expected: None,
                ..SequenceParams::default()
            },
        );
        assert!(matches!(rejected, Err(SequenceError::CountNeedsExpected)));
        let rejected = SequenceBody::try_new(
            ElementName::Item,
            PredicateName::Dangling,
            Some(KeyName::Marker),
            SequenceParams {
                expected: Some(3),
                ..SequenceParams::default()
            },
        );
        assert!(matches!(rejected, Err(SequenceError::ExpectedStray)));
        let rejected = SequenceBody::try_new(
            ElementName::Item,
            PredicateName::Count,
            Some(KeyName::Marker),
            SequenceParams {
                expected: Some(0),
                ..SequenceParams::default()
            },
        );
        assert!(matches!(rejected, Err(SequenceError::ExpectedZero)));
        let kept = body(
            ElementName::Item,
            PredicateName::Count,
            Some(KeyName::Marker),
            Some(3),
        );
        assert_eq!(
            (kept.element(), kept.predicate()),
            (ElementName::Item, PredicateName::Count)
        );
        assert_eq!(
            (kept.key(), kept.expected()),
            (Some(KeyName::Marker), Some(3))
        );
    }

    #[test]
    fn sequence_projection_runs_gap_and_repeat_over_scanned_headings() {
        let raw = "2.1 布局\n2.3 职责\n2.5 保障\n2.5 附则\n2.4 附表\n";
        let chars: Vec<char> = raw.chars().collect();
        let doc = scanned(raw, &[]);
        let repeat = body(
            ElementName::Heading,
            PredicateName::Repeat,
            Some(KeyName::Number),
            None,
        );
        assert_eq!(
            bounds(&chars, &repeat.run(&chars, &doc)),
            vec!["2.5 附则"],
            "the later twin is reported once on its own row"
        );
        let gap = body(
            ElementName::Heading,
            PredicateName::Gap,
            Some(KeyName::Number),
            None,
        );
        assert_eq!(
            bounds(&chars, &gap.run(&chars, &doc)),
            vec!["2.1 布局"],
            "set semantics report the anchor whose missing successor never reappears; \
             the mixed tail defers to the regress face and the twin to the repeat face"
        );
        let regress = body(
            ElementName::Heading,
            PredicateName::Regress,
            Some(KeyName::Number),
            None,
        );
        assert_eq!(
            bounds(&chars, &regress.run(&chars, &doc)),
            vec!["2.5 保障", "2.5 附则"],
            "each anchor with a smaller same-parent tail later is reported once"
        );
    }

    #[test]
    fn sequence_runs_over_scanned_items_for_dangling_and_counts() {
        let raw = "1、甲\n一、丁\n2、乙\n";
        let chars: Vec<char> = raw.chars().collect();
        let doc = scanned(raw, &[]);
        let dangling = body(
            ElementName::Item,
            PredicateName::Dangling,
            Some(KeyName::Marker),
            None,
        );
        assert_eq!(
            bounds(&chars, &dangling.run(&chars, &doc)),
            vec!["一、丁"],
            "the lone han item sits between two digit items"
        );
        let count = body(
            ElementName::Item,
            PredicateName::Count,
            Some(KeyName::Marker),
            Some(2),
        );
        assert_eq!(
            bounds(&chars, &count.run(&chars, &doc)),
            vec!["1、甲", "一、丁", "2、乙"],
            "every run misses the declared length two"
        );
        let raw = "1、甲\n2、乙\n- 己\n- 庚\n- 辛\n";
        let chars: Vec<char> = raw.chars().collect();
        let doc = scanned(raw, &[]);
        let count = body(
            ElementName::Item,
            PredicateName::Count,
            Some(KeyName::Marker),
            Some(3),
        );
        assert_eq!(
            bounds(&chars, &count.run(&chars, &doc)),
            vec!["1、甲", "2、乙"],
            "the two-item digit run misses the declared length three"
        );
    }

    #[test]
    fn mismatch_judges_toc_entries_against_heading_title_suffixes() {
        let raw =
            "目次\n第一章 总则……3\n2.3 职责　　12\n3.2 附录内容……41\n正文\n第一章 总则\n2.3 职责\n";
        let chars: Vec<char> = raw.chars().collect();
        let doc = scanned(raw, &[]);
        let mismatch = body(ElementName::Toc, PredicateName::Mismatch, None, None);
        assert_eq!(
            bounds(&chars, &mismatch.run(&chars, &doc)),
            vec!["3.2 附录内容……41"],
            "the toc entry whose title no heading carries is reported"
        );
    }

    #[test]
    fn mismatch_judges_references_captions_and_sections_across_the_tables() {
        let raw = "图9 架构\n图5 附表\n如图9所示\n见第2章\n";
        let chars: Vec<char> = raw.chars().collect();
        let doc = scanned(raw, &[]);
        let refs = body(ElementName::Reference, PredicateName::Mismatch, None, None);
        assert_eq!(
            bounds(&chars, &refs.run(&chars, &doc)),
            vec!["见第2章"],
            "the section reference has no heading to answer it"
        );
        let captions = body(ElementName::Caption, PredicateName::Mismatch, None, None);
        assert_eq!(
            bounds(&chars, &captions.run(&chars, &doc)),
            vec!["图5 附表"],
            "the referenced caption stays silent, the stray one is reported"
        );
    }

    #[test]
    fn unnumbered_elements_stay_off_the_numbering_sequences() {
        let chars: Vec<char> = "第一章 总则\n2.1 布局\n".chars().collect();
        let doc = scanned("第一章 总则\n2.1 布局\n", &[(0, 6, 1)]);
        let repeat = body(
            ElementName::Heading,
            PredicateName::Repeat,
            Some(KeyName::Number),
            None,
        );
        assert!(
            repeat.run(&chars, &doc).is_empty(),
            "the chapter row numbers one and the dotted row numbers 2.1: no twins"
        );
        let skip = body(
            ElementName::Heading,
            PredicateName::Skip,
            Some(KeyName::Level),
            None,
        );
        assert!(
            skip.run(&chars, &doc).is_empty(),
            "only the marked row carries a level, so no pair is judged"
        );
    }
}

#[cfg(test)]
mod prop {
    use super::{
        CaptionKind, DocumentElements, ElementName, KeyName, PredicateName, RefObject,
        SequenceBody, SequenceParams, Span,
    };
    use crate::scan::document;
    use crate::scan::document::prop::document_text;
    use proptest::prelude::*;

    fn element() -> impl Strategy<Value = ElementName> {
        prop_oneof![
            Just(ElementName::Heading),
            Just(ElementName::Item),
            Just(ElementName::Caption),
            Just(ElementName::Toc),
            Just(ElementName::Reference),
        ]
    }

    fn carries_reference(caption: &crate::scan::document::Caption, number: &[u32]) -> bool {
        match number {
            [bare] => caption.number() == *bare || caption.chapter() == Some(*bare),
            [chapter, ..] => {
                caption.chapter() == Some(*chapter)
                    || crate::r#match::counterpart::caption_vector(caption) == number
            }
            _ => crate::r#match::counterpart::caption_vector(caption) == number,
        }
    }

    fn title_is_suffix(chars: &[char], outer: Span, inner: Span) -> bool {
        let inner_len = inner.end() - inner.start();
        inner_len > 0
            && outer.end() - outer.start() >= inner_len
            && chars[outer.end() - inner_len..outer.end()] == chars[inner.start()..inner.end()]
    }

    fn oracle_mismatch(chars: &[char], doc: &DocumentElements, element: ElementName) -> Vec<Span> {
        match element {
            ElementName::Toc => doc
                .toc_entries()
                .iter()
                .filter(|entry| !oracle_toc_covered(chars, doc, entry.title()))
                .map(|entry| entry.span())
                .collect(),
            ElementName::Reference => doc
                .references()
                .iter()
                .filter(|reference| !oracle_reference_covered(doc, reference))
                .map(|reference| reference.span())
                .collect(),
            ElementName::Caption => doc
                .captions()
                .iter()
                .filter(|caption| !oracle_caption_covered(doc, caption))
                .map(|caption| caption.span())
                .collect(),
            _ => Vec::new(),
        }
    }

    fn oracle_toc_covered(chars: &[char], doc: &DocumentElements, title: Span) -> bool {
        doc.headings()
            .iter()
            .any(|heading| title_is_suffix(chars, title, heading.title()))
    }

    fn oracle_reference_covered(
        doc: &DocumentElements,
        reference: &crate::scan::document::Reference,
    ) -> bool {
        match reference.object() {
            RefObject::Section => {
                let parent_len = reference.number().len().saturating_sub(1);
                doc.headings().iter().any(|heading| {
                    heading.span().start() >= reference.span().end()
                        && heading.number().len() == reference.number().len()
                        && heading
                            .number()
                            .starts_with(&reference.number()[..parent_len])
                })
            }
            object => doc.captions().iter().any(|caption| {
                let kind = match object {
                    RefObject::Figure => CaptionKind::Figure,
                    RefObject::Table => CaptionKind::Table,
                    _ => CaptionKind::Formula,
                };
                caption.kind() == kind && carries_reference(caption, reference.number())
            }),
        }
    }

    fn oracle_caption_covered(
        doc: &DocumentElements,
        caption: &crate::scan::document::Caption,
    ) -> bool {
        let identity = crate::r#match::counterpart::caption_vector(caption);
        let want = match caption.kind() {
            CaptionKind::Figure => RefObject::Figure,
            CaptionKind::Table => RefObject::Table,
            CaptionKind::Formula => RefObject::Formula,
        };
        doc.references()
            .iter()
            .any(|reference| reference.object() == want && reference.number() == identity)
    }

    proptest! {
        #[test]
        fn mismatch_reports_exactly_the_unmatched_elements_on_random_documents(
            raw in document_text(),
            element in element(),
        ) {
            let chars: Vec<char> = raw.chars().collect();
            let doc = document::scan_document(&chars, &[], &[])
                .unwrap_or_else(|error| panic!("scan must build on arbitrary documents: {error}"));
            let judged =
                SequenceBody::try_new(
                element,
                PredicateName::Mismatch,
                None,
                SequenceParams::default(),
            );
            let outcome = match judged {
                Ok(body) => body.run(&chars, &doc),
                Err(_) => Vec::new(),
            };
            prop_assert_eq!(
                outcome,
                oracle_mismatch(&chars, &doc, element),
                "the mismatch report equals the per-element counterpart check"
            );
        }

        #[test]
        fn repeat_reports_exactly_the_later_twins_on_random_documents(raw in document_text()) {
            let chars: Vec<char> = raw.chars().collect();
            let doc = document::scan_document(&chars, &[], &[])
                .unwrap_or_else(|error| panic!("scan must build on arbitrary documents: {error}"));
            let body = SequenceBody::try_new(
            ElementName::Heading,
            PredicateName::Repeat,
            Some(KeyName::Number),
            SequenceParams {
                expected: None,
                ..SequenceParams::default()
            },
        )
            .unwrap_or_else(|error| panic!("the heading repeat body must build: {error}"));
            let rows: Vec<Vec<u32>> = doc
                .headings()
                .iter()
                .filter(|row| !row.number().is_empty())
                .map(|row| row.number().to_vec())
                .collect();
            let slices: Vec<&[u32]> = rows.iter().map(|vector| vector.as_slice()).collect();
            let oracle: Vec<Span> = super::predicates::repeat_positions(&slices)
                .into_iter()
                .map(|index| {
                    let row = doc
                        .headings()
                        .iter()
                        .filter(|row| !row.number().is_empty())
                        .nth(index)
                        .unwrap_or_else(|| panic!("the projection keeps every numbered row"));
                    row.span()
                })
                .collect();
            prop_assert_eq!(
                body.run(&chars, &doc),
                oracle,
                "the scanned-heading repeat report equals the per-row twin check"
            );
        }
    }
}
