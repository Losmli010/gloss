//! 对不上谓词的跨表核对：目次项对标题、引注对题注或标题、题注对引注三个
//! 方向的封闭配对查对应面，报出位恒为声明要素自身的行为区间。目次项以标题
//! 文字后缀为对上判据（扫描层的题名各自带序次前缀，等值判据永不成立）；
//! 引注与题注的编号向量同口径，题注章号拼入向量——章前缀题注按原式的宽存
//! 在判据覆盖裸号与同章引注（工作包 7.3 按规则注册语义收口）；节引注按顺序
//! 集合判，引用点之后存在同父同长的标题行才算对上。种类过滤随规则声明收窄
//! 判定面。全函数、零输入输出、零浮点，要素表外的文本只读不写。

use crate::core::span::Span;
use crate::scan::document::{Caption, CaptionKind, DocumentElements, RefObject};

use super::sequence::{ElementName, KindFilter};

pub(super) fn mismatch_rows(
    element: ElementName,
    of_kind: Option<KindFilter>,
    chars: &[char],
    doc: &DocumentElements,
) -> Vec<(Span, Vec<u32>)> {
    match element {
        ElementName::Toc => toc_entries_without_heading(chars, doc)
            .into_iter()
            .map(|span| (span, Vec::new()))
            .collect(),
        ElementName::Reference => references_without_counterpart(of_kind, doc),
        ElementName::Caption => captions_without_reference(of_kind, doc),
        _ => Vec::new(),
    }
}

pub(super) fn caption_vector(row: &Caption) -> Vec<u32> {
    match row.chapter() {
        Some(chapter) => vec![chapter, row.number()],
        None => vec![row.number()],
    }
}

fn toc_entries_without_heading(chars: &[char], doc: &DocumentElements) -> Vec<Span> {
    doc.toc_entries()
        .iter()
        .filter(|entry| {
            !doc.headings().iter().any(|heading| {
                heading.title().end() > heading.title().start()
                    && text_is_suffix(chars, entry.title(), heading.title())
            })
        })
        .map(|entry| entry.span())
        .collect()
}

fn references_without_counterpart(
    of_kind: Option<KindFilter>,
    doc: &DocumentElements,
) -> Vec<(Span, Vec<u32>)> {
    doc.references()
        .iter()
        .filter(|reference| object_admits(of_kind, reference.object()))
        .filter(|reference| match reference.object() {
            RefObject::Section => !heading_carries_section(doc, reference),
            object => match caption_kind_of(object) {
                Some(kind) => !caption_carries_reference(doc, kind, reference.number()),
                None => true,
            },
        })
        .map(|reference| (reference.span(), reference.number().to_vec()))
        .collect()
}

fn captions_without_reference(
    of_kind: Option<KindFilter>,
    doc: &DocumentElements,
) -> Vec<(Span, Vec<u32>)> {
    doc.captions()
        .iter()
        .filter(|caption| kind_admits(of_kind, caption.kind()))
        .filter(|caption| match object_of(caption.kind()) {
            Some(object) => {
                let identity = caption_vector(caption);
                !doc.references()
                    .iter()
                    .any(|reference| reference.object() == object && reference.number() == identity)
            }
            None => true,
        })
        .map(|caption| (caption.span(), caption_vector(caption)))
        .collect()
}

fn heading_carries_section(
    doc: &DocumentElements,
    reference: &crate::scan::document::Reference,
) -> bool {
    let number = reference.number();
    let Some(parent) = number.get(..number.len().saturating_sub(1)) else {
        return false;
    };
    doc.headings().iter().any(|heading| {
        heading.span().start() >= reference.span().end()
            && heading.number().len() == number.len()
            && heading.number().starts_with(parent)
    })
}

fn caption_carries_reference(doc: &DocumentElements, kind: CaptionKind, number: &[u32]) -> bool {
    doc.captions()
        .iter()
        .filter(|caption| caption.kind() == kind)
        .any(|caption| match number {
            [bare] => caption.number() == *bare || caption.chapter() == Some(*bare),
            [chapter, ..] => {
                caption.chapter() == Some(*chapter) || caption_vector(caption) == number
            }
            _ => caption_vector(caption) == number,
        })
}

fn text_is_suffix(chars: &[char], outer: Span, inner: Span) -> bool {
    let inner_len = inner.end() - inner.start();
    inner_len > 0
        && outer.end() - outer.start() >= inner_len
        && chars.get(outer.end() - inner_len..outer.end()) == chars.get(inner.start()..inner.end())
}

fn caption_kind_of(object: RefObject) -> Option<CaptionKind> {
    match object {
        RefObject::Figure => Some(CaptionKind::Figure),
        RefObject::Table => Some(CaptionKind::Table),
        RefObject::Formula => Some(CaptionKind::Formula),
        RefObject::Section => None,
    }
}

fn object_of(kind: CaptionKind) -> Option<RefObject> {
    match kind {
        CaptionKind::Figure => Some(RefObject::Figure),
        CaptionKind::Table => Some(RefObject::Table),
        CaptionKind::Formula => Some(RefObject::Formula),
    }
}

fn object_admits(filter: Option<KindFilter>, object: RefObject) -> bool {
    matches!(
        (filter, object),
        (None, _)
            | (Some(KindFilter::Figure), RefObject::Figure)
            | (Some(KindFilter::Table), RefObject::Table)
            | (Some(KindFilter::Formula), RefObject::Formula)
            | (Some(KindFilter::Section), RefObject::Section)
    )
}

fn kind_admits(filter: Option<KindFilter>, kind: CaptionKind) -> bool {
    matches!(
        (filter, kind),
        (None, _)
            | (Some(KindFilter::Figure), CaptionKind::Figure)
            | (Some(KindFilter::Table), CaptionKind::Table)
            | (Some(KindFilter::Formula), CaptionKind::Formula)
    )
}
