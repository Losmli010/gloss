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

#[derive(Debug, Clone)]
pub struct SequenceBody {
    element: ElementName,
    predicate: PredicateName,
    key: Option<KeyName>,
    expected: Option<u32>,
}

impl SequenceBody {
    pub fn try_new(
        element: ElementName,
        predicate: PredicateName,
        key: Option<KeyName>,
        expected: Option<u32>,
    ) -> Result<Self, SequenceError> {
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
        Ok(Self {
            element,
            predicate,
            key,
            expected,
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
            PredicateName::Skip => self.run_scalar(doc, predicates::skip_positions),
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

    fn run_count(&self, doc: &DocumentElements) -> Vec<Span> {
        let rows = scalar_rows(self.element, self.key.unwrap_or(KeyName::Marker), doc);
        let expected = self.expected.unwrap_or(1);
        predicates::count_positions(rows.values(), expected)
            .into_iter()
            .filter_map(|index| rows.spans().get(index).copied())
            .collect()
    }

    fn vector_rows(&self, doc: &DocumentElements) -> Vec<(Span, Vec<u32>)> {
        match self.element {
            ElementName::Heading => doc
                .headings()
                .iter()
                .filter(|row| !row.number().is_empty())
                .map(|row| (row.span(), row.number().to_vec()))
                .collect(),
            ElementName::Caption => doc
                .captions()
                .iter()
                .map(|row| (row.span(), super::counterpart::caption_vector(row)))
                .collect(),
            ElementName::Reference => doc
                .references()
                .iter()
                .map(|row| (row.span(), row.number().to_vec()))
                .collect(),
            _ => Vec::new(),
        }
    }

    fn mismatch_spans(&self, chars: &[char], doc: &DocumentElements) -> Vec<Span> {
        super::counterpart::mismatch_spans(self.element, chars, doc)
    }
}

fn numbered_shape(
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

fn level_shape(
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

fn run_shape(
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

fn counterpart_shape(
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
        }
    }
}

impl std::error::Error for SequenceError {}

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
        SequenceBody::try_new(element, predicate, key, expected)
            .unwrap_or_else(|error| panic!("fixture sequence body must build: {error}"))
    }

    fn bounds(chars: &[char], spans: &[Span]) -> Vec<String> {
        spans
            .iter()
            .map(|span| chars[span.start()..span.end()].iter().collect::<String>())
            .collect()
    }

    #[test]
    fn constructor_refuses_mismatched_elements_and_keys() {
        let rejected = SequenceBody::try_new(
            ElementName::Item,
            PredicateName::Repeat,
            Some(KeyName::Number),
            None,
        );
        assert!(matches!(
            rejected,
            Err(SequenceError::ElementMismatch { .. })
        ));
        let rejected = SequenceBody::try_new(
            ElementName::Heading,
            PredicateName::Repeat,
            Some(KeyName::Level),
            None,
        );
        assert!(matches!(rejected, Err(SequenceError::KeyMismatch { .. })));
        let rejected = SequenceBody::try_new(
            ElementName::Item,
            PredicateName::Skip,
            Some(KeyName::Level),
            None,
        );
        assert!(matches!(
            rejected,
            Err(SequenceError::ElementMismatch { .. })
        ));
        let rejected = SequenceBody::try_new(
            ElementName::Item,
            PredicateName::Mismatch,
            Some(KeyName::Marker),
            None,
        );
        assert!(matches!(
            rejected,
            Err(SequenceError::ElementMismatch { .. })
        ));
        let rejected = SequenceBody::try_new(
            ElementName::Toc,
            PredicateName::Mismatch,
            Some(KeyName::Leader),
            None,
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
            None,
        );
        assert!(matches!(rejected, Err(SequenceError::CountNeedsExpected)));
        let rejected = SequenceBody::try_new(
            ElementName::Item,
            PredicateName::Dangling,
            Some(KeyName::Marker),
            Some(3),
        );
        assert!(matches!(rejected, Err(SequenceError::ExpectedStray)));
        let rejected = SequenceBody::try_new(
            ElementName::Item,
            PredicateName::Count,
            Some(KeyName::Marker),
            Some(0),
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
            vec!["2.3 职责", "2.5 保障", "2.5 附则", "2.4 附表"],
            "every row that is not the immediate successor is reported"
        );
        let regress = body(
            ElementName::Heading,
            PredicateName::Regress,
            Some(KeyName::Number),
            None,
        );
        assert_eq!(
            bounds(&chars, &regress.run(&chars, &doc)),
            vec!["2.4 附表"],
            "the row after the twin regresses"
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
        SequenceBody, Span,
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
                .filter(|entry| {
                    !doc.headings()
                        .iter()
                        .any(|heading| title_is_suffix(chars, entry.title(), heading.title()))
                })
                .map(|entry| entry.span())
                .collect(),
            ElementName::Reference => doc
                .references()
                .iter()
                .filter(|reference| match reference.object() {
                    RefObject::Section => !doc
                        .headings()
                        .iter()
                        .any(|heading| heading.number() == reference.number()),
                    object => !doc.captions().iter().any(|caption| {
                        let kind = match object {
                            RefObject::Figure => CaptionKind::Figure,
                            RefObject::Table => CaptionKind::Table,
                            _ => CaptionKind::Formula,
                        };
                        caption.kind() == kind
                            && crate::r#match::counterpart::caption_vector(caption)
                                == reference.number()
                    }),
                })
                .map(|reference| reference.span())
                .collect(),
            ElementName::Caption => doc
                .captions()
                .iter()
                .filter(|caption| {
                    let identity = crate::r#match::counterpart::caption_vector(caption);
                    let want = match caption.kind() {
                        CaptionKind::Figure => RefObject::Figure,
                        CaptionKind::Table => RefObject::Table,
                        CaptionKind::Formula => RefObject::Formula,
                    };
                    !doc.references().iter().any(|reference| {
                        reference.object() == want && reference.number() == identity
                    })
                })
                .map(|caption| caption.span())
                .collect(),
            _ => Vec::new(),
        }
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
            let judged = SequenceBody::try_new(element, PredicateName::Mismatch, None, None);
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
                None,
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
