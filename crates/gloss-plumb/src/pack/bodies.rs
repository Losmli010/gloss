//! 匹配体编译：字段族六种与文档、文献两族各体的装配面。模式体过线性门——
//! 写进环视或反向引用的规则装不进包，由构造成立；词表键面引事实表或内联，
//! 编译成长键优先的交替式；配对家族逐家族装配成组；范围体按种类、分隔号与
//! 百分号声明折算；谓词与守卫随模式体装配，锚定子模式同过线性门；文档与文
//! 献族的体随装配面（document_bodies）折算。触发表读各自键面，预筛与匹配
//! 同源编译。构造错误折成带文件与字段的匹配体错误，不静默代修。

use std::collections::BTreeMap;

use crate::context::{CharSheet, Predicate, PredicateSpec, Side};
use crate::r#match::Matcher;
use crate::r#match::complement::{ComplementBody, SceneFaces};
use crate::r#match::guard::GuardBody;
use crate::r#match::lexicon::{CharsBody, LexiconError, TermsBody, TextBody};
use crate::r#match::named::{GuardId, GuardRegistry};
use crate::r#match::pattern::{PatternBody, PatternError};
use crate::r#match::structure::{PairsBody, PairsGroup, RangeBody, RangeError};
use crate::scan::pairing::Family;
use crate::scan::range::RangeKind;

use super::error::{PackError, PackFailure};
use super::fact_source::FactKind;

fn first_char(raw: &str) -> Option<char> {
    let mut chars = raw.chars();
    let head = chars.next()?;
    chars.next().is_none().then_some(head)
}
use super::rule_source::{
    CharFaceRef, MatchKindName, RangeKindName, ReplacementTarget, TermsFaceRef,
};

pub(super) fn compile_body(
    file: &super::parse::RuleFile,
    facts: &[super::parse::FactFile],
) -> Result<Matcher, PackError> {
    match file.source.r#match.kind {
        MatchKindName::Chars => chars_body(file, facts),
        MatchKindName::Complement => complement_body(file, facts),
        MatchKindName::Terms => terms_body(file, facts),
        MatchKindName::Pattern => pattern_body(file),
        MatchKindName::Text => text_body(file),
        MatchKindName::Pairing => pairing_body(file),
        MatchKindName::Range => range_body(file),
        MatchKindName::Guard => guard_body(file),
        MatchKindName::Sequence => super::document_bodies::sequence_body(file),
        MatchKindName::Tally => super::document_bodies::tally_body(file),
        MatchKindName::Fields => super::document_bodies::fields_body(file),
    }
}

fn chars_body(
    file: &super::parse::RuleFile,
    facts: &[super::parse::FactFile],
) -> Result<Matcher, PackError> {
    let map = char_map(file, facts)?;
    let keys: Vec<char> = map.keys().copied().collect();
    let registry = built_in_guards(file)?;
    let guard = match &file.source.r#match.guard {
        Some(name) => Some(guard_id(file, name)?),
        None => None,
    };
    let body =
        CharsBody::try_new(&keys, guard, &registry).map_err(|error| lexicon_error(file, error))?;
    Ok(Matcher::Chars(body))
}

fn complement_body(
    file: &super::parse::RuleFile,
    facts: &[super::parse::FactFile],
) -> Result<Matcher, PackError> {
    let face = match file.source.r#match.face.as_deref().map(str::trim) {
        Some(name) if !name.is_empty() => {
            let chars = fact_face(facts, &file.path, name, "match.face")?;
            Some(chars.chars().collect::<Vec<char>>())
        }
        _ => None,
    };
    let scene = if face.is_some() {
        None
    } else {
        Some(scene_faces(file, facts)?)
    };
    let body = ComplementBody::try_new(scene, face)
        .map_err(|error| matcher_error(file, "match", error.to_string()))?;
    Ok(Matcher::Complement(body))
}

fn fact_face(
    facts: &[super::parse::FactFile],
    path: &str,
    name: &str,
    field: &str,
) -> Result<String, PackError> {
    let fact = facts
        .iter()
        .find(|fact| fact.source.meta.name == name && fact.source.kind == FactKind::CharSets)
        .ok_or_else(|| PackError {
            file: path.to_owned(),
            field: field.to_owned(),
            failure: PackFailure::DanglingFace {
                name: name.to_owned(),
            },
        })?;
    let mut entries: Vec<(String, String)> = fact
        .source
        .faces
        .clone()
        .unwrap_or_default()
        .into_iter()
        .collect();
    match entries.len() {
        1 => Ok(entries.remove(0).1),
        _ => Err(PackError {
            file: path.to_owned(),
            field: field.to_owned(),
            failure: PackFailure::DanglingFace {
                name: name.to_owned(),
            },
        }),
    }
}

fn scene_faces(
    file: &super::parse::RuleFile,
    facts: &[super::parse::FactFile],
) -> Result<SceneFaces, PackError> {
    let path = file.path.as_str();
    let zh_punct = fact_face(facts, path, "zh_chars", "match")?;
    let en_punct = fact_face(facts, path, "en_chars", "match")?;
    let math = fact_face(facts, path, "shared_math", "match")?;
    let family = fact_face(facts, path, "dash_ellipsis", "match")?;
    let after_shared = attached_face(facts, path, "after_shared")?;
    let before_shared = attached_face(facts, path, "before_shared")?;
    let scene = SceneFaces {
        allow_zh: format!("{zh_punct}{math}").chars().collect(),
        allow_en: format!("{en_punct}{math}").chars().collect(),
        attached_after_zh: format!("{after_shared}{}", attached_face(facts, path, "after_zh")?)
            .chars()
            .collect(),
        attached_after_en: after_shared.chars().collect(),
        attached_before_zh: format!(
            "{before_shared}{}",
            attached_face(facts, path, "before_zh")?
        )
        .chars()
        .collect(),
        attached_before_en: before_shared.chars().collect(),
        attached_between: attached_face(facts, path, "between")?.chars().collect(),
        dash_ellipsis: family.chars().collect(),
    };
    Ok(scene)
}

fn attached_face(
    facts: &[super::parse::FactFile],
    path: &str,
    name: &str,
) -> Result<String, PackError> {
    let fact = facts
        .iter()
        .find(|fact| {
            fact.source.meta.name == "digit_attached" && fact.source.kind == FactKind::CharSets
        })
        .ok_or_else(|| PackError {
            file: path.to_owned(),
            field: "match".to_owned(),
            failure: PackFailure::DanglingFace {
                name: "digit_attached".to_owned(),
            },
        })?;
    fact.source
        .faces
        .as_ref()
        .and_then(|faces| faces.get(name).cloned())
        .ok_or_else(|| PackError {
            file: path.to_owned(),
            field: "match".to_owned(),
            failure: PackFailure::DanglingFace {
                name: format!("digit_attached.{name}"),
            },
        })
}

fn terms_body(
    file: &super::parse::RuleFile,
    facts: &[super::parse::FactFile],
) -> Result<Matcher, PackError> {
    let (keys, _map) = term_keys(file, facts)?;
    let registry = built_in_guards(file)?;
    let guard = match &file.source.r#match.guard {
        Some(name) => Some(guard_id(file, name)?),
        None => None,
    };
    let body =
        TermsBody::try_new(&keys, guard, &registry).map_err(|error| lexicon_error(file, error))?;
    Ok(Matcher::Terms(body))
}

fn pattern_body(file: &super::parse::RuleFile) -> Result<Matcher, PackError> {
    let predicates = compile_predicates(file)?;
    let guard = match &file.source.r#match.guard {
        Some(name) => Some(guard_id(file, name)?),
        None => None,
    };
    let registry = built_in_guards(file)?;
    let pattern = file.source.r#match.pattern.as_deref().unwrap_or_default();
    let body = PatternBody::try_new(pattern, predicates, guard, &registry)
        .map_err(|error: PatternError| matcher_error(file, "match.pattern", error.to_string()))?;
    Ok(Matcher::Pattern(body))
}

fn built_in_guards(file: &super::parse::RuleFile) -> Result<GuardRegistry, PackError> {
    crate::r#match::guards::builtin()
        .map_err(|error| matcher_error(file, "match.guard", error.to_string()))
}

fn guard_body(file: &super::parse::RuleFile) -> Result<Matcher, PackError> {
    let registry = built_in_guards(file)?;
    let mut parts = Vec::new();
    let source = &file.source.r#match;
    if let Some(pattern) = source.pattern.as_deref().filter(|p| !p.trim().is_empty()) {
        let predicates = compile_predicates(file)?;
        parts.push(
            PatternBody::try_new(pattern, predicates, None, &registry)
                .map_err(|error| matcher_error(file, "match.pattern", error.to_string()))?,
        );
    }
    for (index, exemption) in source.exemptions.iter().flatten().enumerate() {
        let field = format!("match.exemptions[{index}]");
        let predicates = compile_predicates_of(file, exemption.context.as_ref())?;
        parts.push(
            PatternBody::try_new(&exemption.pattern, predicates, None, &registry)
                .map_err(|error| matcher_error(file, &field, error.to_string()))?,
        );
    }
    let body = GuardBody::try_new(parts)
        .map_err(|error| matcher_error(file, "match", error.to_string()))?;
    Ok(Matcher::Guard(body))
}

fn compile_predicates_of(
    file: &super::parse::RuleFile,
    entries: Option<&Vec<super::rule_source::PredicateSource>>,
) -> Result<Vec<Predicate>, PackError> {
    let mut out = Vec::new();
    for (index, entry) in entries.into_iter().flatten().enumerate() {
        let field = format!("match.context[{index}]");
        let side = match entry.side {
            super::rule_source::SideName::Before => Side::Before,
            super::rule_source::SideName::After => Side::After,
        };
        let spec = predicate_spec(entry);
        let predicate = Predicate::try_new(side, spec)
            .map_err(|error| matcher_error(file, &field, error.to_string()))?;
        out.push(predicate);
    }
    Ok(out)
}

fn text_body(file: &super::parse::RuleFile) -> Result<Matcher, PackError> {
    let literal = file.source.r#match.text.as_deref().unwrap_or_default();
    let body = TextBody::try_new(literal).map_err(|error| lexicon_error(file, error))?;
    Ok(Matcher::Text(body))
}

fn pairing_body(file: &super::parse::RuleFile) -> Result<Matcher, PackError> {
    let skip = file.source.r#match.skip_english.unwrap_or(true);
    let mut bodies = Vec::new();
    for pair in file.source.r#match.pairs.iter().flatten() {
        let family = Family {
            open: pair.open,
            close: pair.close,
            neutral: pair.neutral.clone().unwrap_or_default(),
        };
        bodies.push(
            PairsBody::try_new(&pair.family, family, skip)
                .map_err(|error| matcher_error(file, "match.pairs", error.to_string()))?,
        );
    }
    let group = PairsGroup::try_new(bodies)
        .map_err(|error| matcher_error(file, "match.pairs", error.to_string()))?;
    Ok(Matcher::Pairs(group))
}

fn range_body(file: &super::parse::RuleFile) -> Result<Matcher, PackError> {
    let kinds: Vec<RangeKind> = file
        .source
        .r#match
        .kinds
        .iter()
        .flatten()
        .copied()
        .map(range_kind_of)
        .collect();
    let separators = file
        .source
        .r#match
        .separator
        .iter()
        .flatten()
        .copied()
        .collect();
    let body = RangeBody::try_new(
        kinds,
        separators,
        file.source.r#match.allow_percent.unwrap_or(false),
    )
    .map_err(|error| range_error(file, error))?;
    Ok(Matcher::Range(body))
}

pub(super) fn char_map(
    file: &super::parse::RuleFile,
    facts: &[super::parse::FactFile],
) -> Result<BTreeMap<char, char>, PackError> {
    let face =
        file.source.r#match.table.as_ref().ok_or_else(|| {
            matcher_error(file, "match.table", "the char face is absent".to_owned())
        })?;
    let raw: BTreeMap<String, String> = match face {
        CharFaceRef::Fact(name) => {
            fact_mappings(facts, &file.path, name, FactKind::Chars, "match.table")?
        }
        CharFaceRef::Inline(map) => map.clone(),
    };
    let mut map = BTreeMap::new();
    for (key, value) in raw {
        let (Some(from), Some(to)) = (first_char(&key), first_char(&value)) else {
            return Err(matcher_error(
                file,
                "match.table",
                "the char face carries a non-single-char entry".to_owned(),
            ));
        };
        map.insert(from, to);
    }
    Ok(map)
}

pub(super) fn term_keys(
    file: &super::parse::RuleFile,
    facts: &[super::parse::FactFile],
) -> Result<(Vec<String>, BTreeMap<String, String>), PackError> {
    let face =
        file.source.r#match.terms.as_ref().ok_or_else(|| {
            matcher_error(file, "match.terms", "the term face is absent".to_owned())
        })?;
    match face {
        TermsFaceRef::Fact(name) => {
            let map = fact_mappings(facts, &file.path, name, FactKind::Terms, "match.terms")?;
            Ok((map.keys().cloned().collect(), map))
        }
        TermsFaceRef::Inline(terms) => {
            let map = file
                .source
                .emit
                .as_ref()
                .and_then(|emit| emit.replacement_map.as_ref())
                .map(|map| {
                    map.iter()
                        .filter_map(|(key, target)| match target {
                            ReplacementTarget::Text(text) => Some((key.clone(), text.clone())),
                            ReplacementTarget::Pair { .. } => None,
                        })
                        .collect::<BTreeMap<String, String>>()
                })
                .unwrap_or_default();
            Ok((terms.clone(), map))
        }
    }
}

fn fact_mappings(
    facts: &[super::parse::FactFile],
    path: &str,
    name: &str,
    want: FactKind,
    field: &str,
) -> Result<BTreeMap<String, String>, PackError> {
    let fact = facts
        .iter()
        .find(|fact| fact.source.meta.name == name && fact.source.kind == want)
        .ok_or_else(|| PackError {
            file: path.to_owned(),
            field: field.to_owned(),
            failure: PackFailure::DanglingFace {
                name: name.to_owned(),
            },
        })?;
    Ok(fact.source.mappings.clone().unwrap_or_default())
}

fn compile_predicates(file: &super::parse::RuleFile) -> Result<Vec<Predicate>, PackError> {
    let mut out = Vec::new();
    for (index, entry) in file.source.r#match.context.iter().flatten().enumerate() {
        let field = format!("match.context[{index}]");
        let side = match entry.side {
            super::rule_source::SideName::Before => Side::Before,
            super::rule_source::SideName::After => Side::After,
        };
        let spec = predicate_spec(entry);
        let predicate = Predicate::try_new(side, spec)
            .map_err(|error| matcher_error(file, &field, error.to_string()))?;
        out.push(predicate);
    }
    Ok(out)
}

fn predicate_spec(entry: &super::rule_source::PredicateSource) -> PredicateSpec {
    let sheet = |name: &super::rule_source::SheetName| match name {
        super::rule_source::SheetName::Letter => CharSheet::Letter,
        super::rule_source::SheetName::Digit => CharSheet::Digit,
        super::rule_source::SheetName::Space => CharSheet::Space,
        super::rule_source::SheetName::AsciiPunct => CharSheet::AsciiPunct,
        super::rule_source::SheetName::Han => CharSheet::Han,
        super::rule_source::SheetName::CjkPunct => CharSheet::CjkPunct,
        super::rule_source::SheetName::Fullwidth => CharSheet::Fullwidth,
        super::rule_source::SheetName::Other => CharSheet::Other,
    };
    if let Some(name) = entry.accept {
        return PredicateSpec::AcceptSheet(sheet(&name));
    }
    if let Some(name) = entry.reject {
        return PredicateSpec::RejectSheet(sheet(&name));
    }
    if let Some(pattern) = &entry.accept_pattern {
        return PredicateSpec::AcceptPattern(pattern.clone());
    }
    PredicateSpec::RejectPattern(entry.reject_pattern.clone().unwrap_or_default())
}

fn guard_id(file: &super::parse::RuleFile, name: &str) -> Result<GuardId, PackError> {
    GuardId::parse(name).map_err(|error| matcher_error(file, "match.guard", error.to_string()))
}

fn range_kind_of(kind: RangeKindName) -> RangeKind {
    match kind {
        RangeKindName::NumericRange => RangeKind::NumericRange,
        RangeKindName::EmDashRange => RangeKind::EmDashRange,
        RangeKindName::DateRange => RangeKind::DateRange,
        RangeKindName::DatePartial => RangeKind::DatePartial,
        RangeKindName::FullDate => RangeKind::FullDate,
        RangeKindName::StandardNo => RangeKind::StandardNo,
        RangeKindName::PercentRange => RangeKind::PercentRange,
        RangeKindName::Time => RangeKind::Time,
        RangeKindName::FigureNo => RangeKind::FigureNo,
        RangeKindName::Ordinal => RangeKind::Ordinal,
        RangeKindName::MonthDay => RangeKind::MonthDay,
    }
}

fn lexicon_error(file: &super::parse::RuleFile, error: LexiconError) -> PackError {
    matcher_error(file, "match", error.to_string())
}

fn range_error(file: &super::parse::RuleFile, error: RangeError) -> PackError {
    matcher_error(file, "match", error.to_string())
}

fn matcher_error(file: &super::parse::RuleFile, field: &str, message: String) -> PackError {
    PackError {
        file: file.path.clone(),
        field: field.to_owned(),
        failure: PackFailure::Matcher { message },
    }
}
