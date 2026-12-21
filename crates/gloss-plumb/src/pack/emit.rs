//! 产出面编译：按匹配种类折成引擎产出形态——模板随捕获、逐键映射随词表、
//! 成对映射随配对、多方案随范围与模式；只报的规则没有产出面。映射目标按种
//! 类分流：词表逐键目标取键面，产出段在场的取产出段的映射，产出段缺席且可
//! 修复的取事实表映射（键面即事实表），产出段缺席且不可修复是只报的词表，
//! 交回无产出面；配对家族目标取开闭对，形态不符的目标在解析环已拒，此处
//! 按种类折算不猜。

use std::collections::BTreeMap;

use crate::engine::rule::CompiledEmit;

use super::bodies::{char_map, term_keys};
use super::error::PackError;
use super::rule_source::{EmitSource, MatchKindName, ReplacementTarget};

pub(super) fn compile_emit(
    file: &super::parse::RuleFile,
    facts: &[super::parse::FactFile],
    emit: &Option<EmitSource>,
) -> Result<CompiledEmit, PackError> {
    match file.source.r#match.kind {
        MatchKindName::Chars => {
            let map = char_map(file, facts)?;
            Ok(CompiledEmit::CharMap {
                map,
                pad_after: file.source.r#match.pad_after.clone().unwrap_or_default(),
            })
        }
        MatchKindName::Text => match emit {
            Some(emit) => template_emit(emit),
            None => Ok(CompiledEmit::None),
        },
        MatchKindName::Terms => {
            if emit.is_none() && !file.source.auto_fixable {
                return Ok(CompiledEmit::None);
            }
            let (_, map) = term_keys(file, facts)?;
            Ok(CompiledEmit::KeyedMap { map })
        }
        MatchKindName::Pattern => match emit {
            Some(emit) => pattern_emit(emit),
            None => Ok(CompiledEmit::None),
        },
        MatchKindName::Pairing => match emit {
            Some(emit) => pair_emit(emit),
            None => Ok(CompiledEmit::None),
        },
        MatchKindName::Range => match emit {
            Some(emit) => variant_emit(emit),
            None => Ok(CompiledEmit::None),
        },
        MatchKindName::Complement
        | MatchKindName::Guard
        | MatchKindName::Sequence
        | MatchKindName::Tally
        | MatchKindName::Fields => Ok(CompiledEmit::None),
    }
}

fn template_emit(emit: &EmitSource) -> Result<CompiledEmit, PackError> {
    Ok(CompiledEmit::Template {
        replacement: emit.replacement.clone().unwrap_or_default(),
        normalize: emit.normalize.clone().unwrap_or_default(),
    })
}

fn pattern_emit(emit: &EmitSource) -> Result<CompiledEmit, PackError> {
    match (&emit.replacement, &emit.variants) {
        (Some(_), _) => template_emit(emit),
        (_, Some(variants)) => Ok(CompiledEmit::Variants {
            default: emit.default_variant.clone().unwrap_or_default(),
            prefer_by: emit.prefer_by,
            variants: variant_map(variants),
        }),
        (None, None) => Ok(CompiledEmit::None),
    }
}

fn pair_emit(emit: &EmitSource) -> Result<CompiledEmit, PackError> {
    let map = emit
        .replacement_map
        .as_ref()
        .map(pair_targets)
        .unwrap_or_default();
    Ok(CompiledEmit::PairMap {
        map,
        atomic: emit.pair_atomic.unwrap_or(false),
    })
}

fn variant_emit(emit: &EmitSource) -> Result<CompiledEmit, PackError> {
    let variants = emit
        .variants
        .as_ref()
        .map(|list| variant_map(list))
        .unwrap_or_default();
    Ok(CompiledEmit::Variants {
        default: emit.default_variant.clone().unwrap_or_default(),
        prefer_by: emit.prefer_by,
        variants,
    })
}

fn pair_targets(map: &BTreeMap<String, ReplacementTarget>) -> BTreeMap<String, (char, char)> {
    map.iter()
        .filter_map(|(name, target)| match target {
            ReplacementTarget::Pair { open, close } => Some((name.clone(), (*open, *close))),
            ReplacementTarget::Text(_) => None,
        })
        .collect()
}

fn variant_map(variants: &[super::rule_source::VariantSource]) -> BTreeMap<String, String> {
    variants
        .iter()
        .map(|variant| (variant.id.clone(), variant.replacement.clone()))
        .collect()
}
