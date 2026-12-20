//! 文档要素扫描：整篇文档读成六张有序的要素表——标题、列举项、题注、目次
//! 项、引注（工作包 7.1）与文献条目（工作包 8.1），每行带字符区间与结构属
//! 性。入口收三样：适配器等长掩蔽后的全文、外部区域、标题层级与区间，标记
//! 语言本身不进引擎——标题层级来自适配器标记，编号向量、序次形式、点号形
//! 态从标题文字的行首编号模式解析；无标记文本按行首模式识别标题，认章体、
//! 多段点分阿拉伯与“数字加下脚点加空白”的单段三形（工作包 7.3 扩单段形：
//! 浅层标题的行首形态进标题面，题名带句读或顿号、紧排形态归列举项），编号
//! 标题的层级按段数折算，章体不折；汉字序数行归列举项（有意判定，见记录文
//! 件）。逐行分类一次走定：目次区、题注、模式标题、列举，行级表每行至多一
//! 行，天然有序互不相交；引注按字符扫取，遇外部区域整段跳过；行级识别全部
//! 落在要素识别子模块；文献条目随文献子模块解析——参考文献区的逐条拆项目。
//! 坐标是字符下标，与掩蔽后的全文逐位对齐；适配器标记与外部区域越界、乱序
//! 或重叠交回类型化错误，不静默截断、不静默排序。

mod bib;

pub use bib::{BibEntry, BibItem, BibItemName, BibKind};

mod elements;
mod ordinals;

use core::fmt;

use crate::core::span::Span;

use self::elements::{heading_row, is_toc_opener, line_covered};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeadingMark {
    span: Span,
    level: u32,
}

impl HeadingMark {
    pub fn new(span: Span, level: u32) -> Self {
        Self { span, level }
    }

    pub fn span(&self) -> Span {
        self.span
    }

    pub fn level(&self) -> u32 {
        self.level
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocumentElements {
    headings: Vec<Heading>,
    items: Vec<ListItem>,
    captions: Vec<Caption>,
    toc: Vec<TocEntry>,
    refs: Vec<Reference>,
    bib: Vec<BibEntry>,
}

impl DocumentElements {
    pub fn headings(&self) -> &[Heading] {
        &self.headings
    }

    pub fn items(&self) -> &[ListItem] {
        &self.items
    }

    pub fn captions(&self) -> &[Caption] {
        &self.captions
    }

    pub fn toc_entries(&self) -> &[TocEntry] {
        &self.toc
    }

    pub fn references(&self) -> &[Reference] {
        &self.refs
    }

    pub fn bib_entries(&self) -> &[BibEntry] {
        &self.bib
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    span: Span,
    level: Option<u32>,
    number: Vec<u32>,
    ordinal: OrdinalForm,
    dot_form: DotForm,
    spaced: bool,
    title: Span,
}

impl Heading {
    pub fn span(&self) -> Span {
        self.span
    }

    pub fn level(&self) -> Option<u32> {
        self.level
    }

    pub fn number(&self) -> &[u32] {
        &self.number
    }

    pub fn ordinal(&self) -> OrdinalForm {
        self.ordinal
    }

    pub fn dot_form(&self) -> DotForm {
        self.dot_form
    }

    pub fn spaced(&self) -> bool {
        self.spaced
    }

    pub fn title(&self) -> Span {
        self.title
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListItem {
    span: Span,
    marker: MarkerForm,
    indent: u32,
    final_punct: SentenceEnd,
}

impl ListItem {
    pub fn span(&self) -> Span {
        self.span
    }

    pub fn marker(&self) -> MarkerForm {
        self.marker
    }

    pub fn indent(&self) -> u32 {
        self.indent
    }

    pub fn final_punct(&self) -> SentenceEnd {
        self.final_punct
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caption {
    span: Span,
    kind: CaptionKind,
    number: u32,
    chapter: Option<u32>,
    line: u32,
    ending: CaptionEnd,
}

impl Caption {
    pub fn span(&self) -> Span {
        self.span
    }

    pub fn kind(&self) -> CaptionKind {
        self.kind
    }

    pub fn number(&self) -> u32 {
        self.number
    }

    pub fn chapter(&self) -> Option<u32> {
        self.chapter
    }

    pub fn line(&self) -> u32 {
        self.line
    }

    pub fn ending(&self) -> CaptionEnd {
        self.ending
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TocEntry {
    span: Span,
    title: Span,
    page: u32,
    leader: LeaderForm,
}

impl TocEntry {
    pub fn span(&self) -> Span {
        self.span
    }

    pub fn title(&self) -> Span {
        self.title
    }

    pub fn page(&self) -> u32 {
        self.page
    }

    pub fn leader(&self) -> LeaderForm {
        self.leader
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    span: Span,
    object: RefObject,
    number: Vec<u32>,
}

impl Reference {
    pub fn span(&self) -> Span {
        self.span
    }

    pub fn object(&self) -> RefObject {
        self.object
    }

    pub fn number(&self) -> &[u32] {
        &self.number
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrdinalForm {
    Arabic,
    Han,
    Paren,
    Chapter,
    Absent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DotForm {
    Dot,
    FullStop,
    Dunhao,
    CloseParen,
    Absent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerForm {
    Digit,
    Han,
    Paren,
    Bullet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SentenceEnd {
    Period,
    Exclaim,
    Question,
    Semicolon,
    Colon,
    Comma,
    Dunhao,
    Unmarked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptionKind {
    Figure,
    Table,
    Formula,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptionEnd {
    Colon,
    Space,
    Absent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaderForm {
    Dots,
    Blanks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefObject {
    Figure,
    Table,
    Formula,
    Section,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentScanError {
    HeadingOutOfBounds { span: Span, length: usize },
    HeadingLevelZero { span: Span },
    HeadingUnordered { previous: Span, next: Span },
    HeadingOverlapping { previous: Span, next: Span },
    ExternalOutOfBounds { span: Span, length: usize },
}

impl fmt::Display for DocumentScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HeadingOutOfBounds { span, length } => write!(
                f,
                "heading mark [{}, {}) is beyond the {}-character document",
                span.start(),
                span.end(),
                length
            ),
            Self::HeadingLevelZero { span } => write!(
                f,
                "heading mark [{}, {}) declares level 0; levels start at 1",
                span.start(),
                span.end()
            ),
            Self::HeadingUnordered { previous, next } => write!(
                f,
                "heading marks are unordered: [{}, {}) comes after [{}, {})",
                next.start(),
                next.end(),
                previous.start(),
                previous.end()
            ),
            Self::HeadingOverlapping { previous, next } => write!(
                f,
                "heading marks overlap: [{}, {}) and [{}, {})",
                previous.start(),
                previous.end(),
                next.start(),
                next.end()
            ),
            Self::ExternalOutOfBounds { span, length } => write!(
                f,
                "external region [{}, {}) is beyond the {}-character document",
                span.start(),
                span.end(),
                length
            ),
        }
    }
}

impl std::error::Error for DocumentScanError {}

pub fn scan_document(
    chars: &[char],
    external: &[Span],
    marks: &[HeadingMark],
) -> Result<DocumentElements, DocumentScanError> {
    validate_external(chars, external)?;
    validate_marks(chars, marks)?;
    let mut out = DocumentElements::default();
    for mark in marks {
        out.headings
            .push(heading_row(chars, mark.span(), mark.level()));
    }
    let lines = elements::line_spans(chars);
    let mut in_toc = false;
    for (index, line) in lines.iter().enumerate() {
        if line_covered(line, external, marks) {
            continue;
        }
        if is_toc_opener(chars, line.text) {
            in_toc = true;
            continue;
        }
        if in_toc {
            if line.text.is_empty() {
                continue;
            }
            match elements::parse_toc_entry(chars, line.text) {
                Some(row) => {
                    out.toc.push(row);
                    continue;
                }
                None => in_toc = false,
            }
        }
        if let Some(row) = elements::parse_caption(chars, line.text, index) {
            out.captions.push(row);
            continue;
        }
        if let Some(row) = ordinals::parse_pattern_heading(chars, line.text) {
            out.headings.push(row);
            continue;
        }
        if let Some(row) = elements::parse_item(chars, line) {
            out.items.push(row);
        }
    }
    out.refs = elements::scan_references(chars, external);
    out.bib = bib::scan(chars, external);
    out.headings
        .sort_by_key(|row| (row.span.start(), row.span.end()));
    Ok(out)
}

fn validate_external(chars: &[char], external: &[Span]) -> Result<(), DocumentScanError> {
    for span in external {
        if span.end() > chars.len() {
            return Err(DocumentScanError::ExternalOutOfBounds {
                span: *span,
                length: chars.len(),
            });
        }
    }
    Ok(())
}

fn validate_marks(chars: &[char], marks: &[HeadingMark]) -> Result<(), DocumentScanError> {
    let mut previous: Option<Span> = None;
    for mark in marks {
        let span = mark.span();
        if span.end() > chars.len() {
            return Err(DocumentScanError::HeadingOutOfBounds {
                span,
                length: chars.len(),
            });
        }
        if mark.level() == 0 {
            return Err(DocumentScanError::HeadingLevelZero { span });
        }
        if let Some(before) = previous {
            if span < before {
                return Err(DocumentScanError::HeadingUnordered {
                    previous: before,
                    next: span,
                });
            }
            if span.start() < before.end() {
                return Err(DocumentScanError::HeadingOverlapping {
                    previous: before,
                    next: span,
                });
            }
        }
        previous = Some(span);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(start: usize, end: usize) -> Span {
        Span::new(start, end).unwrap_or_else(|error| panic!("fixture span must be valid: {error}"))
    }

    fn mark_spans(marks: &[(usize, usize, u32)]) -> Vec<HeadingMark> {
        marks
            .iter()
            .map(|&(start, end, level)| HeadingMark::new(span(start, end), level))
            .collect()
    }

    fn scan(
        raw: &str,
        external: &[(usize, usize)],
        marks: &[(usize, usize, u32)],
    ) -> DocumentElements {
        let chars: Vec<char> = raw.chars().collect();
        let external: Vec<Span> = external
            .iter()
            .map(|&(start, end)| span(start, end))
            .collect();
        let marks = mark_spans(marks);
        scan_document(&chars, &external, &marks)
            .unwrap_or_else(|error| panic!("fixture scan must build: {error}"))
    }

    fn slice(raw: &str, bounds: Span) -> String {
        let chars: Vec<char> = raw.chars().collect();
        chars
            .get(bounds.start()..bounds.end())
            .unwrap_or_else(|| panic!("fixture slice must stay in bounds"))
            .iter()
            .collect()
    }

    #[test]
    fn marked_headings_carry_level_number_vector_and_forms() {
        let raw = "   1.2 概述\n   2.1 布局\n";
        let out = scan(raw, &[], &[(0, 9, 2), (10, 19, 2)]);
        assert_eq!(out.headings().len(), 2);
        let first = &out.headings()[0];
        assert_eq!(first.span(), span(0, 9));
        assert_eq!(first.level(), Some(2));
        assert_eq!(first.number(), &[1, 2]);
        assert_eq!(first.ordinal(), OrdinalForm::Arabic);
        assert_eq!(first.dot_form(), DotForm::Dot);
        assert!(
            first.spaced(),
            "the space between number and title reads back"
        );
        assert_eq!(first.title(), span(7, 9));
        assert_eq!(slice(raw, first.title()), "概述");
        assert_eq!(out.headings()[1].number(), &[2, 1]);
    }

    #[test]
    fn pattern_headings_detect_chapter_and_dotted_numbering_without_marks() {
        let raw = "第一章 总则\n2.3.1 职责\n正文一行\n";
        let out = scan(raw, &[], &[]);
        assert_eq!(out.headings().len(), 2);
        let chapter = &out.headings()[0];
        assert_eq!(chapter.span(), span(0, 6));
        assert_eq!(chapter.level(), None);
        assert_eq!(chapter.number(), &[1]);
        assert_eq!(chapter.ordinal(), OrdinalForm::Chapter);
        assert_eq!(chapter.dot_form(), DotForm::Absent);
        let dotted = &out.headings()[1];
        assert_eq!(dotted.number(), &[2, 3, 1]);
        assert_eq!(dotted.ordinal(), OrdinalForm::Arabic);
        assert_eq!(slice(raw, dotted.title()), "职责");
        assert_eq!(out.items().len(), 0, "plain body lines stay unclaimed");
    }

    #[test]
    fn list_items_read_marker_form_indent_and_final_punct() {
        let raw = "一、苹果；\n（2）梨子。\n1、橙子\n3. 草莓\n- 蓝莓\n　　4、柚子？\n";
        let out = scan(raw, &[], &[]);
        let markers: Vec<MarkerForm> = out.items().iter().map(|item| item.marker()).collect();
        assert_eq!(
            markers,
            vec![
                MarkerForm::Han,
                MarkerForm::Paren,
                MarkerForm::Digit,
                MarkerForm::Bullet,
                MarkerForm::Digit,
            ],
            "the dotted single-segment line is a heading under the 7.3 classification, \
             not a list item"
        );
        let heading = out
            .headings()
            .iter()
            .find(|row| slice(raw, row.span()) == "3. 草莓")
            .unwrap_or_else(|| panic!("the dotted single-segment line is a heading"));
        assert_eq!(heading.level(), Some(1));
        assert_eq!(heading.number(), &[3]);
        assert_eq!(out.items()[0].final_punct(), SentenceEnd::Semicolon);
        assert_eq!(out.items()[1].final_punct(), SentenceEnd::Period);
        assert_eq!(out.items()[2].final_punct(), SentenceEnd::Unmarked);
        assert_eq!(out.items()[3].final_punct(), SentenceEnd::Unmarked);
        assert_eq!(out.items()[4].final_punct(), SentenceEnd::Question);
        assert_eq!(
            out.items()[4].indent(),
            2,
            "fullwidth blanks count as indent"
        );
        assert_eq!(out.items()[0].indent(), 0);
    }

    #[test]
    fn captions_read_kind_chapter_prefix_ending_and_formula_tail() {
        let raw = "图2-1 系统架构\n表3：性能对比\n图5\n总量满足 x≤9（4-2）\n不是题注的正文\n";
        let out = scan(raw, &[], &[]);
        assert_eq!(out.captions().len(), 4);
        let figure = &out.captions()[0];
        assert_eq!(figure.kind(), CaptionKind::Figure);
        assert_eq!(figure.chapter(), Some(2));
        assert_eq!(figure.number(), 1);
        assert_eq!(figure.ending(), CaptionEnd::Space);
        assert_eq!(figure.line(), 0);
        let table = &out.captions()[1];
        assert_eq!(table.kind(), CaptionKind::Table);
        assert_eq!(table.ending(), CaptionEnd::Colon);
        assert_eq!(out.captions()[2].ending(), CaptionEnd::Absent);
        let formula = &out.captions()[3];
        assert_eq!(formula.kind(), CaptionKind::Formula);
        assert_eq!(formula.number(), 4);
        assert_eq!(formula.chapter(), Some(2));
        assert_eq!(formula.line(), 3);
    }

    #[test]
    fn toc_entries_open_at_the_region_marker_and_read_leader_and_page() {
        let raw = "目次\n第一章 总则……3\n2.3 职责　　12\n正文开始\n图1 附图\n";
        let out = scan(raw, &[], &[]);
        assert_eq!(out.toc_entries().len(), 2);
        let dotted = &out.toc_entries()[0];
        assert_eq!(dotted.page(), 3);
        assert_eq!(dotted.leader(), LeaderForm::Dots);
        assert_eq!(slice(raw, dotted.title()), "第一章 总则");
        let blanked = &out.toc_entries()[1];
        assert_eq!(blanked.page(), 12);
        assert_eq!(blanked.leader(), LeaderForm::Blanks);
        assert_eq!(
            out.captions().len(),
            1,
            "a caption after the region closes is no toc entry"
        );
        assert_eq!(out.captions()[0].line(), 4);
        assert_eq!(out.headings().len(), 0);
    }

    #[test]
    fn references_read_object_number_pairs_and_skip_opaque_regions() {
        let raw = "如图2-1所示\n详见表3\n按式（4-2）计算\n见第2章\n见2.3节\n码 `如图7` 内不报\n";
        let out = scan(raw, &[(35, 40)], &[]);
        assert_eq!(out.references().len(), 5);
        assert_eq!(out.references()[0].object(), RefObject::Figure);
        assert_eq!(out.references()[0].number(), &[2, 1]);
        assert_eq!(out.references()[1].object(), RefObject::Table);
        assert_eq!(out.references()[1].number(), &[3]);
        assert_eq!(out.references()[2].object(), RefObject::Formula);
        assert_eq!(out.references()[2].number(), &[4, 2]);
        assert_eq!(out.references()[3].object(), RefObject::Section);
        assert_eq!(out.references()[3].number(), &[2]);
        assert_eq!(out.references()[4].number(), &[2, 3]);
        let code = span(35, 40);
        assert!(
            out.references()
                .iter()
                .all(|row| !row.span().intersects(&code)),
            "references never sit inside opaque regions"
        );
    }

    #[test]
    fn external_regions_and_marks_suppress_line_classification() {
        let raw = "   2.1 布局\n一、未被标记\n掩蔽 3、行\n";
        let out = scan(raw, &[(17, 23)], &[(0, 9, 1)]);
        assert_eq!(out.headings().len(), 1);
        assert_eq!(out.headings()[0].number(), &[2, 1]);
        assert_eq!(
            out.items().len(),
            1,
            "the unmarked han line stays a list item"
        );
        assert!(
            out.references().is_empty(),
            "masked lines yield no references"
        );
        assert!(out.captions().is_empty());
    }

    #[test]
    fn unmarked_han_ordinal_lines_classify_as_list_items_not_headings() {
        let out = scan("一、总则\n", &[], &[]);
        assert_eq!(out.items().len(), 1);
        assert_eq!(out.items()[0].marker(), MarkerForm::Han);
        assert!(out.headings().is_empty());
    }

    #[test]
    fn malformed_marks_and_external_regions_are_rejected_with_typed_errors() {
        let rejected = |raw: &str, marks: &[(usize, usize, u32)], external: &[(usize, usize)]| {
            let chars: Vec<char> = raw.chars().collect();
            let external: Vec<Span> = external
                .iter()
                .map(|&(start, end)| span(start, end))
                .collect();
            scan_document(&chars, &external, &mark_spans(marks)).err()
        };
        let beyond = rejected("甲乙", &[(0, 3, 1)], &[]);
        assert!(matches!(
            beyond,
            Some(DocumentScanError::HeadingOutOfBounds { .. })
        ));
        let zero = rejected("甲", &[(0, 1, 0)], &[]);
        assert!(matches!(
            zero,
            Some(DocumentScanError::HeadingLevelZero { .. })
        ));
        let unordered = rejected("甲乙丙", &[(2, 3, 1), (0, 1, 1)], &[]);
        assert!(matches!(
            unordered,
            Some(DocumentScanError::HeadingUnordered { .. })
        ));
        let overlapping = rejected("甲乙丙", &[(0, 2, 1), (1, 3, 1)], &[]);
        assert!(matches!(
            overlapping,
            Some(DocumentScanError::HeadingOverlapping { .. })
        ));
        let external = rejected("甲乙", &[], &[(1, 4)]);
        assert!(matches!(
            external,
            Some(DocumentScanError::ExternalOutOfBounds { .. })
        ));
        let message = DocumentScanError::HeadingOutOfBounds {
            span: span(0, 3),
            length: 2,
        }
        .to_string();
        assert!(
            message.contains("beyond the 2-character document"),
            "the message names the bound: {message}"
        );
    }
}

#[cfg(test)]
pub(crate) mod prop {
    use super::HeadingMark;
    use super::Span;
    use super::scan_document;
    use proptest::prelude::*;

    pub(crate) fn document_text() -> impl Strategy<Value = String> {
        let token = prop_oneof![
            2 => Just("1.2 ".to_owned()),
            2 => Just("2.3.1 ".to_owned()),
            2 => Just("一、".to_owned()),
            2 => Just("（1）".to_owned()),
            2 => Just("3、".to_owned()),
            2 => Just("5. ".to_owned()),
            2 => Just("图2-1 ".to_owned()),
            2 => Just("表3：".to_owned()),
            2 => Just("如图2-1所示".to_owned()),
            2 => Just("见表3".to_owned()),
            2 => Just("见第2章".to_owned()),
            2 => Just("目次".to_owned()),
            2 => Just("总则……12".to_owned()),
            2 => Just("职责　　8".to_owned()),
            2 => Just("第一章 ".to_owned()),
            1 => Just("第2节 ".to_owned()),
            2 => Just("- ".to_owned()),
            4 => prop::char::range('一', '龥').prop_map(|ch| ch.to_string()),
            3 => prop::char::range('a', 'z').prop_map(|ch| ch.to_string()),
            2 => prop::char::range('0', '9').prop_map(|ch| ch.to_string()),
            2 => prop::char::range('。', '；').prop_map(|ch| ch.to_string()),
            2 => prop::char::range(' ', ' ').prop_map(|ch| ch.to_string()),
            1 => Just('　').prop_map(|ch| ch.to_string()),
            2 => Just("\n".to_owned()),
        ];
        prop::collection::vec(token, 0..40).prop_map(|tokens| tokens.join(""))
    }

    fn line_marks(raw: &str) -> Vec<HeadingMark> {
        let chars: Vec<char> = raw.chars().collect();
        let mut marks = Vec::new();
        let mut start = 0usize;
        let mut index = 0usize;
        for stop in 0..=chars.len() {
            if stop == chars.len() || chars.get(stop) == Some(&'\n') {
                if index.is_multiple_of(2)
                    && let Some(head) = chars
                        .get(start..stop)
                        .and_then(|line| line.iter().position(|ch| !ch.is_whitespace()))
                {
                    let begin = start + head;
                    let level = (index % 3) + 1;
                    marks.push(HeadingMark::new(
                        Span::new(begin, stop).unwrap_or_else(|error| {
                            panic!("line-bounded marks stay valid: {error}")
                        }),
                        level as u32,
                    ));
                }
                index += 1;
                start = stop + 1;
            }
        }
        marks
    }

    fn bounded_external(raw: &str, pieces: Vec<(usize, usize)>) -> Vec<Span> {
        let chars: Vec<char> = raw.chars().collect();
        let mut spans = Vec::new();
        let mut cursor = 0usize;
        for (gap, len) in pieces {
            cursor = (cursor + gap).min(chars.len());
            let end = (cursor + len).min(chars.len());
            if cursor < end {
                spans.push(
                    Span::new(cursor, end)
                        .unwrap_or_else(|error| panic!("bounded regions stay valid: {error}")),
                );
            }
            cursor = end;
        }
        spans
    }

    proptest! {
        #[test]
        fn document_element_tables_are_well_formed_on_arbitrary_documents(
            raw in document_text(),
            pieces in prop::collection::vec((1usize..8, 1usize..5), 0..4),
        ) {
            let chars: Vec<char> = raw.chars().collect();
            let external = bounded_external(&raw, pieces);
            let marks = line_marks(&raw);
            let outcome = scan_document(&chars, &external, &marks)
                .unwrap_or_else(|error| panic!("scan must build on arbitrary documents: {error}"));
            let repeat = scan_document(&chars, &external, &marks)
                .unwrap_or_else(|error| panic!("scan must build on arbitrary documents: {error}"));
            prop_assert_eq!(&outcome, &repeat, "scanning must be deterministic");
            let tables = vec![
                outcome.headings().iter().map(|row| row.span()).collect::<Vec<Span>>(),
                outcome.items().iter().map(|row| row.span()).collect::<Vec<Span>>(),
                outcome.captions().iter().map(|row| row.span()).collect::<Vec<Span>>(),
                outcome.toc_entries().iter().map(|row| row.span()).collect::<Vec<Span>>(),
                outcome.references().iter().map(|row| row.span()).collect::<Vec<Span>>(),
            ];
            for table in &tables {
                let mut previous: Option<Span> = None;
                for span in table {
                    prop_assert!(span.end() <= chars.len(), "rows must stay in bounds");
                    if let Some(before) = previous {
                        prop_assert!(before.end() <= span.start(), "each table must ascend disjointly");
                    }
                    previous = Some(*span);
                }
            }
            for mark in &marks {
                let count = outcome
                    .headings()
                    .iter()
                    .filter(|row| row.span() == mark.span())
                    .count();
                prop_assert_eq!(count, 1, "every adapter mark yields exactly one heading row");
            }
        }
    }
}
