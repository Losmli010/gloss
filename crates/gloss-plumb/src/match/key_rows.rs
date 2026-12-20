//! 键值投影：要素表到（区间、票值）序列的折算面，要素序列匹配器与全文计
//! 票匹配器的共用件——归属表只此一份，两匹配器不各养一份会漂移的折算。行
//! 型两分：编号向量行（vector）与标量票值行（scalar）各按要素与键投影，票
//! 值折算逐型固定为无符号三十二位整数，全分包零浮点由构造成立。投影键的组合矩阵
//! （要素、键）逐格登记，表外组合交回空行；构造相称面的键适用判据与投影
//! 同源，漏登记即漏判。本件不写日志、不读时钟、不取随机数、不做输入输出。

use crate::core::span::Span;
use crate::scan::document::{
    Caption, CaptionEnd, CaptionKind, DocumentElements, DotForm, Heading, LeaderForm, ListItem,
    MarkerForm, OrdinalForm, RefObject, Reference, SentenceEnd, TocEntry,
};

use super::sequence::{ElementName, KeyName};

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
        (E::Reference, K::Object) => gather(&mut rows, doc.references(), Reference::span, |row| {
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
