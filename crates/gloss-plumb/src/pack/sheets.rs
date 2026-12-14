//! 字符归类底座的组装：四张运行面（汉字区段、弯引号对、括号对、单位符号）
//! 各恰有一份，升序互斥、对端相异与有序无重的组装契约由字符归类件核——同
//! 一件事不在两处判。缺员或多份都在编译环拒绝，错误指向落点文件；最小样例
//! 在正式装载落地后退役的承诺由这个恰一约束兑现。

use crate::scan::class::Sheets;

use super::error::{PackError, PackFailure};
use super::fact_source::FactKind;

pub(super) fn sheets(facts: &[super::parse::FactFile]) -> Result<Sheets, PackError> {
    let pick = |kind: FactKind| -> Result<&super::parse::FactFile, PackError> {
        let picked: Vec<&super::parse::FactFile> = facts
            .iter()
            .filter(|fact| fact.source.kind == kind)
            .collect();
        if picked.len() != 1 {
            return Err(PackError {
                file: fact_path(facts, kind).unwrap_or_default(),
                field: String::new(),
                failure: PackFailure::FaceCount {
                    face: face_label(kind).to_owned(),
                    count: picked.len(),
                },
            });
        }
        picked
            .into_iter()
            .next()
            .ok_or_else(|| count_error(facts, kind, 0))
    };
    let han = pick(FactKind::HanRanges)?;
    let curly = pick(FactKind::CurlyPair)?;
    let brackets = pick(FactKind::BracketPairs)?;
    let units = pick(FactKind::Units)?;
    let ranges = han
        .source
        .ranges
        .iter()
        .flatten()
        .map(|range| (range.start, range.end))
        .collect();
    let pair = match (curly.source.open, curly.source.close) {
        (Some(open), Some(close)) => (open, close),
        _ => return Err(count_error(facts, FactKind::CurlyPair, 1)),
    };
    let pairs = brackets
        .source
        .pairs
        .iter()
        .flatten()
        .map(|pair| (pair.open, pair.close))
        .collect();
    let symbols = units.source.symbols.iter().flatten().cloned().collect();
    Sheets::try_new(ranges, pair, pairs, symbols).map_err(|error| PackError {
        file: han.path.clone(),
        field: "ranges".to_owned(),
        failure: PackFailure::Sheets {
            message: error.to_string(),
        },
    })
}

fn face_label(kind: FactKind) -> &'static str {
    match kind {
        FactKind::Chars => "chars",
        FactKind::Terms => "terms",
        FactKind::CharSets => "char_sets",
        FactKind::HanRanges => "han_ranges",
        FactKind::CurlyPair => "curly_pair",
        FactKind::BracketPairs => "bracket_pairs",
        FactKind::Units => "units",
    }
}

fn count_error(facts: &[super::parse::FactFile], kind: FactKind, count: usize) -> PackError {
    PackError {
        file: fact_path(facts, kind).unwrap_or_default(),
        field: String::new(),
        failure: PackFailure::FaceCount {
            face: face_label(kind).to_owned(),
            count,
        },
    }
}

fn fact_path(facts: &[super::parse::FactFile], kind: FactKind) -> Option<String> {
    facts
        .iter()
        .find(|fact| fact.source.kind == kind)
        .map(|fact| fact.path.clone())
}
