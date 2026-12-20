//! 单条著录的项目拆分：条目编号、类型标识（真标识的字段边界判据）、标
//! 识之前的著者与题名（分隔点选取）、标识之后的日期路径年卷期页码版次与
//! 出版项。类型标识缺位按形态推断类型；字段坐标经空白修剪落在原文上；
//! 同名项目按置信度取高者，置信度以千分整数承载只为同名取舍，不外泄。
use crate::core::span::Span;

use super::fields;
use super::marker::{extend_standard_year, select_type_marker};
use super::marks::year_suffix_len;
use super::marks::{known_base, search_url, search_year, strip_span};
use super::publication::publication_segmentation;
use super::recognize::find_author_sep;
use super::{BibEntry, BibItem, BibItemName, BibKind, kind_from_base};

pub(super) type Conf = u32;

pub(super) const CONF_TYPE_MARKER: Conf = 980;
pub(super) const CONF_AUTHORS: Conf = 920;
pub(super) const CONF_TITLE_MARKED: Conf = 900;
pub(super) const CONF_TITLE_UNMARKED: Conf = 650;
pub(super) const CONF_TITLE_STANDARD: Conf = 850;
pub(super) const CONF_TITLE_PLAIN: Conf = 600;
pub(super) const CONF_TITLE_BARE: Conf = 450;
pub(super) const CONF_PUBLICATION_J: Conf = 860;
pub(super) const CONF_PUBLICATION: Conf = 840;
pub(super) const CONF_PLACE: Conf = 820;
pub(super) const CONF_URL: Conf = 960;
pub(super) const CONF_DATE: Conf = 900;
pub(super) const CONF_ISSUE_DATE: Conf = 880;
pub(super) const CONF_YEAR: Conf = 950;
pub(super) const CONF_FIELD: Conf = 900;
pub(super) const CONF_EDITION: Conf = 880;

pub(super) struct Builder<'a> {
    body: &'a [char],
    items: Vec<(BibItemName, usize, usize, Conf)>,
}

impl<'a> Builder<'a> {
    fn new(body: &'a [char]) -> Self {
        Self {
            body,
            items: Vec::new(),
        }
    }

    pub(super) fn add(&mut self, name: BibItemName, start: usize, end: usize, confidence: Conf) {
        let mut start = start;
        let mut end = end;
        while start < end && self.body.get(start).is_some_and(|c| c.is_whitespace()) {
            start += 1;
        }
        while end > start
            && self
                .body
                .get(end.wrapping_sub(1))
                .is_some_and(|c| c.is_whitespace())
        {
            end -= 1;
        }
        if end <= start {
            return;
        }
        if let Some(seen) = self
            .items
            .iter_mut()
            .find(|(seen_name, ..)| *seen_name == name)
        {
            if seen.3 >= confidence {
                return;
            }
            *seen = (name, start, end, confidence);
            return;
        }
        self.items.push((name, start, end, confidence));
    }

    pub(super) fn has(&self, name: BibItemName) -> bool {
        self.items.iter().any(|(seen_name, ..)| *seen_name == name)
    }

    fn finish(self, base: usize) -> Vec<BibItem> {
        let mut items: Vec<(BibItemName, usize, usize)> = self
            .items
            .into_iter()
            .map(|(name, start, end, _)| (name, start + base, end + base))
            .collect();
        items.sort_by_key(|(name, start, _)| (*start, python_name(*name)));
        items
            .into_iter()
            .filter_map(|(name, start, end)| {
                Span::new(start, end)
                    .ok()
                    .map(|span| BibItem { name, span })
            })
            .collect()
    }
}

fn python_name(name: BibItemName) -> &'static str {
    match name {
        BibItemName::Authors => "authors",
        BibItemName::Title => "title",
        BibItemName::TypeMarker => "type_marker",
        BibItemName::Publication => "publication",
        BibItemName::Place => "place",
        BibItemName::StandardNumber => "standard_number",
        BibItemName::PatentNumber => "patent_number",
        BibItemName::IssueDate => "issue_date",
        BibItemName::Year => "year",
        BibItemName::VolumeIssue => "volume_issue",
        BibItemName::Pages => "pages",
        BibItemName::Edition => "edition",
        BibItemName::Url => "url",
        BibItemName::AccessDate => "access_date",
        BibItemName::UpdateDate => "update_date",
    }
}

pub(super) fn parse_entry(chars: &[char], start: usize, end: usize) -> Option<BibEntry> {
    if start >= end {
        return None;
    }
    let body = chars.get(start..end).unwrap_or(&[]);
    let mut builder = Builder::new(body);
    let (marker, content_start) = super::marker::scan_entry_marker(body).map_or(
        (None, 0),
        |(marker_start, marker_end, content_start)| {
            (
                Span::new(start + marker_start, start + marker_end).ok(),
                content_start,
            )
        },
    );

    let selected = select_type_marker(body, content_start);
    let (kind, tail_start) = match &selected {
        Some((at, end, code)) => {
            builder.add(BibItemName::TypeMarker, *at, *end, CONF_TYPE_MARKER);
            let kind = known_base(code).map_or(BibKind::Unknown, kind_from_base);
            (kind, *end)
        }
        None => (infer_type(body, content_start), content_start),
    };
    let base = base_code(kind);
    let s_explicit = selected.is_some() && base == "S";

    let pre = PreFields {
        content_start,
        marker_pos: marker_pos_of(&selected, body),
        marked: selected.is_some(),
        base,
        s_explicit,
    };
    parse_pre_fields(body, &mut builder, &pre);
    let masked = parse_tail_fields(body, &mut builder, tail_start, kind);
    publication_segmentation(body, &mut builder, tail_start, &masked, base);

    let items = builder.finish(start);
    Some(BibEntry {
        span: Span::new(start, end).ok()?,
        marker,
        kind,
        items,
    })
}

fn marker_pos_of(selected: &Option<(usize, usize, String)>, body: &[char]) -> usize {
    selected.as_ref().map_or(body.len(), |(at, _, _)| *at)
}

struct PreFields<'a> {
    content_start: usize,
    marker_pos: usize,
    marked: bool,
    base: &'a str,
    s_explicit: bool,
}

fn parse_pre_fields(body: &[char], builder: &mut Builder, pre: &PreFields) {
    let content_start = pre.content_start;
    let marker_pos = pre.marker_pos;
    let view = body.get(content_start..marker_pos).unwrap_or(&[]);
    if let Some((sep_at, ambiguous)) = find_author_sep(view) {
        builder.add(
            BibItemName::Authors,
            content_start,
            content_start + sep_at,
            CONF_AUTHORS,
        );
        add_title(
            builder,
            content_start + sep_at + 1,
            marker_pos,
            pre.marked,
            ambiguous,
        );
    } else if !strip_span(view).is_empty() && pre.s_explicit {
        standard_pre_title(body, builder, content_start, marker_pos);
    } else if !strip_span(view).is_empty() {
        let conf = if pre.marked {
            CONF_TITLE_PLAIN
        } else {
            CONF_TITLE_BARE
        };
        builder.add(BibItemName::Title, content_start, marker_pos, conf);
    }
    if pre.marked
        && pre.base == "P"
        && let Some((at, end)) = fields::search_patent_no(body, content_start, marker_pos)
    {
        builder.add(BibItemName::PatentNumber, at, end, CONF_FIELD);
    }
    if pre.s_explicit
        && !builder.has(BibItemName::StandardNumber)
        && let Some((at, end)) = fields::search_standard_no(body, content_start, marker_pos)
    {
        let end = extend_standard_year(body, end, marker_pos);
        builder.add(BibItemName::StandardNumber, at, end, CONF_FIELD);
    }
}

fn add_title(builder: &mut Builder, from: usize, marker_pos: usize, marked: bool, ambiguous: bool) {
    let mut title_conf = if marked {
        CONF_TITLE_MARKED
    } else {
        CONF_TITLE_UNMARKED
    };
    if ambiguous {
        title_conf = title_conf.min(700);
    }
    builder.add(BibItemName::Title, from, marker_pos, title_conf);
}

fn parse_tail_fields(
    body: &[char],
    builder: &mut Builder,
    tail_start: usize,
    kind: BibKind,
) -> Vec<bool> {
    let mut masked = vec![false; body.len()];
    parse_dated_fields(body, builder, tail_start, kind, &mut masked);
    parse_numeric_fields(body, builder, tail_start, &mut masked);
    masked
}

fn parse_dated_fields(
    body: &[char],
    builder: &mut Builder,
    tail_start: usize,
    kind: BibKind,
    masked: &mut [bool],
) {
    if let Some((url_start, url_end)) = search_url(body, tail_start) {
        let mut value_end = url_end;
        while value_end > url_start
            && matches!(
                body.get(value_end.wrapping_sub(1)),
                Some('.' | ',' | ';' | ':' | '!' | '?' | '，' | '。' | '；' | '：') // langspec:allow 路径收尾符，体例记号
            )
        {
            value_end -= 1;
        }
        if value_end > url_start {
            builder.add(BibItemName::Url, url_start, value_end, CONF_URL);
            mask_span(masked, url_start, url_end);
        }
    }
    let dated = [
        (
            BibItemName::AccessDate,
            fields::search_bracket_date(body, tail_start),
        ),
        (
            BibItemName::UpdateDate,
            fields::search_paren_date(body, tail_start),
        ),
    ];
    for (name, span) in dated {
        if let Some((at, end)) = span
            && !overlaps(masked, at, end)
        {
            builder.add(name, at, end, CONF_DATE);
            mask_span(masked, at, end);
        }
    }
    if matches!(kind, BibKind::P | BibKind::R) {
        if let Some((at, end)) = fields::search_paren_date(body, tail_start) {
            builder.add(BibItemName::IssueDate, at, end, CONF_DATE);
        } else if let Some((at, end)) = fields::search_issue_date_bare(body, tail_start)
            && !overlaps(masked, at, end)
        {
            builder.add(BibItemName::IssueDate, at, end, CONF_ISSUE_DATE);
            mask_span(masked, at, end);
        }
    }
}

fn parse_numeric_fields(
    body: &[char],
    builder: &mut Builder,
    tail_start: usize,
    masked: &mut [bool],
) {
    if let Some((at, end)) = first_unmasked_year(body, tail_start, masked) {
        builder.add(BibItemName::Year, at, end, CONF_YEAR);
        mask_span(masked, at, end);
        let suffix = year_suffix_len(body, end);
        mask_span(masked, end, end + suffix);
    }
    let mut volume = fields::search_volume_pair(body, tail_start);
    if volume.is_none() || volume.is_some_and(|(at, end)| overlaps(masked, at, end)) {
        volume = fields::search_volume_cn(body, tail_start);
    }
    if volume.is_none() || volume.is_some_and(|(at, end)| overlaps(masked, at, end)) {
        volume = fields::search_issue_only(body, tail_start);
    }
    if let Some((at, end)) = volume
        && !overlaps(masked, at, end)
    {
        builder.add(BibItemName::VolumeIssue, at, end, CONF_FIELD);
        mask_span(masked, at, end);
    }
    let mut pages =
        fields::search_pages_tail(body, tail_start).map(|tail| (tail.field, tail.whole));
    if pages.is_none() || pages.is_some_and(|(field, _)| overlaps(masked, field.0, field.1)) {
        pages = fields::search_pages_any(body, tail_start).map(|span| (span, span));
    }
    if let Some((field, whole)) = pages
        && !overlaps(masked, whole.0, whole.1)
    {
        builder.add(BibItemName::Pages, field.0, field.1, CONF_FIELD);
        mask_span(masked, whole.0, whole.1);
    }
    if let Some((at, end)) = fields::search_edition(body, tail_start)
        && !overlaps(masked, at, end)
    {
        builder.add(BibItemName::Edition, at, end, CONF_EDITION);
        mask_span(masked, at, end);
    }
}

fn base_code(kind: BibKind) -> &'static str {
    match kind {
        BibKind::M => "M",
        BibKind::J => "J",
        BibKind::D => "D",
        BibKind::C => "C",
        BibKind::S => "S",
        BibKind::P => "P",
        BibKind::N => "N",
        BibKind::R => "R",
        BibKind::Eb => "EB",
        _ => "?",
    }
}

fn infer_type(body: &[char], content_start: usize) -> BibKind {
    let rest = body.get(content_start..).unwrap_or(&[]);
    if search_url(rest, 0).is_some() {
        return BibKind::Eb;
    }
    if fields::search_standard_no(rest, 0, rest.len()).is_some() {
        return BibKind::S;
    }
    const DEGREE_WORDS: &[&str] = &["学位", "硕士", "博士"]; // langspec:allow 学位词表，文献结构判据常量
    const ACADEMY_WORDS: &[&str] = &["大学", "学院", "研究院", "研究所"]; // langspec:allow 学位授予机构词表，文献结构判据常量
    if fields::contains_any_word(rest, DEGREE_WORDS)
        && fields::contains_any_word(rest, ACADEMY_WORDS)
    {
        return BibKind::D;
    }
    const PRESS_WORDS: &[&str] = &["出版社", "书局", "印书馆"]; // langspec:allow 出版机构词表，文献结构判据常量
    if fields::contains_any_word(rest, PRESS_WORDS) {
        return BibKind::M;
    }
    if fields::venue_year_plain(rest) || fields::contains_volume_form(rest) {
        return BibKind::J;
    }
    const JOURNAL_WORDS: &[&str] = &["学报", "期刊", "杂志"]; // langspec:allow 期刊词表，文献结构判据常量
    if fields::contains_any_word(rest, JOURNAL_WORDS) || fields::contains_chapter_volume(rest) {
        return BibKind::J;
    }
    BibKind::Unknown
}

fn standard_pre_title(
    body: &[char],
    builder: &mut Builder,
    content_start: usize,
    marker_pos: usize,
) {
    let pre = body.get(content_start..marker_pos).unwrap_or(&[]);
    let lead_ws = pre.iter().take_while(|c| c.is_whitespace()).count();
    let stripped = pre.get(lead_ws..).unwrap_or(&[]);
    if let Some((sn_rel_start, sn_rel_end)) =
        fields::search_standard_no(stripped, 0, stripped.len())
        && sn_rel_start == 0
    {
        let sn_start = content_start + lead_ws;
        let sn_end = extend_standard_year(body, content_start + lead_ws + sn_rel_end, marker_pos);
        builder.add(BibItemName::StandardNumber, sn_start, sn_end, CONF_FIELD);
        let mut title_at = sn_end;
        while title_at < marker_pos
            && matches!(
                body.get(title_at),
                Some(' ' | '\u{3000}' | '.' | '．' | '。' | ':' | '：') // langspec:allow 编号题名分隔，体例记号
            )
        {
            title_at += 1;
        }
        if title_at < marker_pos {
            builder.add(
                BibItemName::Title,
                title_at,
                marker_pos,
                CONF_TITLE_STANDARD,
            );
        }
        return;
    }
    builder.add(
        BibItemName::Title,
        content_start,
        marker_pos,
        CONF_TITLE_STANDARD,
    );
}

fn mask_span(masked: &mut [bool], start: usize, end: usize) {
    let start = start.min(masked.len());
    let end = end.min(masked.len());
    for cell in masked.get_mut(start..end).unwrap_or(&mut []).iter_mut() {
        *cell = true;
    }
}

fn overlaps(masked: &[bool], start: usize, end: usize) -> bool {
    let start = start.min(masked.len());
    let end = end.min(masked.len());
    end > start
        && masked
            .get(start..end)
            .unwrap_or(&[])
            .iter()
            .any(|cell| *cell)
}

fn first_unmasked_year(body: &[char], from: usize, masked: &[bool]) -> Option<(usize, usize)> {
    let mut cursor = from;
    while let Some((at, end)) = search_year(body, cursor) {
        if !overlaps(masked, at, end) {
            return Some((at, end));
        }
        cursor = at + 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_one(raw: &str) -> BibEntry {
        let chars: Vec<char> = raw.chars().collect();
        let entries = super::super::scan(&chars, &[]);
        assert_eq!(entries.len(), 1, "exactly one entry expected");
        let raw_items: Vec<char> = raw.chars().collect();
        let entry = &entries[0];
        for item in entry.items() {
            let _ = &raw_items[item.span().start()..item.span().end()];
        }
        entry.clone()
    }

    fn items(raw: &str, entry: &BibEntry) -> Vec<(BibItemName, String)> {
        let chars: Vec<char> = raw.chars().collect();
        entry
            .items()
            .iter()
            .map(|item| {
                (
                    item.name(),
                    chars[item.span().start()..item.span().end()]
                        .iter()
                        .collect(),
                )
            })
            .collect()
    }

    #[test]
    fn standard_entry_reads_number_then_title_without_author() {
        let raw = "参考文献\n[1] GB/T 3792—2021 信息与文献 资源描述[S].\n";
        let entry = parse_one(raw);
        assert_eq!(entry.kind(), BibKind::S);
        let named = items(raw, &entry);
        assert_eq!(
            named,
            vec![
                (BibItemName::StandardNumber, "GB/T 3792—2021".to_owned()),
                (BibItemName::Title, "信息与文献 资源描述".to_owned()),
                (BibItemName::TypeMarker, "[S]".to_owned()),
            ]
        );
    }

    #[test]
    fn patent_entry_carries_number_title_and_issue_date() {
        let raw = "参考文献\n[1] 张三. 一种检测方法: CN101234567[P]. 2024-05-01.\n";
        let entry = parse_one(raw);
        assert_eq!(entry.kind(), BibKind::P);
        let named = items(raw, &entry);
        assert!(named.contains(&(BibItemName::PatentNumber, "CN101234567".to_owned())));
        assert!(named.contains(&(BibItemName::IssueDate, "2024-05-01".to_owned())));
        assert!(named.contains(&(BibItemName::Title, "一种检测方法: CN101234567".to_owned())));
    }

    #[test]
    fn electronic_entry_carries_dates_and_url() {
        let raw = "参考文献\n[1] 张三. 电子文献题名[EB/OL]. (2024-01-01)[2025-05-01]. https://example.com/a.\n";
        let entry = parse_one(raw);
        assert_eq!(entry.kind(), BibKind::Eb);
        let named = items(raw, &entry);
        assert!(named.contains(&(BibItemName::UpdateDate, "(2024-01-01)".to_owned())));
        assert!(named.contains(&(BibItemName::AccessDate, "[2025-05-01]".to_owned())));
        assert!(named.contains(&(BibItemName::Url, "https://example.com/a".to_owned())));
    }

    #[test]
    fn anonymous_entry_degrades_to_whole_title_without_author_cut() {
        let raw = "参考文献\n[1] 红楼梦. 研究[J]. 红楼梦学刊, 1980.\n";
        let entry = parse_one(raw);
        let named = items(raw, &entry);
        assert!(named.contains(&(BibItemName::Title, "红楼梦. 研究".to_owned())));
        assert!(!named.iter().any(|(name, _)| *name == BibItemName::Authors));
    }
}
