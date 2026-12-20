//! 对不上谓词的跨表核对：目次项对标题、引注对题注或标题、题注对引注三个
//! 方向的封闭配对查对应面，报出位恒为声明要素自身的行为区间。目次项以标题
//! 文字后缀为对上判据（扫描层的题名各自带序次前缀，等值判据永不成立）；
//! 引注与题注的编号向量同口径，题注章号拼入向量，节引注对标题的编号向量。
//! 全函数、零输入输出、零浮点，要素表外的文本只读不写。

use crate::core::span::Span;
use crate::scan::document::{Caption, CaptionKind, DocumentElements, RefObject};

use super::sequence::ElementName;

pub(super) fn mismatch_spans(
    element: ElementName,
    chars: &[char],
    doc: &DocumentElements,
) -> Vec<Span> {
    match element {
        ElementName::Toc => toc_entries_without_heading(chars, doc),
        ElementName::Reference => references_without_counterpart(doc),
        ElementName::Caption => captions_without_reference(doc),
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

fn references_without_counterpart(doc: &DocumentElements) -> Vec<Span> {
    doc.references()
        .iter()
        .filter(|reference| match reference.object() {
            RefObject::Section => !doc
                .headings()
                .iter()
                .any(|heading| heading.number() == reference.number()),
            object => match caption_kind_of(object) {
                Some(kind) => !doc.captions().iter().any(|caption| {
                    caption.kind() == kind && caption_vector(caption) == reference.number()
                }),
                None => true,
            },
        })
        .map(|reference| reference.span())
        .collect()
}

fn captions_without_reference(doc: &DocumentElements) -> Vec<Span> {
    doc.captions()
        .iter()
        .filter(|caption| match object_of(caption.kind()) {
            Some(object) => {
                let identity = caption_vector(caption);
                !doc.references()
                    .iter()
                    .any(|reference| reference.object() == object && reference.number() == identity)
            }
            None => true,
        })
        .map(|caption| caption.span())
        .collect()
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
