//! 文档族匹配体的装配面：要素序列与全文计票两种匹配体的折算，相称矩阵与
//! 数值界由匹配层构造器拒绝（要素×谓词×键、期望项数、每派下限、千分门
//! 槛），本环只取声明字段折成带文件与字段的匹配体错误，不重复判；计票缺省
//! （每派下限二、门槛五百千分）引用词表件常量，缺席字段在此取值。文档作用
//! 面声明由形状核验件先判，本环不问。

use crate::r#match::Matcher;
use crate::r#match::sequence::{SequenceBody, SequenceParams};
use crate::r#match::tally::{DEFAULT_MAX_MINORITY_PERMILLE, DEFAULT_MIN_EACH, TallyBody};

use super::error::{PackError, PackFailure};

fn matcher_error(file: &super::parse::RuleFile, field: &str, message: String) -> PackError {
    PackError {
        file: file.path.clone(),
        field: field.to_owned(),
        failure: PackFailure::Matcher { message },
    }
}

pub(super) fn sequence_body(file: &super::parse::RuleFile) -> Result<Matcher, PackError> {
    let source = &file.source.r#match;
    let element = source.element.ok_or_else(|| {
        matcher_error(
            file,
            "match.element",
            "the element must be declared".to_owned(),
        )
    })?;
    let predicate = source.predicate.ok_or_else(|| {
        matcher_error(
            file,
            "match.predicate",
            "the predicate must be declared".to_owned(),
        )
    })?;
    let body = SequenceBody::try_new(
        element,
        predicate,
        source.key,
        SequenceParams {
            expected: source.expected,
            of_kind: source.of_kind,
            min_segments: source.min_segments,
            max_segments: source.max_segments,
            ceiling: source.ceiling,
        },
    )
    .map_err(|error| matcher_error(file, "match", error.to_string()))?;
    Ok(Matcher::Sequence(body))
}

pub(super) fn tally_body(file: &super::parse::RuleFile) -> Result<Matcher, PackError> {
    let source = &file.source.r#match;
    let element = source.element.ok_or_else(|| {
        matcher_error(
            file,
            "match.element",
            "the element must be declared".to_owned(),
        )
    })?;
    let key = source.key.ok_or_else(|| {
        matcher_error(
            file,
            "match.key",
            "the vote key must be declared".to_owned(),
        )
    })?;
    let min_each = source.min_each.unwrap_or(DEFAULT_MIN_EACH);
    let max_minority = source.max_minority.unwrap_or(DEFAULT_MAX_MINORITY_PERMILLE);
    let body = TallyBody::try_new(element, key, min_each, max_minority, source.camps.clone())
        .map_err(|error| matcher_error(file, "match", error.to_string()))?;
    Ok(Matcher::Tally(body))
}
