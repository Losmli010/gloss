//! 要素序列匹配器：规则声明“要素、谓词、参数”，匹配层在要素表上按谓词取
//! 越界要素的区间。要素与谓词与键都是封闭词表：八种序列谓词在此落七种（断
//! 档、重复、回退、越级、悬空、对不上、计数不符），多数派归全文计票匹配器
//! （tally）；文献族两支随文献批次落位——缺项（missing）报条目缺声明的著
//! 录项目，出形（misform）报条目项目的字形出声明的拒绝面，都判在文献条目表
//! 上，缺项守卫（bib_guard）先行挡掉畸形条目。序列内六种的判据口径住谓词核
//! （predicates），本件做两件事：按要素与键把要素表投影成键值序列，与跨表
//! 核对——“对不上”按封闭配对查对应面：目次项对标题（标题文字为目次标题的
//! 后缀即对上）、引注对题注或标题（种类与编号向量都对上才算对上）、题注对
//! 引注（反方向查引）。构造期拒绝不相称的要素、谓词与键组合，运行期全函
//! 数：键缺位的要素不参与序列，键值的票面折算逐型固定。整篇作用面只判不
//! 改，产出区间交运行入口折成只报发现；本层不写日志、不读时钟、不取随机
//! 数、不做输入输出。

use serde::Deserialize;

use crate::core::span::Span;
use crate::scan::document::DocumentElements;

use super::bib_guard;
use super::key_rows::scalar_rows;
use super::predicates;
use super::sequence_shape::{
    SequenceError, bib_param_shape, ceiling_shape, counterpart_shape, kind_shape, level_shape,
    misform_shape, missing_shape, numbered_shape, run_shape, segment_shape,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ElementName {
    Heading,
    Item,
    Caption,
    Toc,
    Reference,
    Bib,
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
    Missing,
    Misform,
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
    #[serde(rename = "authors")]
    BibAuthors,
    #[serde(rename = "title")]
    BibTitle,
    #[serde(rename = "type_marker")]
    BibTypeMarker,
    #[serde(rename = "publication")]
    BibPublication,
    #[serde(rename = "place")]
    BibPlace,
    #[serde(rename = "standard_number")]
    BibStandardNumber,
    #[serde(rename = "patent_number")]
    BibPatentNumber,
    #[serde(rename = "issue_date")]
    BibIssueDate,
    #[serde(rename = "year")]
    BibYear,
    #[serde(rename = "volume_issue")]
    BibVolumeIssue,
    #[serde(rename = "pages")]
    BibPages,
    #[serde(rename = "edition")]
    BibEdition,
    #[serde(rename = "url")]
    BibUrl,
    #[serde(rename = "access_date")]
    BibAccessDate,
    #[serde(rename = "update_date")]
    BibUpdateDate,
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
    ref_type: Option<Vec<crate::scan::document::BibKind>>,
    reject: Option<Vec<char>>,
}

#[derive(Debug, Clone, Default)]
pub struct SequenceParams {
    pub expected: Option<u32>,
    pub of_kind: Option<KindFilter>,
    pub min_segments: Option<u32>,
    pub max_segments: Option<u32>,
    pub ceiling: Option<u32>,
    pub ref_type: Option<Vec<crate::scan::document::BibKind>>,
    pub reject: Option<Vec<char>>,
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
            ref_type,
            reject,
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
            PredicateName::Missing => missing_shape(element, key)?,
            PredicateName::Misform => misform_shape(element, key, reject.as_deref())?,
        }
        kind_shape(element, predicate, of_kind)?;
        segment_shape(predicate, min_segments, max_segments)?;
        ceiling_shape(element, predicate, key, ceiling)?;
        bib_param_shape(predicate, ref_type.is_some(), reject.is_some())?;
        if let Some(types) = &ref_type
            && types.contains(&crate::scan::document::BibKind::Unknown)
        {
            return Err(SequenceError::RefTypeUnknown);
        }
        Ok(Self {
            element,
            predicate,
            key,
            expected,
            of_kind,
            min_segments,
            max_segments,
            ceiling,
            ref_type,
            reject,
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

    pub fn ref_type(&self) -> Option<&[crate::scan::document::BibKind]> {
        self.ref_type.as_deref()
    }

    pub fn reject(&self) -> Option<&[char]> {
        self.reject.as_deref()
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
            PredicateName::Missing => self.bib_missing_spans(chars, doc),
            PredicateName::Misform => self.bib_misform_spans(chars, doc),
        }
    }

    fn bib_missing_spans(&self, chars: &[char], doc: &DocumentElements) -> Vec<Span> {
        let Some(key) = self.bib_key() else {
            return Vec::new();
        };
        bib_guard::admitted(chars, doc.bib_entries())
            .into_iter()
            .filter(|entry| {
                self.ref_type
                    .as_ref()
                    .is_none_or(|set| set.contains(&entry.kind()))
            })
            .filter(|entry| entry.item(key).is_none())
            .map(crate::scan::document::BibEntry::span)
            .collect()
    }

    fn bib_misform_spans(&self, chars: &[char], doc: &DocumentElements) -> Vec<Span> {
        let (Some(key), Some(reject)) = (self.bib_key(), self.reject.as_deref()) else {
            return Vec::new();
        };
        bib_guard::admitted(chars, doc.bib_entries())
            .into_iter()
            .filter_map(|entry| entry.item(key))
            .filter(|span| {
                chars
                    .get(span.start()..span.end())
                    .unwrap_or(&[])
                    .iter()
                    .any(|ch| reject.contains(ch))
            })
            .collect()
    }

    fn bib_key(&self) -> Option<crate::scan::document::BibItemName> {
        self.key.and_then(super::fields::bib_item_of)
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

    fn bib_body(predicate: PredicateName, key: KeyName, params: SequenceParams) -> SequenceBody {
        SequenceBody::try_new(ElementName::Bib, predicate, Some(key), params)
            .unwrap_or_else(|error| panic!("fixture bib body must build: {error}"))
    }

    fn bib_scanned(raw: &str) -> (Vec<char>, DocumentElements) {
        let chars: Vec<char> = raw.chars().collect();
        let doc = document::scan_document(&chars, &[], &[])
            .unwrap_or_else(|error| panic!("fixture scan must build: {error}"));
        (chars, doc)
    }

    #[test]
    fn constructor_anchors_missing_and_misform_on_bib_items() {
        let rejected = SequenceBody::try_new(
            ElementName::Heading,
            PredicateName::Missing,
            Some(KeyName::BibTypeMarker),
            SequenceParams::default(),
        );
        assert!(matches!(
            rejected,
            Err(SequenceError::ElementMismatch { .. })
        ));
        let rejected = SequenceBody::try_new(
            ElementName::Bib,
            PredicateName::Missing,
            Some(KeyName::Number),
            SequenceParams::default(),
        );
        assert!(matches!(rejected, Err(SequenceError::KeyMismatch { .. })));
        let rejected = SequenceBody::try_new(
            ElementName::Bib,
            PredicateName::Missing,
            None,
            SequenceParams::default(),
        );
        assert!(matches!(rejected, Err(SequenceError::BibKeyRequired)));
        let rejected = SequenceBody::try_new(
            ElementName::Bib,
            PredicateName::Misform,
            Some(KeyName::BibTypeMarker),
            SequenceParams::default(),
        );
        assert!(matches!(rejected, Err(SequenceError::RejectFaceRequired)));
        let rejected = SequenceBody::try_new(
            ElementName::Item,
            PredicateName::Count,
            Some(KeyName::Marker),
            SequenceParams {
                expected: Some(3),
                ref_type: Some(vec![crate::scan::document::BibKind::M]),
                ..SequenceParams::default()
            },
        );
        assert!(matches!(
            rejected,
            Err(SequenceError::RefTypeOnPredicate { .. })
        ));
        let message = SequenceError::BibKeyRequired.to_string();
        assert!(message.contains("must name the judged item"), "{message}");
    }

    #[test]
    fn missing_predicate_reports_bib_rows_lacking_the_declared_item() {
        let raw = "参考文献\n[1] 王力. 汉语史稿. 北京: 中华书局, 1980.\n[2] 李四. 论文[J]. 中国科学, 2020, 12(3): 45-56.\n";
        let (chars, doc) = bib_scanned(raw);
        let missing_marker = bib_body(
            PredicateName::Missing,
            KeyName::BibTypeMarker,
            SequenceParams {
                ref_type: Some(vec![
                    crate::scan::document::BibKind::M,
                    crate::scan::document::BibKind::J,
                    crate::scan::document::BibKind::D,
                    crate::scan::document::BibKind::C,
                    crate::scan::document::BibKind::P,
                    crate::scan::document::BibKind::N,
                    crate::scan::document::BibKind::R,
                    crate::scan::document::BibKind::A,
                    crate::scan::document::BibKind::Z,
                    crate::scan::document::BibKind::Eb,
                    crate::scan::document::BibKind::Db,
                    crate::scan::document::BibKind::Cp,
                    crate::scan::document::BibKind::Cm,
                    crate::scan::document::BibKind::Ds,
                    crate::scan::document::BibKind::G,
                    crate::scan::document::BibKind::Pp,
                ]),
                ..SequenceParams::default()
            },
        );
        let spans = missing_marker.run(&chars, &doc);
        assert_eq!(spans.len(), 1, "the marked journal row stays silent");
        let text: String = chars[spans[0].start()..spans[0].end()].iter().collect();
        assert!(
            text.starts_with("[1]"),
            "the unmarked monograph row is reported"
        );
        let missing_pages = bib_body(
            PredicateName::Missing,
            KeyName::BibPages,
            SequenceParams {
                ref_type: Some(vec![crate::scan::document::BibKind::J]),
                ..SequenceParams::default()
            },
        );
        assert!(
            missing_pages.run(&chars, &doc).is_empty(),
            "the journal row carries pages"
        );
    }

    #[test]
    fn misform_predicate_reports_bib_items_off_the_declared_face() {
        let raw = "参考文献\n[1] 王力. 汉语史稿［J］. 北京: 中华书局, 1980.\n[2] 李四. 论文[J]. 中国科学, 2020, 12(3): 45-56.\n";
        let (chars, doc) = bib_scanned(raw);
        let misform = bib_body(
            PredicateName::Misform,
            KeyName::BibTypeMarker,
            SequenceParams {
                reject: Some(vec!['［', '］', '／']),
                ..SequenceParams::default()
            },
        );
        let spans = misform.run(&chars, &doc);
        assert_eq!(spans.len(), 1, "the half-width marker stays silent");
        assert_eq!(
            chars[spans[0].start()..spans[0].end()]
                .iter()
                .collect::<String>(),
            "［J］",
            "the item span, not the entry span, is reported"
        );
        let separators = bib_body(
            PredicateName::Misform,
            KeyName::BibAuthors,
            SequenceParams {
                reject: Some(vec!['，', '、']),
                ..SequenceParams::default()
            },
        );
        assert!(
            separators.run(&chars, &doc).is_empty(),
            "half-width author separators stay silent"
        );
    }
}

#[cfg(test)]
mod prop {
    use super::{
        DocumentElements, ElementName, KeyName, PredicateName, SequenceBody, SequenceParams, Span,
    };
    use crate::scan::document::prop::document_text;
    use crate::scan::document::{self, CaptionKind, RefObject};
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
