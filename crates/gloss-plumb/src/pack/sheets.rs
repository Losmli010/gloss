//! 字符归类底座的组装：四张运行面（汉字区段、弯引号对、括号对、单位符号）
//! 各恰有一份，升序互斥、对端相异与有序无重的组装契约由字符归类件核——同
//! 一件事不在两处判。缺员或多份都在编译环拒绝，错误指向落点文件；最小样例
//! 在正式装载落地后退役的承诺由这个恰一约束兑现。

use crate::scan::class::Sheets;

use super::error::{PackError, PackFailure};
use super::fact_source::FactKind;

pub(super) fn sheets(facts: &[super::parse::FactFile]) -> Result<Sheets, PackError> {
    let han = pick(facts, FactKind::HanRanges)?;
    let curly = pick(facts, FactKind::CurlyPair)?;
    let brackets = pick(facts, FactKind::BracketPairs)?;
    let units = pick(facts, FactKind::Units)?;
    let terms = bare_terms_face(facts)?;
    let sheets = Sheets::try_new(
        han.source
            .ranges
            .iter()
            .flatten()
            .map(|range| (range.start, range.end))
            .collect(),
        match (curly.source.open, curly.source.close) {
            (Some(open), Some(close)) => (open, close),
            _ => return Err(count_error(facts, FactKind::CurlyPair, 1)),
        },
        brackets
            .source
            .pairs
            .iter()
            .flatten()
            .map(|pair| (pair.open, pair.close))
            .collect(),
        units.source.symbols.iter().flatten().cloned().collect(),
        term_keys(terms),
    );
    sheets.map_err(|error| PackError {
        file: han.path.clone(),
        field: "ranges".to_owned(),
        failure: PackFailure::Sheets {
            message: error.to_string(),
        },
    })
}

fn bare_terms_face(facts: &[super::parse::FactFile]) -> Result<&super::parse::FactFile, PackError> {
    let found = facts
        .iter()
        .find(|fact| fact.source.kind == FactKind::Terms && fact.source.meta.name == "bare_terms");
    found.ok_or_else(|| PackError {
        file: String::new(),
        field: String::new(),
        failure: PackFailure::FaceCount {
            face: "bare_terms".to_owned(),
            count: 0,
        },
    })
}

fn term_keys(terms: &super::parse::FactFile) -> Vec<String> {
    let mut keys = terms
        .source
        .mappings
        .clone()
        .unwrap_or_default()
        .into_keys()
        .collect::<Vec<String>>();
    keys.sort();
    keys
}

fn pick(
    facts: &[super::parse::FactFile],
    kind: FactKind,
) -> Result<&super::parse::FactFile, PackError> {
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
