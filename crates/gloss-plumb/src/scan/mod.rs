//! 结构层装配：区域表。扫描器产出内部区域——拉丁片段（词、缩写、短语、
//! 句、网址、路径、单位）、拉丁窄缝、引号与括号配对、范围记号，以及自有
//! 规范的三张保护区（单字母放行区、计量记号区、裸词登记区）——适配器送
//! 入外部区域（标记语言的行内代码、数学定界区、链接目标等引擎不必识别的结
//! 构），两类并入同一张区域表，按种类各自有序且互不相交；种类是封闭枚举，
//! 裁决层与规则层只面对这一张表。整篇文档场景另由文档要素扫描（document）
//! 把掩蔽后的全文读成五张有序要素表——标题、列举项、题注、目次项与引注，
//! 供匹配层的要素序列判定消费；表的构造逐种类校验：跨度升序、任意两条不
//! 裁决层与规则层只面对这一张表。表的构造逐种类校验：跨度升序、任意两条不
//! 相交、首尾相接合法，越出原文长度的外部区域拒收，校验不过交回类型化错误
//! 不静默排序。配对区域取各家族成对跨度的覆盖并集——嵌套并入外层、交叉并
//! 段——原始成对跨度仍由配对件逐家族交出；引号两家族并成一个种类，括号各
//! 家族并成另一个种类。范围记号以记号清单随区域表一并交出，供匹配层直接
//! 取用，不再重复扫描。

pub mod class;
pub mod code;
pub mod document;
pub mod latin;
pub mod pairing;
pub mod range;
pub mod zones;

use core::fmt;

use crate::core::span::{Span, SpanError};

use self::class::Sheets;
use self::latin::LatinKind;
use self::range::RangeToken;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RegionKind {
    Word,
    Abbr,
    Phrase,
    Sentence,
    Url,
    Path,
    Unit,
    LatinSpan,
    LatinBridge,
    LatinGap,
    QuoteAnnot,
    ParenAnnot,
    Range,
    External,
    SingleLetter,
    MeasureMark,
    BareTerm,
}

impl RegionKind {
    pub const COUNT: usize = 17;
    pub const ALL: [RegionKind; Self::COUNT] = [
        RegionKind::Word,
        RegionKind::Abbr,
        RegionKind::Phrase,
        RegionKind::Sentence,
        RegionKind::Url,
        RegionKind::Path,
        RegionKind::Unit,
        RegionKind::LatinSpan,
        RegionKind::LatinBridge,
        RegionKind::LatinGap,
        RegionKind::QuoteAnnot,
        RegionKind::ParenAnnot,
        RegionKind::Range,
        RegionKind::External,
        RegionKind::SingleLetter,
        RegionKind::MeasureMark,
        RegionKind::BareTerm,
    ];

    fn index(self) -> usize {
        match self {
            RegionKind::Word => 0,
            RegionKind::Abbr => 1,
            RegionKind::Phrase => 2,
            RegionKind::Sentence => 3,
            RegionKind::Url => 4,
            RegionKind::Path => 5,
            RegionKind::Unit => 6,
            RegionKind::LatinSpan => 7,
            RegionKind::LatinBridge => 8,
            RegionKind::LatinGap => 9,
            RegionKind::QuoteAnnot => 10,
            RegionKind::ParenAnnot => 11,
            RegionKind::Range => 12,
            RegionKind::External => 13,
            RegionKind::SingleLetter => 14,
            RegionKind::MeasureMark => 15,
            RegionKind::BareTerm => 16,
        }
    }
}

fn kind_of(kind: LatinKind) -> RegionKind {
    match kind {
        LatinKind::Word => RegionKind::Word,
        LatinKind::Abbr => RegionKind::Abbr,
        LatinKind::Phrase => RegionKind::Phrase,
        LatinKind::Sentence => RegionKind::Sentence,
        LatinKind::Url => RegionKind::Url,
        LatinKind::Path => RegionKind::Path,
        LatinKind::Unit => RegionKind::Unit,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionMap {
    entries: Vec<(RegionKind, Vec<Span>)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegionMapError {
    Unordered {
        kind: RegionKind,
        previous: Span,
        next: Span,
    },
    Overlap {
        kind: RegionKind,
        previous: Span,
        next: Span,
    },
    Duplicate {
        kind: RegionKind,
    },
}

impl fmt::Display for RegionMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unordered {
                kind,
                previous,
                next,
            } => write!(
                f,
                "region table for {kind:?} is unordered: [{}, {}) comes after [{}, {})",
                previous.start(),
                previous.end(),
                next.start(),
                next.end()
            ),
            Self::Overlap {
                kind,
                previous,
                next,
            } => write!(
                f,
                "region table for {kind:?} overlaps: [{}, {}) and [{}, {})",
                previous.start(),
                previous.end(),
                next.start(),
                next.end()
            ),
            Self::Duplicate { kind } => {
                write!(f, "region table carries {kind:?} more than once")
            }
        }
    }
}

impl std::error::Error for RegionMapError {}

impl RegionMap {
    pub fn try_new(
        entries: impl IntoIterator<Item = (RegionKind, Vec<Span>)>,
    ) -> Result<Self, RegionMapError> {
        let mut entries: Vec<(RegionKind, Vec<Span>)> = entries.into_iter().collect();
        entries.sort_by_key(|(kind, _)| kind.index());
        for window in entries.windows(2) {
            if let [first, second] = window
                && first.0 == second.0
            {
                return Err(RegionMapError::Duplicate { kind: first.0 });
            }
        }
        for (kind, table) in &entries {
            let mut previous: Option<&Span> = None;
            for span in table {
                if let Some(before) = previous {
                    if before > span {
                        return Err(RegionMapError::Unordered {
                            kind: *kind,
                            previous: *before,
                            next: *span,
                        });
                    }
                    if span.start() < before.end() {
                        return Err(RegionMapError::Overlap {
                            kind: *kind,
                            previous: *before,
                            next: *span,
                        });
                    }
                }
                previous = Some(span);
            }
        }
        Ok(Self { entries })
    }

    pub fn kinds(&self) -> impl Iterator<Item = RegionKind> + '_ {
        self.entries.iter().map(|(kind, _)| *kind)
    }

    pub fn table(&self, kind: RegionKind) -> &[Span] {
        const EMPTY: &[Span] = &[];
        self.entries
            .iter()
            .find(|(entry, _)| *entry == kind)
            .map(|(_, table)| table.as_slice())
            .unwrap_or(EMPTY)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Structure {
    regions: RegionMap,
    ranges: Vec<RangeToken>,
}

impl Structure {
    pub fn regions(&self) -> &RegionMap {
        &self.regions
    }

    pub fn ranges(&self) -> &[RangeToken] {
        &self.ranges
    }

    pub fn into_regions(self) -> RegionMap {
        self.regions
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StructureError {
    ExternalOutOfBounds { span: Span, length: usize },
    Coverage(SpanError),
    Regions(RegionMapError),
}

impl fmt::Display for StructureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ExternalOutOfBounds { span, length } => write!(
                f,
                "external region [{}, {}) is beyond the {}-character field",
                span.start(),
                span.end(),
                length
            ),
            Self::Coverage(error) => write!(f, "a scanned span failed to build: {error}"),
            Self::Regions(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for StructureError {}

pub fn structure(
    chars: &[char],
    sheets: &Sheets,
    external: &[Span],
) -> Result<Structure, StructureError> {
    let ranges = range::scan(chars).map_err(StructureError::Coverage)?;
    let regions = regions_of(chars, sheets, external, &ranges)?;
    Ok(Structure { regions, ranges })
}

fn regions_of(
    chars: &[char],
    sheets: &Sheets,
    external: &[Span],
    ranges: &[RangeToken],
) -> Result<RegionMap, StructureError> {
    for span in external {
        if span.end() > chars.len() {
            return Err(StructureError::ExternalOutOfBounds {
                span: *span,
                length: chars.len(),
            });
        }
    }
    let mut entries: Vec<(RegionKind, Vec<Span>)> = RegionKind::ALL
        .iter()
        .map(|kind| (*kind, Vec::new()))
        .collect();
    for item in latin::spans(chars, sheets).map_err(StructureError::Coverage)? {
        push_to(&mut entries, kind_of(item.kind()), item.span());
        push_to(
            &mut entries,
            if item.bridged() {
                RegionKind::LatinBridge
            } else {
                RegionKind::LatinSpan
            },
            item.span(),
        );
    }
    for span in latin::gaps(chars).map_err(StructureError::Coverage)? {
        push_to(&mut entries, RegionKind::LatinGap, span);
    }
    push_protected_zones(&mut entries, chars, sheets);
    for span in quote_annotations(chars, sheets, external)? {
        push_to(&mut entries, RegionKind::QuoteAnnot, span);
    }
    for span in paren_annotations(chars) {
        push_to(&mut entries, RegionKind::ParenAnnot, span);
    }
    for token in ranges {
        push_to(&mut entries, RegionKind::Range, token.span());
    }
    let mut opaque: Vec<Span> = code::spans(chars)
        .into_iter()
        .filter_map(|(start, end)| Span::new(start, end).ok())
        .collect();
    opaque.extend(external.iter().copied());
    for span in merge(opaque) {
        push_to(&mut entries, RegionKind::External, span);
    }
    RegionMap::try_new(entries).map_err(StructureError::Regions)
}

fn push_protected_zones(entries: &mut [(RegionKind, Vec<Span>)], chars: &[char], sheets: &Sheets) {
    for span in zones::single_letter_zones(chars) {
        push_to(entries, RegionKind::SingleLetter, span);
    }
    for span in zones::measure_marks(chars) {
        push_to(entries, RegionKind::MeasureMark, span);
    }
    for span in zones::bare_terms(chars, sheets) {
        push_to(entries, RegionKind::BareTerm, span);
    }
}

fn merge(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by_key(|span| (span.start(), span.end()));
    let mut kept: Vec<Span> = Vec::with_capacity(spans.len());
    for span in spans {
        match kept.last_mut() {
            Some(last) if span.start() <= last.end() => {
                if span.end() > last.end()
                    && let Ok(joined) = Span::new(last.start(), span.end())
                {
                    *last = joined;
                }
            }
            _ => kept.push(span),
        }
    }
    kept
}

fn push_to(entries: &mut [(RegionKind, Vec<Span>)], kind: RegionKind, span: Span) {
    if let Some((_, table)) = entries.iter_mut().find(|(entry, _)| *entry == kind) {
        table.push(span);
    }
}

fn is_han(ch: char) -> bool {
    ('\u{4E00}'..='\u{9FFF}').contains(&ch)
}

fn paren_annotations(chars: &[char]) -> Vec<Span> {
    let mut pairs = Vec::new();
    let mut at = 0usize;
    while at < chars.len() {
        if chars.get(at) == Some(&'（') // langspec:allow 注记括号检出的结构判据常量，与事实表括号对镜像互指
            && let Some(close) = matching_paren(chars, at)
            && let Ok(span) = Span::new(at, close + 1)
        {
            pairs.push(span);
            at = close + 1;
            continue;
        }
        at += 1;
    }
    merge(pairs)
}

fn matching_paren(chars: &[char], open: usize) -> Option<usize> {
    let mut depth = 1usize;
    for (offset, ch) in chars.iter().enumerate().skip(open + 1) {
        match ch {
            '（' => depth += 1, // langspec:allow 注记括号检出的结构判据常量，与事实表括号对镜像互指
            '）' => {
                depth -= 1;
                if depth == 0 {
                    return Some(offset);
                }
            }
            _ => {}
        }
    }
    None
}

fn quote_annotations(
    chars: &[char],
    sheets: &Sheets,
    external: &[Span],
) -> Result<Vec<Span>, StructureError> {
    let double = pairing::Family::double_quotes(sheets.curly());
    let mut skip: Vec<Span> = external.to_vec();
    skip.extend(zones::measure_marks(chars));
    let pairs = pairing::resolve(chars, &convention(&double, true, &skip, sheets))
        .map_err(StructureError::Coverage)?
        .into_pairs();
    let mut out = Vec::new();
    for span in pairs {
        let body = chars.get(span.start() + 1..span.end() - 1).unwrap_or(&[]);
        if body.iter().copied().any(is_han) || !body.contains(&' ') {
            continue;
        }
        let after = span.end() - 1 + 1;
        if chars.get(after) == Some(&'（') // langspec:allow 注记括号检出的结构判据常量，与事实表括号对镜像互指
            && let Some(close) = matching_paren(chars, after)
            && let Ok(region) = Span::new(span.start(), close + 1)
        {
            out.push(region);
        }
    }
    out.sort_by_key(|span| (span.start(), span.end()));
    Ok(out)
}

fn convention<'a>(
    family: &'a pairing::Family,
    skip_english: bool,
    external: &'a [Span],
    sheets: &'a Sheets,
) -> pairing::Convention<'a> {
    pairing::Convention {
        family,
        skip_english,
        skip: external,
        sheets,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::span::Span as TestSpan;

    fn chars_of(raw: &str) -> Vec<char> {
        raw.chars().collect()
    }

    fn span(start: usize, end: usize) -> TestSpan {
        TestSpan::new(start, end)
            .unwrap_or_else(|error| panic!("fixture span must be valid: {error}"))
    }

    fn tables_of(raw: &str, external: &[TestSpan]) -> RegionMap {
        let sheets = Sheets::minimal();
        structure(&chars_of(raw), &sheets, external)
            .unwrap_or_else(|error| panic!("fixture structure must build: {error}"))
            .into_regions()
    }

    #[test]
    fn region_map_validates_per_kind_order_and_disjointness() {
        let unordered = vec![(RegionKind::Word, vec![span(5, 8), span(1, 3)])];
        assert_eq!(
            RegionMap::try_new(unordered),
            Err(RegionMapError::Unordered {
                kind: RegionKind::Word,
                previous: span(5, 8),
                next: span(1, 3),
            })
        );
        let overlapping = vec![(RegionKind::Url, vec![span(1, 5), span(4, 8)])];
        assert!(matches!(
            RegionMap::try_new(overlapping),
            Err(RegionMapError::Overlap { .. })
        ));
        let touching = vec![(RegionKind::Range, vec![span(1, 3), span(3, 5)])];
        assert!(
            RegionMap::try_new(touching).is_ok(),
            "touching spans stay legal"
        );
        assert!(
            RegionMap::try_new(Vec::new()).is_ok(),
            "an empty map is a map"
        );
    }

    #[test]
    fn region_map_rejects_duplicate_kinds_instead_of_silently_keeping_one() {
        let duplicated = vec![
            (RegionKind::Word, vec![span(1, 3)]),
            (RegionKind::Url, vec![span(4, 6)]),
            (RegionKind::Word, vec![span(8, 9)]),
        ];
        assert_eq!(
            RegionMap::try_new(duplicated),
            Err(RegionMapError::Duplicate {
                kind: RegionKind::Word,
            })
        );
        assert!(
            RegionMapError::Duplicate {
                kind: RegionKind::Word
            }
            .to_string()
            .contains("more than once")
        );
    }

    #[test]
    fn region_map_reads_back_tables_by_kind() {
        let entries = vec![
            (RegionKind::Word, vec![span(1, 3)]),
            (RegionKind::External, vec![span(4, 6)]),
        ];
        let map = RegionMap::try_new(entries)
            .unwrap_or_else(|error| panic!("fixture map must be valid: {error}"));
        assert_eq!(map.table(RegionKind::Word), &[span(1, 3)]);
        assert_eq!(map.table(RegionKind::External), &[span(4, 6)]);
        assert_eq!(map.table(RegionKind::Range), &[]);
        assert_eq!(
            map.kinds().collect::<Vec<_>>(),
            vec![RegionKind::Word, RegionKind::External]
        );
    }

    #[test]
    fn structure_merges_scanned_and_external_regions_by_kind() {
        let map = tables_of("他说 OK，见图2-1 的 https://a.com 好", &[]);
        assert_eq!(map.table(RegionKind::Word), &[]);
        assert_eq!(map.table(RegionKind::Abbr), &[span(3, 5)]);
        assert_eq!(
            map.table(RegionKind::LatinSpan),
            &[span(3, 5), span(14, 27)]
        );
        assert_eq!(map.table(RegionKind::Range), &[span(8, 11)]);
        assert_eq!(map.table(RegionKind::Url), &[span(14, 27)]);
        assert_eq!(map.table(RegionKind::External), &[]);
    }

    #[test]
    fn structure_carries_external_regions_and_rejects_bad_ones() {
        let map = tables_of("他说 OK", &[span(0, 2)]);
        assert_eq!(map.table(RegionKind::External), &[span(0, 2)]);
        let sheets = Sheets::minimal();
        assert!(matches!(
            structure(&chars_of("他说"), &sheets, &[span(1, 9)]),
            Err(StructureError::ExternalOutOfBounds { .. })
        ));
        let merged = tables_of("他说 ok 好", &[span(1, 3), span(2, 5)]);
        assert_eq!(
            merged.table(RegionKind::External),
            &[span(1, 5)],
            "overlapping declared regions merge into one table entry"
        );
    }

    #[test]
    fn every_paired_paren_claims_the_annot_kind_and_nested_pairs_merge() {
        let map = tables_of("试用（draft v2）稿与（中文 draft）档", &[]);
        assert_eq!(
            map.table(RegionKind::ParenAnnot),
            &[span(2, 12), span(14, 24)],
            "each balanced pair claims the region, han bodies included"
        );
        let map = tables_of("资源面（系统（macOS）的图标随包走），构建。", &[]);
        assert_eq!(
            map.table(RegionKind::ParenAnnot),
            &[span(3, 20)],
            "nested pairs merge into one maximal span"
        );
    }

    #[test]
    fn translated_english_quotes_enter_the_annot_kind_untranslated_yield() {
        let sheets = Sheets::minimal();
        let map = structure(&chars_of("读“deep learning”一词"), &sheets, &[])
            .unwrap_or_else(|error| panic!("fixture structure must build: {error}"));
        assert_eq!(
            map.regions().table(RegionKind::QuoteAnnot),
            &[],
            "an untranslated quote pair is no annotation region"
        );
        let map = structure(&chars_of("读“deep learning”（深度学习）一词"), &sheets, &[])
            .unwrap_or_else(|error| panic!("fixture structure must build: {error}"));
        assert_eq!(
            map.regions().table(RegionKind::QuoteAnnot),
            &[span(1, 22)],
            "the quote pair plus its trailing gloss claims one region"
        );
    }

    #[test]
    fn structure_reads_range_tokens_alongside_the_region_table() {
        let sheets = Sheets::minimal();
        let outcome = structure(&chars_of("工期3-5个 ok"), &sheets, &[])
            .unwrap_or_else(|error| panic!("fixture structure must build: {error}"));
        assert_eq!(outcome.ranges().len(), 1);
        assert_eq!(outcome.ranges()[0].kind(), range::RangeKind::NumericRange);
        assert_eq!(outcome.ranges()[0].span(), span(2, 5));
        assert_eq!(outcome.regions().table(RegionKind::Range), &[span(2, 5)]);
    }

    #[test]
    fn structure_errors_are_typed_and_readable() {
        let error = StructureError::ExternalOutOfBounds {
            span: span(1, 9),
            length: 2,
        };
        assert!(error.to_string().contains("beyond"));
        let error = StructureError::Regions(RegionMapError::Overlap {
            kind: RegionKind::Word,
            previous: span(1, 5),
            next: span(4, 8),
        });
        assert!(error.to_string().contains("Word"));
        let error = StructureError::Coverage(SpanError::Reversed { start: 5, end: 3 });
        assert!(error.to_string().contains("failed to build"));
    }
}

#[cfg(test)]
pub(crate) mod prop {
    use super::RegionKind;
    use super::Sheets;
    use super::Span;
    use super::structure;
    use proptest::prelude::*;

    pub(crate) fn scattered_text() -> impl Strategy<Value = String> {
        let token = prop_oneof![
            8 => prop::char::range('a', 'z').prop_map(|ch| ch.to_string()),
            3 => prop::char::range('A', 'Z').prop_map(|ch| ch.to_string()),
            3 => prop::char::range('0', '9').prop_map(|ch| ch.to_string()),
            4 => prop::char::range('一', '龥').prop_map(|ch| ch.to_string()),
            2 => prop::char::range('！', '？').prop_map(|ch| ch.to_string()),
            2 => prop::char::range('０', '９').prop_map(|ch| ch.to_string()),
            1 => Just('％').prop_map(|ch| ch.to_string()),
            1 => Just('"').prop_map(|ch| ch.to_string()),
            1 => Just('\'').prop_map(|ch| ch.to_string()),
            1 => prop::char::range('‘', '’').prop_map(|ch| ch.to_string()),
            1 => prop::char::range('“', '”').prop_map(|ch| ch.to_string()),
            1 => prop::char::range('（', '）').prop_map(|ch| ch.to_string()),
            2 => prop::char::range('-', '.').prop_map(|ch| ch.to_string()),
            1 => prop::char::range('/', '/').prop_map(|ch| ch.to_string()),
            1 => prop::char::range(':', ':').prop_map(|ch| ch.to_string()),
            1 => prop::char::range('%', '%').prop_map(|ch| ch.to_string()),
            3 => prop::char::range(' ', ' ').prop_map(|ch| ch.to_string()),
            1 => prop::char::range('\t', '\t').prop_map(|ch| ch.to_string()),
            1 => prop::char::range('\n', '\n').prop_map(|ch| ch.to_string()),
            1 => Just('－').prop_map(|ch| ch.to_string()),
            1 => Just('—').prop_map(|ch| ch.to_string()),
            2 => Just("http://a.com".to_string()),
            2 => Just("www.example.com".to_string()),
            2 => Just("C:\\x\\y".to_string()),
            2 => Just("./bin/run".to_string()),
            2 => Just("kg".to_string()),
            1 => Just("GB".to_string()),
            1 => Just("U.S.".to_string()),
            1 => Just("GB/T".to_string()),
            1 => Just("第".to_string()),
            1 => Just("庭".to_string()),
            1 => Just("图".to_string()),
            1 => Just("3-5".to_string()),
            1 => Just("2010-2020".to_string()),
            1 => Just("9:00".to_string()),
        ];
        prop::collection::vec(token, 0..40).prop_map(|tokens| tokens.join(""))
    }

    fn external_regions(text: &[char], pieces: Vec<(usize, usize)>) -> Vec<Span> {
        let mut spans = Vec::new();
        let mut cursor = 0usize;
        for (gap, len) in pieces {
            cursor += gap;
            let start = cursor.min(text.len());
            let end = (cursor + len).min(text.len());
            cursor += len;
            if start < end {
                spans.push(Span::new(start, end).unwrap_or_else(|error| {
                    panic!("bounded fixture external regions stay valid: {error}")
                }));
            }
        }
        spans.sort_by_key(|span| (span.start(), span.end()));
        let mut merged: Vec<Span> = Vec::new();
        for span in spans {
            if let Some(last) = merged.last()
                && span.start() < last.end()
            {
                continue;
            }
            merged.push(span);
        }
        merged
    }

    proptest! {
        #[test]
        fn regions_are_well_formed_for_every_kind_on_arbitrary_text(
            raw in scattered_text(),
            pieces in prop::collection::vec((0usize..12, 1usize..6), 0..4),
        ) {
            let chars = raw.chars().collect::<Vec<_>>();
            let external = external_regions(&chars, pieces);
            let sheets = Sheets::minimal();
            let outcome = structure(&chars, &sheets, &external)
                .unwrap_or_else(|error| {
                    panic!("structure must build on arbitrary text: {error}")
                });
            let repeat = structure(&chars, &sheets, &external)
                .unwrap_or_else(|error| {
                    panic!("structure must build on arbitrary text: {error}")
                });
            prop_assert_eq!(&outcome, &repeat, "scanning must be deterministic");
            for kind in RegionKind::ALL {
                let table = outcome.regions().table(kind);
                let mut previous: Option<Span> = None;
                for span in table {
                    prop_assert!(span.end() <= chars.len(), "span must stay in bounds");
                    if let Some(before) = previous {
                        prop_assert!(before < *span, "{kind:?} table must ascend");
                        prop_assert!(
                            before.end() <= span.start(),
                            "{kind:?} table must not overlap"
                        );
                    }
                    previous = Some(*span);
                }
            }
            for token in outcome.ranges() {
                prop_assert!(
                    token.span().end() <= chars.len(),
                    "range tokens must stay in bounds"
                );
            }
        }
    }
}
