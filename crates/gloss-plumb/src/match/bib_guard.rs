//! 文献缺项守卫：畸形条目不报缺项的准入面（工作包 8.2）。著录项目匹配器与
//! 文献谓词共用同一道守卫，判据是原引擎（plumb）降级簿记的结构等价——降级
//! 与置信度簿记不随解析器下沉（工作包 8.1 的既定切分），这里按条目事实复算
//! 同一批降级原因：类型不可判（归一类型落在未知）、编号跳变（条目编号相对
//! 前一编号不连续）、无核心著录项目（著者、题名、出版物名、出版年、路径全
//! 缺）、著录错位（类型标识紧贴条目编号、出版年落在标识之前、题名位承载出
//! 版项对、短题名条目的出版地夹句点、著者位是年份、题名位是年份）。判据逐
//! 字迁移自原式，区间事实取自文献条目表，字符判读只读条目区间内原文；全函
//! 数、零输入输出、零浮点。原式的整条置信度折算不在此列——置信度是字段切
//! 分启发式的自估，结构层不养浮点模型，余量由差分对拍守着（见记录文件）。

use crate::core::span::Span;
use crate::scan::document::{BibEntry, BibItemName, BibKind};

const CORE_ITEMS: [BibItemName; 5] = [
    BibItemName::Authors,
    BibItemName::Title,
    BibItemName::Publication,
    BibItemName::Year,
    BibItemName::Url,
];

const INSTITUTION_SUFFIXES: &[&str] = &[
    "出版社", // langspec:allow 出版项后缀，文献结构判据记号
    "书局",   // langspec:allow 出版项后缀，文献结构判据记号
    "印书馆", // langspec:allow 出版项后缀，文献结构判据记号
    "大学",   // langspec:allow 出版项后缀，文献结构判据记号
    "学院",   // langspec:allow 出版项后缀，文献结构判据记号
    "研究院", // langspec:allow 出版项后缀，文献结构判据记号
    "研究所", // langspec:allow 出版项后缀，文献结构判据记号
    "公司",   // langspec:allow 出版项后缀，文献结构判据记号
];

pub(crate) fn admitted<'a>(chars: &[char], entries: &'a [BibEntry]) -> Vec<&'a BibEntry> {
    let gaps = numbering_gap_positions(chars, entries);
    entries
        .iter()
        .enumerate()
        .filter(|(position, entry)| admits(chars, &gaps, *position, entry))
        .map(|(_, entry)| entry)
        .collect()
}

fn admits(chars: &[char], gaps: &[bool], position: usize, entry: &BibEntry) -> bool {
    if entry.kind() == BibKind::Unknown {
        return false;
    }
    if gaps.get(position).copied().unwrap_or(false) {
        return false;
    }
    if !entry
        .items()
        .iter()
        .any(|item| CORE_ITEMS.contains(&item.name()))
    {
        return false;
    }
    if thin_inferred_structure(entry) {
        return false;
    }
    !field_order_suspected(chars, entry)
}

fn thin_inferred_structure(entry: &BibEntry) -> bool {
    if entry.item(BibItemName::TypeMarker).is_some() {
        return false;
    }
    let present = |name: BibItemName| entry.item(name).is_some();
    let trio = present(BibItemName::Title) as u32
        + present(BibItemName::Publication) as u32
        + present(BibItemName::Year) as u32;
    if entry.item(BibItemName::Authors).is_some() {
        return trio < 2;
    }
    match entry.kind() {
        BibKind::M | BibKind::J => true,
        BibKind::D | BibKind::Eb => trio < 3,
        _ => false,
    }
}

fn numbering_gap_positions(chars: &[char], entries: &[BibEntry]) -> Vec<bool> {
    let mut flags = vec![false; entries.len()];
    let mut previous: Option<u64> = None;
    for (flag, (_, entry)) in flags.iter_mut().zip(entries.iter().enumerate()) {
        let number = marker_number(chars, entry);
        if let (Some(previous), Some(number)) = (previous, number) {
            *flag = number != previous + 1;
        }
        if number.is_some() {
            previous = number;
        }
    }
    flags
}

fn marker_number(chars: &[char], entry: &BibEntry) -> Option<u64> {
    let marker = entry.marker()?;
    let mut digits: Vec<char> = Vec::new();
    for ch in chars.get(marker.start()..marker.end())?.iter() {
        if ch.is_ascii_digit() {
            digits.push(*ch);
        } else if !digits.is_empty() {
            break;
        }
    }
    if digits.is_empty() || digits.len() > 18 {
        return None;
    }
    digits.iter().try_fold(0u64, |acc, ch| {
        acc.checked_mul(10)
            .and_then(|shifted| shifted.checked_add(u64::from(ch.to_digit(10)?)))
    })
}

fn field_order_suspected(chars: &[char], entry: &BibEntry) -> bool {
    if marker_glued(chars, entry) || year_before_marker(chars, entry) {
        return true;
    }
    title_slot_misordered(chars, entry) || year_shaped_slots(chars, entry)
}

fn title_slot_misordered(chars: &[char], entry: &BibEntry) -> bool {
    let title = entry.item(BibItemName::Title);
    let publication = entry.item(BibItemName::Publication);
    if let (Some(title), Some(publication)) = (title, publication)
        && let Some((left, right)) = title_place_colon(&text_at(chars, title))
    {
        let publication_text = text_at(chars, publication);
        if left.chars().count() <= 8
            && institution_shaped(&right)
            && !publication_text.is_empty()
            && !institution_shaped(&publication_text)
        {
            return true;
        }
    }
    let (Some(title), None) = (title, entry.item(BibItemName::Authors)) else {
        return false;
    };
    let title_text = text_at(chars, title);
    let place_text = entry
        .item(BibItemName::Place)
        .map(|span| text_at(chars, span))
        .unwrap_or_default();
    !title_text.is_empty()
        && title_text.chars().count() <= 10
        && (place_text.contains('.') || place_text.contains('。')) // langspec:allow 出版地夹点判据，文献结构判据记号
}

fn year_shaped_slots(chars: &[char], entry: &BibEntry) -> bool {
    let author_year = entry
        .item(BibItemName::Authors)
        .map(|span| text_at(chars, span))
        .is_some_and(|text| {
            text.chars().take(4).all(|ch| ch.is_ascii_digit()) && text.chars().take(4).count() == 4
        });
    author_year
        || entry
            .item(BibItemName::Title)
            .map(|span| text_at(chars, span))
            .is_some_and(|text| is_century_year(&text))
}

fn text_at(chars: &[char], span: Span) -> String {
    chars
        .get(span.start()..span.end())
        .unwrap_or(&[])
        .iter()
        .collect()
}

fn marker_glued(chars: &[char], entry: &BibEntry) -> bool {
    let marker = entry.marker();
    let type_marker = entry.item(BibItemName::TypeMarker);
    let (Some(marker), Some(type_marker)) = (marker, type_marker) else {
        return false;
    };
    let from = if marker.end() <= type_marker.start() {
        marker.end()
    } else {
        entry.span().start()
    };
    chars
        .get(from..type_marker.start())
        .unwrap_or(&[])
        .iter()
        .all(|ch| ch.is_whitespace())
}

fn year_before_marker(chars: &[char], entry: &BibEntry) -> bool {
    let marker = entry.marker();
    let type_marker = entry.item(BibItemName::TypeMarker);
    let (Some(marker), Some(type_marker)) = (marker, type_marker) else {
        return false;
    };
    let from = if marker.end() <= type_marker.start() {
        marker.end()
    } else {
        entry.span().start()
    };
    let to = type_marker.start();
    let mut end = to.min(chars.len());
    while end > from
        && matches!(
            chars.get(end.wrapping_sub(1)),
            Some(' ' | '\t' | '\u{3000}') // langspec:allow 尾随空白组，体例记号
        )
    {
        end -= 1;
    }
    for at in from..end {
        if matches!(
            chars.get(at),
            Some(',' | '，' | ';' | '；' | '.' | '．' | '。' | ':' | '：') // langspec:allow 前置年分隔符，体例记号
        ) && year_run_to_end(chars, at + 1, end)
        {
            return true;
        }
    }
    false
}

fn year_run_to_end(chars: &[char], from: usize, end: usize) -> bool {
    let mut cursor = from;
    while cursor < end && chars.get(cursor).is_some_and(|ch| ch.is_whitespace()) {
        cursor += 1;
    }
    let centuries: &[&str] = &["18", "19", "20", "21"];
    let head: String = chars
        .get(cursor..(cursor + 2).min(end))
        .unwrap_or(&[])
        .iter()
        .collect();
    if !centuries.contains(&head.as_str()) {
        return false;
    }
    cursor += 2;
    if !chars
        .get(cursor..cursor + 2)
        .is_some_and(|tail| tail.iter().all(|ch| ch.is_ascii_digit()))
    {
        return false;
    }
    cursor += 2;
    if matches!(chars.get(cursor), Some('.' | '．' | '。')) {
        // langspec:allow 前置年句点，体例记号
        cursor += 1;
    }
    while cursor < end && chars.get(cursor).is_some_and(|ch| ch.is_whitespace()) {
        cursor += 1;
    }
    cursor == end
}

fn title_place_colon(title: &str) -> Option<(String, String)> {
    let split_at = title
        .char_indices()
        .find(|(_, ch)| matches!(*ch, ':' | '：'))?; // langspec:allow 题名冒号，体例记号
    let left: String = title[..split_at.0].trim().to_owned();
    let right: String = title[split_at.0 + split_at.1.len_utf8()..]
        .trim()
        .to_owned();
    Some((left, right))
}

fn institution_shaped(text: &str) -> bool {
    let trimmed = text.trim();
    INSTITUTION_SUFFIXES
        .iter()
        .any(|suffix| trimmed.ends_with(suffix))
}

fn is_century_year(text: &str) -> bool {
    let bytes: Vec<char> = text.chars().collect();
    if bytes.len() != 4 {
        return false;
    }
    let head: String = bytes.iter().take(2).collect();
    matches!(head.as_str(), "18" | "19" | "20" | "21")
        && bytes.iter().skip(2).all(|ch| ch.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::indexing_slicing,
        reason = "夹具按字符位切片取条目文本，位由同一夹具的扫描结果给出恒在界内"
    )]

    use crate::scan::document::{self, BibItemName, BibKind};

    use super::*;

    fn entries_of(raw: &str) -> (Vec<char>, Vec<BibEntry>) {
        let chars: Vec<char> = raw.chars().collect();
        let entries = document::scan_document(&chars, &[], &[])
            .unwrap_or_else(|error| panic!("fixture scan must build: {error}"))
            .bib_entries()
            .to_vec();
        (chars, entries)
    }

    fn slice(chars: &[char], span: crate::core::span::Span) -> String {
        chars[span.start()..span.end()].iter().collect()
    }

    #[test]
    fn unknown_kind_and_numbering_gap_entries_leave_the_admitted_face() {
        let raw = "参考文献\n[1] 王力. 汉语史稿[Q]. 北京: 中华书局, 1980.\n[3] 李四. 论文[J]. 中国科学, 2020, 12(3): 45-56.\n[4] 王五. 学位论文[D]. 北京: 北京大学, 2019.\n";
        let (chars, entries) = entries_of(raw);
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].kind(), BibKind::Unknown);
        let admitted = admitted(&chars, &entries);
        assert_eq!(
            admitted
                .iter()
                .map(|entry| entry.kind())
                .collect::<Vec<_>>(),
            vec![BibKind::D],
            "the unknown-code entry and the numbering-gap entry sit out; \
             the entry after the gap rejoins at its own number"
        );
    }

    #[test]
    fn consecutive_numbers_and_unnumbered_blocks_keep_admission() {
        let raw = "参考文献\n[1] 王力. 汉语史稿[M]. 北京: 中华书局, 1980.\n李四. 论文[J]. 中国科学, 2020, 12(3): 45-56.\n[2] 赵六. 报告[R]. 北京: 科学出版社, 2021.\n";
        let (chars, entries) = entries_of(raw);
        let admitted = admitted(&chars, &entries);
        assert_eq!(
            admitted.len(),
            entries.len(),
            "every scanned entry stays admitted; unnumbered blocks never break the chain"
        );
    }

    #[test]
    fn core_item_absence_and_glued_marker_block_admission() {
        let raw =
            "参考文献\n[1] GB/T 7714—2025[S].\n[2] [M] 王力. 汉语史稿. 北京: 中华书局, 1980.\n";
        let (chars, entries) = entries_of(raw);
        let admitted = admitted(&chars, &entries);
        assert!(
            admitted.is_empty(),
            "the no-core-fields entry and the glued-marker entry both sit out"
        );
        assert!(entries[0].item(BibItemName::TypeMarker).is_some());
    }

    #[test]
    fn year_before_marker_and_title_slot_year_block_admission() {
        let raw = "参考文献\n[1] 王力. 汉语史稿, 1980[M]. 北京: 中华书局.\n[2] 李四. 1980[M]. 汉语史稿. 北京: 中华书局.\n";
        let (chars, entries) = entries_of(raw);
        let admitted = admitted(&chars, &entries);
        assert!(
            admitted.is_empty(),
            "the year-before-marker entry and the title-slot-year entry both sit out"
        );
    }

    #[test]
    fn institution_colon_title_and_short_title_place_period_block_admission() {
        let raw = "参考文献\n[1] 北京: 北京大学出版社[M]. 汉语史稿.\n[2] 王力[M]. 汉语史稿. 北京: 中华书局.\n";
        let (chars, entries) = entries_of(raw);
        let admitted = admitted(&chars, &entries);
        assert!(
            admitted.is_empty(),
            "the institution-colon title and the short-title-place-period entry both sit out"
        );
    }

    #[test]
    fn author_slot_year_blocks_admission() {
        let raw = "参考文献\n[1] 1980. 汉语史稿[M]. 北京: 中华书局.\n";
        let (chars, entries) = entries_of(raw);
        assert!(admitted(&chars, &entries).is_empty());
    }

    #[test]
    fn well_formed_entries_stay_admitted_with_items_readable() {
        let raw = "参考文献\n[1] 王力. 汉语史稿[M]. 北京: 中华书局, 1980: 12-15.\n";
        let (chars, entries) = entries_of(raw);
        let admitted = admitted(&chars, &entries);
        assert_eq!(admitted.len(), 1);
        assert_eq!(admitted[0].kind(), BibKind::M);
        assert_eq!(
            slice(
                &chars,
                admitted[0]
                    .item(BibItemName::Publication)
                    .unwrap_or_else(|| panic!("fixture item"))
            ),
            "中华书局"
        );
    }
}

#[cfg(test)]
mod prop {
    use crate::scan::document::{self, BibKind};

    use super::admitted;

    use proptest::prelude::*;

    fn bib_text() -> impl Strategy<Value = String> {
        let token = prop_oneof![
            2 => Just("参考文献\n".to_owned()),
            3 => Just("[1] 王力. 汉语史稿[M]. 北京: 中华书局, 1980.\n".to_owned()),
            2 => Just("[2] 李四. 论文[J]. 中国科学, 2020, 12(3): 45-56.\n".to_owned()),
            1 => Just("[3] 赵六. 报告[R]. 北京: 科学出版社, 2021.\n".to_owned()),
            1 => Just("[4] 钱七. 学位论文[D]. 北京: 北京大学, 2019.\n".to_owned()),
            1 => Just("[5] 王力. 汉语史稿[Q]. 北京: 中华书局, 1980.\n".to_owned()),
            1 => Just("正文一行。\n".to_owned()),
            4 => prop::char::range('一', '龥').prop_map(|ch| ch.to_string()),
            2 => prop::char::range('0', '9').prop_map(|ch| ch.to_string()),
            2 => Just("\n".to_owned()),
        ];
        prop::collection::vec(token, 0..12).prop_map(|tokens| tokens.join(""))
    }

    proptest! {
        #[test]
        fn admission_never_keeps_unknown_kind_or_breaks_on_arbitrary_text(raw in bib_text()) {
            let chars: Vec<char> = raw.chars().collect();
            let doc = document::scan_document(&chars, &[], &[])
                .unwrap_or_else(|error| panic!("scan must build: {error}"));
            let entries = doc.bib_entries();
            let kept = admitted(&chars, entries);
            prop_assert!(kept.iter().all(|entry| entry.kind() != BibKind::Unknown),
                "unknown-kind entries never pass the guard");
            for entry in kept {
                prop_assert!(
                    entries.iter().any(|other| other.span() == entry.span()),
                    "admitted rows come from the scanned table unchanged"
                );
            }
        }
    }
}
