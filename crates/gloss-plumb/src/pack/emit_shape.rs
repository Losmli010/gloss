//! 产出段形状：产出段与匹配种类相称的核验——模板与多方案互斥、词表逐键
//! 目标取文本、配对家族取开闭对、方案取舍偏好只随多方案、恒等收口（配对原样
//! 带回）。种类与字段相称、用例一端显式等其余约束住形状核验本件
//! （rule_shape）；本件只做产出段的单文件判罚，错误照旧带文件与字段。

use super::error::{PackError, PackFailure};
use super::rule_shape::empty_field;
use super::rule_source::{EmitSource, MatchKindName, ReplacementTarget, RuleSource, TermsFaceRef};

pub(super) fn emit_shape(path: &str, rule: &RuleSource) -> Result<(), PackError> {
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
        MatchKindName::Complement
        | MatchKindName::Guard
        | MatchKindName::Sequence
        | MatchKindName::Tally
        | MatchKindName::Fields => Err(PackError {
            file: path.to_owned(),
            field: "emit".to_owned(),
            failure: PackFailure::Syntax {
                message: "a report-only rule declares no emit face".to_owned(),
            },
        }),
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
