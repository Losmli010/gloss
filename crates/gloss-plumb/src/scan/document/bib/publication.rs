//! 出版项分段：已认领字段遮罩之后按逗号分段；专著类“北京加冒号加中华
//! 书局”拆出版地与出版者，期刊类整段出版项名不拆（冒号可能是刊名的一
//! 部分）；分段坐标按原文首现反查，与原引擎（plumb）判式逐位一致，见记
//! 录文件。项目收集器住此，同名项目按置信度取高者。
use super::BibItemName;
use super::entry::{Builder, CONF_PLACE, CONF_PUBLICATION, CONF_PUBLICATION_J, Conf};
use super::marks::{is_han, strip_span};

fn masked_remainder(body: &[char], tail_start: usize, masked: &[bool]) -> Vec<char> {
    body.get(tail_start..)
        .unwrap_or(&[])
        .iter()
        .enumerate()
        .map(|(at, c)| {
            if masked.get(tail_start + at).copied().unwrap_or(false) {
                ' '
            } else {
                *c
            }
        })
        .collect()
}

fn next_segment(remaining: &[char], seg_at: usize) -> Option<(usize, usize)> {
    if seg_at >= remaining.len() {
        return None;
    }
    let end = remaining
        .get(seg_at..)
        .unwrap_or(&[])
        .iter()
        .position(|c| matches!(c, ',' | '，' | ';' | '；')) // langspec:allow 分段逗号，体例记号
        .map_or(remaining.len(), |offset| seg_at + offset);
    Some((seg_at, end))
}

pub(super) fn publication_segmentation(
    body: &[char],
    builder: &mut Builder,
    tail_start: usize,
    masked: &[bool],
    base: &str,
) {
    const J_FAMILY: [&str; 5] = ["J", "N", "EB", "DB", "CP"]; // langspec:allow 整段出版项类型组，文献结构判据常量
    let remaining = masked_remainder(body, tail_start, masked);
    let mut publication_set = false;
    let mut seg_at = 0usize;
    while let Some((a, b)) = next_segment(&remaining, seg_at) {
        seg_at = b + 1;
        if a == b {
            continue;
        }
        let raw_seg = remaining.get(a..b).unwrap_or(&[]);
        let seg = ws_trim(raw_seg);
        if seg.is_empty() || !seg.iter().any(|c| c.is_ascii_alphanumeric() || is_han(*c)) {
            continue;
        }
        let rel_start = tail_start + a;
        let rel_end = tail_start + b;
        if J_FAMILY.contains(&base) && !publication_set {
            add_publication_core(builder, raw_seg, seg, rel_start, CONF_PUBLICATION_J);
            publication_set = true;
            continue;
        }
        let colon_at = seg.iter().position(|c| matches!(c, ':' | '：')); // langspec:allow 出版地冒号，体例记号
        if let Some(colon_at) = colon_at
            && !publication_set
            && split_place_and_publisher(
                builder,
                &remaining,
                seg,
                colon_at,
                (a, rel_start, rel_end),
            )
        {
            publication_set = true;
            continue;
        }
        if !publication_set {
            add_publication_core(builder, raw_seg, seg, rel_start, CONF_PUBLICATION);
            publication_set = true;
        }
    }
}

type SegPos = (usize, usize, usize);

fn split_place_and_publisher(
    builder: &mut Builder,
    remaining: &[char],
    seg: &[char],
    colon_at: usize,
    (a, rel_start, rel_end): SegPos,
) -> bool {
    const SEG_TRIM: &[char] = &[
        ' ', '\t', '\u{3000}', '.', '．', '。', ':', '：', ',', '，', ';',
        '；', // langspec:allow 分段修剪符，体例记号
    ];
    let place = trim_of(seg.get(..colon_at).unwrap_or(&[]), SEG_TRIM);
    let publisher = trim_of(seg.get(colon_at + 1..).unwrap_or(&[]), SEG_TRIM);
    if place.is_empty() || publisher.is_empty() || place.len() > 20 {
        return false;
    }
    let tail_start = rel_start - a;
    let search_end = rel_end.min(tail_start + remaining.len());
    let place_at = find_slice(remaining, place, a, search_end - tail_start);
    let publisher_at = find_slice(
        remaining,
        publisher,
        a + colon_at + 1,
        search_end - tail_start,
    );
    if let Some(at) = place_at {
        builder.add(
            BibItemName::Place,
            tail_start + at,
            tail_start + at + place.len(),
            CONF_PLACE,
        );
    }
    if let Some(at) = publisher_at {
        builder.add(
            BibItemName::Publication,
            tail_start + at,
            tail_start + at + publisher.len(),
            CONF_PUBLICATION_J,
        );
    }
    true
}

fn add_publication_core(
    builder: &mut Builder,
    raw_seg: &[char],
    seg: &[char],
    rel_start: usize,
    confidence: Conf,
) {
    const SEG_TRIM: &[char] = &[
        ' ', '\t', '\u{3000}', '.', '．', '。', ':', '：', ',', '，', ';',
        '；', // langspec:allow 分段修剪符，体例记号
    ];
    let core = trim_of(seg, SEG_TRIM);
    let lead = if core.is_empty() {
        0
    } else {
        raw_seg
            .windows(core.len())
            .position(|window| window == core)
            .unwrap_or(0)
    };
    builder.add(
        BibItemName::Publication,
        rel_start + lead,
        rel_start + lead + core.len(),
        confidence,
    );
}

fn ws_trim(chars: &[char]) -> &[char] {
    strip_span(chars)
}

fn trim_of<'a>(chars: &'a [char], cut: &[char]) -> &'a [char] {
    let head = chars
        .iter()
        .position(|c| !cut.contains(c))
        .unwrap_or(chars.len());
    let tail = chars
        .get(head..)
        .unwrap_or(&[])
        .iter()
        .rposition(|c| !cut.contains(c))
        .map_or(head, |at| head + at + 1);
    chars.get(head..tail).unwrap_or(&[])
}

fn find_slice(haystack: &[char], needle: &[char], from: usize, to: usize) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    (from..to.min(haystack.len()).saturating_sub(needle.len() - 1))
        .find(|at| haystack.get(*at..*at + needle.len()) == Some(needle))
}
