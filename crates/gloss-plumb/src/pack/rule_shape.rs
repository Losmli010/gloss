//! 规则文件的本环文法核验：单文件之内就能判定的全部约束住在这里——身份
//! 即文件名、标识与缘由非空、置信度评审线、种类与字段相称、产出段与种类相
//! 称、用例一端显式。核验不过交回带文件与字段的类型化错误；跨文件的核对
//! （引用不悬空、目录对应、映射成环）归校验环，本件不问。

use super::emit_shape::emit_shape;
use super::error::{PackError, PackFailure};
use super::rule_source::{MatchKindName, PredicateSource, RuleSource};

pub(super) const CONFIDENCE_REVIEW_LINE: u8 = 90;

pub(super) fn check_rule(path: &str, rule: &RuleSource) -> Result<(), PackError> {
    identity(path, rule)?;
    identity_strings(path, rule)?;
    confidence_line(path, rule)?;
    match_shape(path, rule)?;
    emit_shape(path, rule)?;
    case_shape(path, rule)?;
    Ok(())
}

fn identity(path: &str, rule: &RuleSource) -> Result<(), PackError> {
    let stem = path.rsplit('/').next().unwrap_or(path);
    let stem = stem.strip_suffix(".toml").unwrap_or(stem);
    if stem != rule.id {
        return Err(PackError {
            file: path.to_owned(),
            field: "id".to_owned(),
            failure: PackFailure::Identity {
                expected: stem.to_owned(),
            },
        });
    }
    crate::core::ids::RuleId::parse(&rule.id)
        .map(|_| ())
        .map_err(|error| PackError {
            file: path.to_owned(),
            field: "id".to_owned(),
            failure: PackFailure::Syntax {
                message: error.to_string(),
            },
        })
}

fn identity_strings(path: &str, rule: &RuleSource) -> Result<(), PackError> {
    if rule.version == 0 {
        return Err(empty_field(path, "version"));
    }
    if rule.targets.is_empty() {
        return Err(empty_field(path, "targets"));
    }
    if rule.name.trim().is_empty() {
        return Err(empty_field(path, "name"));
    }
    if rule.category.trim().is_empty() {
        return Err(empty_field(path, "category"));
    }
    if let Some(guide) = &rule.guide
        && (guide.action_zh.trim().is_empty() || guide.action_en.trim().is_empty())
    {
        return Err(empty_field(path, "guide"));
    }
    for (index, basis) in rule.basis.iter().enumerate() {
        if basis.standard.trim().is_empty() || basis.quote.trim().is_empty() {
            return Err(empty_field(path, &format!("basis[{index}]")));
        }
    }
    Ok(())
}

fn confidence_line(path: &str, rule: &RuleSource) -> Result<(), PackError> {
    if rule.auto_fixable && rule.confidence < CONFIDENCE_REVIEW_LINE {
        return Err(PackError {
            file: path.to_owned(),
            field: "auto_fixable".to_owned(),
            failure: PackFailure::ConfidenceReview {
                confidence: rule.confidence,
            },
        });
    }
    Ok(())
}

pub(super) fn empty_field(path: &str, field: &str) -> PackError {
    PackError {
        file: path.to_owned(),
        field: field.to_owned(),
        failure: PackFailure::Syntax {
            message: "the value must not be empty".to_owned(),
        },
    }
}

fn match_shape(path: &str, rule: &RuleSource) -> Result<(), PackError> {
    match rule.r#match.kind {
        MatchKindName::Chars => {
            face_present(path, rule.r#match.table.is_some(), "chars")?;
            pad_shape(path, rule)
        }
        MatchKindName::Complement => complement_shape(path, rule),
        MatchKindName::Terms => face_present(path, rule.r#match.terms.is_some(), "terms"),
        MatchKindName::Pattern => pattern_shape(path, rule),
        MatchKindName::Text => {
            let text = rule
                .r#match
                .text
                .as_deref()
                .filter(|t| !t.trim().is_empty());
            nonempty(path, text.is_some(), "match.text")
        }
        MatchKindName::Pairing => pairing_shape(path, rule),
        MatchKindName::Range => range_shape(path, rule),
        MatchKindName::Guard => guard_shape(path, rule),
        MatchKindName::Sequence => sequence_shape(path, rule),
        MatchKindName::Tally => tally_shape(path, rule),
        MatchKindName::Fields => fields_shape(path, rule),
    }?;
    strays(path, rule)
}

fn sequence_shape(path: &str, rule: &RuleSource) -> Result<(), PackError> {
    document_scope(path, rule)?;
    nonempty(path, rule.r#match.element.is_some(), "match.element")?;
    nonempty(path, rule.r#match.predicate.is_some(), "match.predicate")
}

fn tally_shape(path: &str, rule: &RuleSource) -> Result<(), PackError> {
    document_scope(path, rule)?;
    nonempty(path, rule.r#match.element.is_some(), "match.element")?;
    nonempty(path, rule.r#match.key.is_some(), "match.key")
}

fn fields_shape(path: &str, rule: &RuleSource) -> Result<(), PackError> {
    document_scope(path, rule)?;
    nonempty(path, rule.r#match.ref_type.is_some(), "match.ref_type")?;
    nonempty(path, rule.r#match.require.is_some(), "match.require")
}

fn document_scope(path: &str, rule: &RuleSource) -> Result<(), PackError> {
    if matches!(
        rule.scope,
        super::rule_source::ScopeName::Document | super::rule_source::ScopeName::Refs
    ) {
        return Ok(());
    }
    Err(PackError {
        file: path.to_owned(),
        field: "scope".to_owned(),
        failure: PackFailure::Syntax {
            message: "a document matcher declares the document or refs scope".to_owned(),
        },
    })
}

fn pad_shape(path: &str, rule: &RuleSource) -> Result<(), PackError> {
    let pads = rule.r#match.pad_after.as_ref();
    let pads_ok = pads.is_none_or(|list| !list.is_empty());
    nonempty(path, pads_ok, "match.pad_after")
}

fn complement_shape(path: &str, rule: &RuleSource) -> Result<(), PackError> {
    let face = rule
        .r#match
        .face
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty());
    if rule.r#match.face.is_some() && face.is_none() {
        return Err(empty_field(path, "match.face"));
    }
    pad_shape(path, rule)
}

fn guard_shape(path: &str, rule: &RuleSource) -> Result<(), PackError> {
    let has_pattern = rule
        .r#match
        .pattern
        .as_deref()
        .is_some_and(|p| !p.trim().is_empty());
    let exemptions = rule.r#match.exemptions.as_ref();
    let has_exemptions = exemptions.is_some_and(|list| !list.is_empty());
    if !has_pattern && !has_exemptions {
        return Err(PackError {
            file: path.to_owned(),
            field: "match".to_owned(),
            failure: PackFailure::Syntax {
                message: "a guard declares a pattern or at least one exemption".to_owned(),
            },
        });
    }
    if has_pattern && has_exemptions {
        return Err(PackError {
            file: path.to_owned(),
            field: "match".to_owned(),
            failure: PackFailure::Syntax {
                message: "a guard carries a pattern or exemptions, not both".to_owned(),
            },
        });
    }
    let protects_ok = rule
        .r#match
        .protects
        .as_ref()
        .is_some_and(|list| !list.is_empty());
    nonempty(path, protects_ok, "match.protects")?;
    if let Some(list) = exemptions {
        for (index, exemption) in list.iter().enumerate() {
            let field = format!("match.exemptions[{index}]");
            nonempty(path, !exemption.id.trim().is_empty(), &field)?;
            nonempty(path, !exemption.scope.trim().is_empty(), &field)?;
            nonempty(path, !exemption.pattern.trim().is_empty(), &field)?;
            for (side_index, predicate) in exemption.context.iter().flatten().enumerate() {
                predicate_shape(path, side_index, predicate)?;
            }
        }
    }
    Ok(())
}

fn pattern_shape(path: &str, rule: &RuleSource) -> Result<(), PackError> {
    let pattern = rule
        .r#match
        .pattern
        .as_deref()
        .filter(|p| !p.trim().is_empty());
    nonempty(path, pattern.is_some(), "match.pattern")?;
    for (index, predicate) in rule.r#match.context.iter().flatten().enumerate() {
        predicate_shape(path, index, predicate)?;
    }
    Ok(())
}

fn pairing_shape(path: &str, rule: &RuleSource) -> Result<(), PackError> {
    face_present(path, rule.r#match.pairs.is_some(), "pairing")?;
    for (index, pair) in rule.r#match.pairs.iter().flatten().enumerate() {
        nonempty(
            path,
            !pair.family.trim().is_empty(),
            &format!("match.pairs[{index}].family"),
        )?;
        let detects = pair.open.is_some() || pair.close.is_some() || pair.neutral.is_some();
        if !detects {
            return Err(PackError {
                file: path.to_owned(),
                field: format!("match.pairs[{index}]"),
                failure: PackFailure::Syntax {
                    message: "the pairing family detects no character".to_owned(),
                },
            });
        }
    }
    Ok(())
}

fn range_shape(path: &str, rule: &RuleSource) -> Result<(), PackError> {
    let kinds_ok = rule.r#match.kinds.as_ref().is_some_and(|k| !k.is_empty());
    nonempty(path, kinds_ok, "match.kinds")?;
    let separators_ok = rule
        .r#match
        .separator
        .as_ref()
        .is_some_and(|s| !s.is_empty() && s.iter().all(|c| !c.is_whitespace()));
    nonempty(path, separators_ok, "match.separator")
}

fn nonempty(path: &str, ok: bool, field: &str) -> Result<(), PackError> {
    if ok {
        Ok(())
    } else {
        Err(empty_field(path, field))
    }
}

fn strays(path: &str, rule: &RuleSource) -> Result<(), PackError> {
    let m = &rule.r#match;
    let owned = |value: bool| {
        if value { Some(()) } else { None }
    };
    let strays: Vec<&str> = [
        owned(m.pattern.is_some()).map(|_| "match.pattern"),
        owned(m.context.is_some()).map(|_| "match.context"),
        owned(m.guard.is_some()).map(|_| "match.guard"),
        owned(m.table.is_some()).map(|_| "match.table"),
        owned(m.terms.is_some()).map(|_| "match.terms"),
        owned(m.text.is_some()).map(|_| "match.text"),
        owned(m.face.is_some()).map(|_| "match.face"),
        owned(m.pad_after.is_some()).map(|_| "match.pad_after"),
        owned(m.pairs.is_some()).map(|_| "match.pairs"),
        owned(m.skip_english.is_some()).map(|_| "match.skip_english"),
        owned(m.kinds.is_some()).map(|_| "match.kinds"),
        owned(m.separator.is_some()).map(|_| "match.separator"),
        owned(m.allow_percent.is_some()).map(|_| "match.allow_percent"),
        owned(m.exemptions.is_some()).map(|_| "match.exemptions"),
        owned(m.protects.is_some()).map(|_| "match.protects"),
        owned(m.element.is_some()).map(|_| "match.element"),
        owned(m.predicate.is_some()).map(|_| "match.predicate"),
        owned(m.key.is_some()).map(|_| "match.key"),
        owned(m.expected.is_some()).map(|_| "match.expected"),
        owned(m.min_each.is_some()).map(|_| "match.min_each"),
        owned(m.max_minority.is_some()).map(|_| "match.max_minority"),
        owned(m.camps.is_some()).map(|_| "match.camps"),
        owned(m.ref_type.is_some()).map(|_| "match.ref_type"),
        owned(m.require.is_some()).map(|_| "match.require"),
        owned(m.reject.is_some()).map(|_| "match.reject"),
    ]
    .into_iter()
    .flatten()
    .filter(|field| !own_field(m.kind, field))
    .collect();
    if let Some(field) = strays.first() {
        return Err(PackError {
            file: path.to_owned(),
            field: (*field).to_owned(),
            failure: PackFailure::Syntax {
                message: "the field does not belong to this match kind".to_owned(),
            },
        });
    }
    Ok(())
}

fn predicate_shape(path: &str, index: usize, predicate: &PredicateSource) -> Result<(), PackError> {
    let field = format!("match.context[{index}]");
    let bodies = [
        predicate.accept.map(|_| "accept"),
        predicate.reject.map(|_| "reject"),
        predicate
            .accept_pattern
            .as_deref()
            .map(|_| "accept_pattern"),
        predicate
            .reject_pattern
            .as_deref()
            .map(|_| "reject_pattern"),
    ];
    let present: Vec<&str> = bodies.into_iter().flatten().collect();
    if present.len() != 1 {
        return Err(PackError {
            file: path.to_owned(),
            field,
            failure: PackFailure::Syntax {
                message: "a predicate entry carries exactly one of the four bodies".to_owned(),
            },
        });
    }
    for pattern in [&predicate.accept_pattern, &predicate.reject_pattern] {
        if pattern.as_deref().is_some_and(|p| p.trim().is_empty()) {
            return Err(empty_field(path, &field));
        }
    }
    Ok(())
}

fn own_field(kind: MatchKindName, field: &str) -> bool {
    match kind {
        MatchKindName::Chars => {
            matches!(field, "match.table" | "match.pad_after" | "match.guard")
        }
        MatchKindName::Complement => matches!(field, "match.face" | "match.pad_after"),
        MatchKindName::Terms => {
            matches!(field, "match.terms" | "match.guard" | "match.protects")
        }
        MatchKindName::Pattern => {
            matches!(field, "match.pattern" | "match.context" | "match.guard")
        }
        MatchKindName::Text => field == "match.text",
        MatchKindName::Pairing => matches!(field, "match.pairs" | "match.skip_english"),
        MatchKindName::Range => {
            matches!(
                field,
                "match.kinds" | "match.separator" | "match.allow_percent"
            )
        }
        MatchKindName::Guard => matches!(
            field,
            "match.pattern" | "match.context" | "match.exemptions" | "match.protects"
        ),
        MatchKindName::Sequence => matches!(
            field,
            "match.element"
                | "match.predicate"
                | "match.key"
                | "match.expected"
                | "match.ref_type"
                | "match.reject"
        ),
        MatchKindName::Tally => matches!(
            field,
            "match.element" | "match.key" | "match.min_each" | "match.max_minority" | "match.camps"
        ),
        MatchKindName::Fields => matches!(field, "match.ref_type" | "match.require"),
    }
}

fn face_present(path: &str, found: bool, kind: &str) -> Result<(), PackError> {
    if !found {
        return Err(PackError {
            file: path.to_owned(),
            field: format!("match.{kind}"),
            failure: PackFailure::Syntax {
                message: format!("the {kind} face must be declared"),
            },
        });
    }
    Ok(())
}

fn case_shape(path: &str, rule: &RuleSource) -> Result<(), PackError> {
    for (index, case) in rule.tests.iter().enumerate() {
        let field = format!("tests[{index}]");
        if case.name.trim().is_empty() || case.input.trim().is_empty() {
            return Err(empty_field(path, &field));
        }
        let explicit = matches!(
            (case.expect.as_ref(), case.expect_no_change),
            (Some(_), None) | (Some(_), Some(false)) | (None, Some(true))
        );
        if !explicit {
            return Err(PackError {
                file: path.to_owned(),
                field,
                failure: PackFailure::Syntax {
                    message: "a case carries expect or expect_no_change, exactly one".to_owned(),
                },
            });
        }
    }
    Ok(())
}
