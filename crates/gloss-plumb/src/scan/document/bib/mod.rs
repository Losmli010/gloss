//! 文献条目表：参考文献区的逐条解析——把一条著录拆成带区间的项目（工作
//! 包 8.1，设计 5.10）。区域定位取“参考文献”类标题的最后一处，缺标题
//! 回退文末连续编号条目；段内按编号、空行分段与悬挂缩进切条目，逐条拆
//! 著录项目。人名、机构名与出版地三判据逐段过差分，判据随 原引擎（plumb）判式逐
//! 字迁移，见记录文件；置信度与降级簿记不随解析器下沉，缺项守卫随著录
//! 项目匹配器（工作包 8.2）落位。坐标是字符下标，与掩蔽后的全文逐位对
//! 齐；区域外的代码片段不参与识别，行内代码保留在条目内。
mod boundary;
mod entry;
mod fields;
mod marker;
mod marks;
mod publication;
mod publish;
mod recognize;
mod section;
mod venue;

use crate::core::span::Span;

use self::section::{find_section, segment_blocks};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BibEntry {
    span: Span,
    marker: Option<Span>,
    kind: BibKind,
    items: Vec<BibItem>,
}

impl BibEntry {
    pub fn span(&self) -> Span {
        self.span
    }

    pub fn marker(&self) -> Option<Span> {
        self.marker
    }

    pub fn kind(&self) -> BibKind {
        self.kind
    }

    pub fn items(&self) -> &[BibItem] {
        &self.items
    }

    pub fn item(&self, name: BibItemName) -> Option<Span> {
        self.items
            .iter()
            .find(|row| row.name == name)
            .map(|row| row.span)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BibItem {
    name: BibItemName,
    span: Span,
}

impl BibItem {
    pub fn name(&self) -> BibItemName {
        self.name
    }

    pub fn span(&self) -> Span {
        self.span
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BibItemName {
    Authors,
    Title,
    TypeMarker,
    Publication,
    Place,
    StandardNumber,
    PatentNumber,
    IssueDate,
    Year,
    VolumeIssue,
    Pages,
    Edition,
    Url,
    AccessDate,
    UpdateDate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BibKind {
    M,
    J,
    D,
    C,
    S,
    P,
    N,
    R,
    A,
    Z,
    Eb,
    Db,
    Cp,
    Cm,
    Ds,
    G,
    Pp,
    Unknown,
}

pub(super) fn kind_from_base(base: &str) -> BibKind {
    match base {
        "M" => BibKind::M,
        "J" => BibKind::J,
        "D" => BibKind::D,
        "C" => BibKind::C,
        "S" => BibKind::S,
        "P" => BibKind::P,
        "N" => BibKind::N,
        "R" => BibKind::R,
        "A" => BibKind::A,
        "Z" => BibKind::Z,
        "EB" => BibKind::Eb,
        "DB" => BibKind::Db,
        "CP" => BibKind::Cp,
        "CM" => BibKind::Cm,
        "DS" => BibKind::Ds,
        "G" => BibKind::G,
        "PP" => BibKind::Pp,
        _ => BibKind::Unknown,
    }
}

pub(super) fn scan(chars: &[char], external: &[Span]) -> Vec<BibEntry> {
    let Some((section_start, section_end)) = find_section(chars, external) else {
        return Vec::new();
    };
    segment_blocks(chars, section_start, section_end, external)
        .into_iter()
        .filter_map(|(start, end)| entry::parse_entry(chars, start, end))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan_bib(raw: &str) -> Vec<BibEntry> {
        let chars: Vec<char> = raw.chars().collect();
        scan(&chars, &[])
    }

    fn chars_of(raw: &str) -> Vec<char> {
        raw.chars().collect()
    }

    fn item_spans(entry: &BibEntry, raw: &str) -> Vec<(BibItemName, String)> {
        let chars = chars_of(raw);
        entry
            .items
            .iter()
            .map(|item| {
                let text: String = chars[item.span.start()..item.span.end()].iter().collect();
                (item.name, text)
            })
            .collect()
    }

    #[test]
    fn monograph_entry_splits_into_items_with_spans() {
        let raw = "正文。\n\n参考文献\n[1] 王力. 汉语史稿[M]. 北京: 中华书局, 1980: 12-15.\n";
        let entries = scan_bib(raw);
        assert_eq!(entries.len(), 1);
        let entry = &entries[0];
        assert_eq!(entry.kind(), BibKind::M);
        assert!(entry.marker().is_some());
        let items = item_spans(entry, raw);
        assert_eq!(
            items,
            vec![
                (BibItemName::Authors, "王力".to_owned()),
                (BibItemName::Title, "汉语史稿".to_owned()),
                (BibItemName::TypeMarker, "[M]".to_owned()),
                (BibItemName::Place, "北京".to_owned()),
                (BibItemName::Publication, "中华书局".to_owned()),
                (BibItemName::Year, "1980".to_owned()),
                (BibItemName::Pages, "12-15".to_owned()),
            ]
        );
    }

    #[test]
    fn journal_entry_carries_volume_and_pages() {
        let raw = "参考文献\n[1] 李四. 论文题名[J]. 中国科学, 2020, 12(3): 45-56.\n";
        let entries = scan_bib(raw);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].kind(), BibKind::J);
        let items = item_spans(&entries[0], raw);
        assert_eq!(
            items,
            vec![
                (BibItemName::Authors, "李四".to_owned()),
                (BibItemName::Title, "论文题名".to_owned()),
                (BibItemName::TypeMarker, "[J]".to_owned()),
                (BibItemName::Publication, "中国科学".to_owned()),
                (BibItemName::Year, "2020".to_owned()),
                (BibItemName::VolumeIssue, "12(3)".to_owned()),
                (BibItemName::Pages, "45-56".to_owned()),
            ]
        );
    }

    #[test]
    fn prose_without_section_yields_no_entries() {
        let raw = "正文里提到[1] 王力. 汉语史稿[M]. 1980.但不是文后参考文献。\n";
        assert!(scan_bib(raw).is_empty());
    }

    #[test]
    fn entry_lookup_finds_item_by_name_only() {
        let raw = "参考文献\n[1] 赵六. 学位论文题名[D]. 北京: 北京大学, 2019.\n";
        let entry = &scan_bib(raw)[0];
        assert_eq!(entry.kind(), BibKind::D);
        assert_eq!(
            entry.item(BibItemName::Place).map(|span| span.start()),
            Some(24)
        );
        assert_eq!(entry.item(BibItemName::Pages), None);
    }
}
