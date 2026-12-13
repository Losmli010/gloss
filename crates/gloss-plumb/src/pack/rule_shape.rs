//! 规则文件的本环文法核验：单文件之内就能判定的全部约束住在这里——身份
//! 即文件名、标识与缘由非空、置信度评审线、种类与字段相称、产出段与种类相
//! 称、用例一端显式。核验不过交回带文件与字段的类型化错误；跨文件的核对
//! （引用不悬空、目录对应、映射成环）归校验环，本件不问。

use super::error::{PackError, PackFailure};
use super::rule_source::{
    EmitSource, MatchKindName, PredicateSource, ReplacementTarget, RuleSource, TermsFaceRef,
};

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

fn empty_field(path: &str, field: &str) -> PackError {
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
        MatchKindName::Chars => face_present(path, rule.r#match.table.is_some(), "chars"),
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
    }?;
    strays(path, rule)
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
        owned(m.pairs.is_some()).map(|_| "match.pairs"),
        owned(m.skip_english.is_some()).map(|_| "match.skip_english"),
        owned(m.kinds.is_some()).map(|_| "match.kinds"),
        owned(m.separator.is_some()).map(|_| "match.separator"),
        owned(m.allow_percent.is_some()).map(|_| "match.allow_percent"),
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
        MatchKindName::Chars => field == "match.table",
        MatchKindName::Terms => field == "match.terms",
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

fn emit_shape(path: &str, rule: &RuleSource) -> Result<(), PackError> {
    let kind = rule.r#match.kind;
    let Some(emit) = &rule.emit else {
        return emit_absent(path, rule, kind);
    };
    if !rule.auto_fixable {
        return Err(PackError {
            file: path.to_owned(),
            field: "auto_fixable".to_owned(),
            failure: PackFailure::Syntax {
                message: "a rule carrying an emit face must be fixable".to_owned(),
            },
        });
    }
    match kind {
        MatchKindName::Chars | MatchKindName::Text | MatchKindName::Terms => {
            terms_emit_shape(path, rule, emit, kind)
        }
        MatchKindName::Pattern => pattern_emit_shape(path, emit),
        MatchKindName::Pairing => pairing_emit_shape(path, emit),
        MatchKindName::Range => range_emit_shape(path, emit),
    }
}

fn emit_absent(path: &str, rule: &RuleSource, kind: MatchKindName) -> Result<(), PackError> {
    if !rule.auto_fixable {
        return Ok(());
    }
    let covered = match kind {
        MatchKindName::Chars => true,
        MatchKindName::Terms => matches!(rule.r#match.terms, Some(TermsFaceRef::Fact(_))),
        _ => false,
    };
    if covered {
        return Ok(());
    }
    Err(PackError {
        file: path.to_owned(),
        field: "auto_fixable".to_owned(),
        failure: PackFailure::Syntax {
            message: "a fixable rule carries an emit face, a fact char table or a fact term"
                .to_owned(),
        },
    })
}

fn terms_emit_shape(
    path: &str,
    rule: &RuleSource,
    emit: &EmitSource,
    kind: MatchKindName,
) -> Result<(), PackError> {
    let allowed = match kind {
        MatchKindName::Text => emit.replacement.is_some() && emit.replacement_map.is_none(),
        MatchKindName::Terms => {
            emit.replacement_map.is_some()
                && emit.replacement.is_none()
                && !matches!(rule.r#match.terms, Some(TermsFaceRef::Fact(_)))
                && emit.replacement_map.as_ref().is_some_and(|map| {
                    map.values()
                        .all(|t| matches!(t, ReplacementTarget::Text(_)))
                })
        }
        _ => false,
    };
    if !allowed {
        return Err(PackError {
            file: path.to_owned(),
            field: "emit".to_owned(),
            failure: PackFailure::Syntax {
                message: format!("the emit face does not fit the {kind:?} match kind"),
            },
        });
    }
    plain_only(path, emit)
}

fn pattern_emit_shape(path: &str, emit: &EmitSource) -> Result<(), PackError> {
    if emit.replacement.is_some() == emit.variants.is_some() {
        return Err(PackError {
            file: path.to_owned(),
            field: "emit".to_owned(),
            failure: PackFailure::Syntax {
                message: "a pattern rule carries a replacement template or variants, not both"
                    .to_owned(),
            },
        });
    }
    if emit.variants.is_none() && emit.prefer_by.is_some() {
        return Err(PackError {
            file: path.to_owned(),
            field: "emit.prefer_by".to_owned(),
            failure: PackFailure::Syntax {
                message: "prefer_by rides on variants".to_owned(),
            },
        });
    }
    variant_shape(path, emit)?;
    plain_only(path, emit)
}

fn pairing_emit_shape(path: &str, emit: &EmitSource) -> Result<(), PackError> {
    if emit.replacement_map.is_none() {
        return Err(PackError {
            file: path.to_owned(),
            field: "emit.replacement_map".to_owned(),
            failure: PackFailure::Syntax {
                message: "a pairing rule carries a replacement map of open and close pairs"
                    .to_owned(),
            },
        });
    }
    let all_pairs = emit.replacement_map.as_ref().is_some_and(|map| {
        map.values()
            .all(|target| matches!(target, ReplacementTarget::Pair { .. }))
    });
    if !all_pairs {
        return Err(PackError {
            file: path.to_owned(),
            field: "emit.replacement_map".to_owned(),
            failure: PackFailure::Syntax {
                message: "every pairing replacement target must be an open and close pair"
                    .to_owned(),
            },
        });
    }
    Ok(())
}

fn range_emit_shape(path: &str, emit: &EmitSource) -> Result<(), PackError> {
    variant_shape(path, emit)?;
    plain_only(path, emit)
}

fn variant_shape(path: &str, emit: &EmitSource) -> Result<(), PackError> {
    let Some(variants) = &emit.variants else {
        return Ok(());
    };
    if variants.is_empty() {
        return Err(empty_field(path, "emit.variants"));
    }
    let default_ok = emit
        .default_variant
        .as_ref()
        .is_some_and(|id| variants.iter().any(|variant| &variant.id == id));
    if !default_ok {
        return Err(empty_field(path, "emit.default_variant"));
    }
    for (index, variant) in variants.iter().enumerate() {
        if variant.id.trim().is_empty() || variant.replacement.trim().is_empty() {
            return Err(empty_field(path, &format!("emit.variants[{index}]")));
        }
    }
    Ok(())
}

fn plain_only(path: &str, emit: &EmitSource) -> Result<(), PackError> {
    if emit.pair_atomic.is_some() {
        return Err(PackError {
            file: path.to_owned(),
            field: "emit.pair_atomic".to_owned(),
            failure: PackFailure::Syntax {
                message: "pair_atomic rides on pairing rules".to_owned(),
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
