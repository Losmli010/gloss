//! 已校验：装载链第三环。本环只做跨文件核对——每份文件自己就能判定的文
//! 法在解析环已判完，这里核对的是引用关系与登记约定：规则号、档案号、事
//! 实表名三处不许撞车；禁斥对端与档案点名必须指到包内的规则；档案点名的
//! 规则目标语言与作用面必须相称，启用清单只收试验中的规则；规则引用的事
//! 实表必须在包内且种类相称；规则落点目录与组号对应，规则不许跨组放；词
//! 表与字符面的映射不许成环。核对过的包带着两张索引走进编译环，编译环不
//! 再回头找文件。组目录与组号的对应表按迁移来源的实际规则号钉死——第五
//! 组的目录尾段与组词、文献组的目录尾段与组词都不逐字相同，对应关系以表
//! 为准，不做去前缀的盲拆。

use std::collections::BTreeMap;

use super::error::{PackError, PackFailure, ProfileRefusal};
use super::fact_source::FactKind;
use super::parse::{FactFile, ParsedPack, ProfileFile, RuleFile};
use super::rule_source::{CharFaceRef, Status, TermsFaceRef};

#[derive(Debug, Clone)]
pub struct ValidatedPack {
    pub rules: Vec<RuleFile>,
    pub facts: Vec<FactFile>,
    pub profiles: Vec<ProfileFile>,
    pub agents: Vec<(String, String)>,
    pub texts: Vec<(String, String)>,
    pub rule_index: BTreeMap<String, usize>,
    pub fact_index: BTreeMap<String, usize>,
}

pub fn validate(parsed: ParsedPack) -> Result<ValidatedPack, PackError> {
    duplicates(&parsed)?;
    let rule_index = rules_index(&parsed.rules);
    let fact_index = facts_index(&parsed.facts);
    for rule in &parsed.rules {
        group_directory(rule)?;
    }
    for fact in &parsed.facts {
        acyclic(fact)?;
    }
    for rule in &parsed.rules {
        face_reference(rule, &fact_index, &parsed.facts)?;
        forbidden_peers(rule, &rule_index)?;
        protected_peers(rule, &rule_index)?;
    }
    for profile in &parsed.profiles {
        named_rules(profile, &rule_index, &parsed.rules)?;
    }
    Ok(ValidatedPack {
        rules: parsed.rules,
        facts: parsed.facts,
        profiles: parsed.profiles,
        agents: parsed.agents,
        texts: parsed.texts,
        rule_index,
        fact_index,
    })
}

fn duplicates(parsed: &ParsedPack) -> Result<(), PackError> {
    let mut rule_ids = std::collections::BTreeSet::new();
    for rule in &parsed.rules {
        if !rule_ids.insert(rule.source.id.as_str()) {
            return Err(duplicate(&rule.path, "id"));
        }
    }
    let mut fact_names = std::collections::BTreeSet::new();
    for fact in &parsed.facts {
        if !fact_names.insert(fact.source.meta.name.as_str()) {
            return Err(duplicate(&fact.path, "meta.name"));
        }
    }
    let mut profile_ids = std::collections::BTreeSet::new();
    for profile in &parsed.profiles {
        if !profile_ids.insert(profile.source.id.as_str()) {
            return Err(duplicate(&profile.path, "id"));
        }
    }
    Ok(())
}

fn dangling(path: &str, field: &str, name: &str) -> PackError {
    PackError {
        file: path.to_owned(),
        field: field.to_owned(),
        failure: PackFailure::DanglingRule {
            reference: name.to_owned(),
        },
    }
}

fn duplicate(path: &str, field: &str) -> PackError {
    PackError {
        file: path.to_owned(),
        field: field.to_owned(),
        failure: PackFailure::Duplicate,
    }
}

fn rules_index(rules: &[RuleFile]) -> BTreeMap<String, usize> {
    rules
        .iter()
        .enumerate()
        .map(|(index, rule)| (rule.source.id.clone(), index))
        .collect()
}

fn facts_index(facts: &[FactFile]) -> BTreeMap<String, usize> {
    facts
        .iter()
        .enumerate()
        .map(|(index, fact)| (fact.source.meta.name.clone(), index))
        .collect()
}

fn group_directory(rule: &RuleFile) -> Result<(), PackError> {
    let directory = rule.path.split('/').nth(1).unwrap_or_default();
    let (group, word) = match directory {
        "c1-character" => ("C1", "character"),
        "c2-punctuation" => ("C2", "punctuation"),
        "c3-numeral" => ("C3", "numeral"),
        "c4-style" => ("C4", "style"),
        "c5-mixed-text" => ("C5", "mixed"),
        "ref-references" => ("REF", "refs"),
        "custom" => ("CUS", "custom"),
        _ => {
            return Err(PackError {
                file: rule.path.clone(),
                field: String::new(),
                failure: PackFailure::GroupDirectory {
                    directory: directory.to_owned(),
                },
            });
        }
    };
    let head = rule.source.id.split('.').next().unwrap_or_default();
    let id_group = head.split('-').next().unwrap_or_default();
    let id_word = rule.source.id.split('.').nth(1).unwrap_or_default();
    if id_group != group || id_word != word {
        return Err(PackError {
            file: rule.path.clone(),
            field: "id".to_owned(),
            failure: PackFailure::GroupDirectory {
                directory: format!("{directory} expects {group} with {word}"),
            },
        });
    }
    Ok(())
}

fn face_reference(
    rule: &RuleFile,
    fact_index: &BTreeMap<String, usize>,
    facts: &[FactFile],
) -> Result<(), PackError> {
    let complement_face = match rule.source.r#match.kind {
        super::rule_source::MatchKindName::Complement => rule.source.r#match.face.as_deref(),
        _ => None,
    };
    let (field, name, want) = match (
        &rule.source.r#match.table,
        &rule.source.r#match.terms,
        complement_face,
    ) {
        (Some(CharFaceRef::Fact(name)), _, _) => ("match.table", name.clone(), FactKind::Chars),
        (_, Some(TermsFaceRef::Fact(name)), _) => ("match.terms", name.clone(), FactKind::Terms),
        (None, None, Some(name)) => ("match.face", name.to_owned(), FactKind::CharSets),
        _ => return Ok(()),
    };
    let kind = fact_index
        .get(&name)
        .and_then(|index| facts.get(*index))
        .map(|fact| fact.source.kind);
    if kind != Some(want) {
        return Err(PackError {
            file: rule.path.clone(),
            field: field.to_owned(),
            failure: PackFailure::DanglingFace { name },
        });
    }
    Ok(())
}

fn forbidden_peers(rule: &RuleFile, rule_index: &BTreeMap<String, usize>) -> Result<(), PackError> {
    let Some(forbids) = rule
        .source
        .constraints
        .as_ref()
        .and_then(|constraints| constraints.forbids.as_ref())
    else {
        return Ok(());
    };
    for peer in forbids {
        if !rule_index.contains_key(peer) {
            return Err(PackError {
                file: rule.path.clone(),
                field: "constraints.forbids".to_owned(),
                failure: PackFailure::DanglingRule {
                    reference: peer.clone(),
                },
            });
        }
    }
    Ok(())
}

fn protected_peers(rule: &RuleFile, rule_index: &BTreeMap<String, usize>) -> Result<(), PackError> {
    let Some(protects) = rule.source.r#match.protects.as_ref() else {
        return Ok(());
    };
    for peer in protects {
        if !rule_index.contains_key(peer) {
            return Err(PackError {
                file: rule.path.clone(),
                field: "match.protects".to_owned(),
                failure: PackFailure::DanglingRule {
                    reference: peer.clone(),
                },
            });
        }
    }
    Ok(())
}

fn named_rules(
    profile: &ProfileFile,
    rule_index: &BTreeMap<String, usize>,
    rules: &[RuleFile],
) -> Result<(), PackError> {
    let source = &profile.source;
    let lists = [
        ("disables", source.disables.as_ref()),
        ("advises", source.advises.as_ref()),
        ("enables", source.enables.as_ref()),
    ];
    for (field, list) in lists {
        let Some(list) = list else { continue };
        for name in list.keys() {
            let rule = rule_index
                .get(name)
                .and_then(|index| rules.get(*index))
                .ok_or_else(|| dangling(&profile.path, field, name))?;
            charter(profile, rule, field)?;
            if field == "enables" && rule.source.status != Status::Trial {
                return Err(PackError {
                    file: profile.path.clone(),
                    field: field.to_owned(),
                    failure: PackFailure::EnableNonTrial { rule: name.clone() },
                });
            }
        }
    }
    Ok(())
}

fn charter(profile: &ProfileFile, rule: &RuleFile, field: &str) -> Result<(), PackError> {
    let covers = match profile.source.target.map(super::profile_source::target_of) {
        Some(target) => rule
            .source
            .targets
            .iter()
            .any(|t| super::profile_source::target_of(*t) == target),
        None => true,
    };
    if !covers {
        return Err(refusal(
            profile,
            field,
            &rule.source.id,
            ProfileRefusal::TargetMismatch,
        ));
    }
    if !profile.source.scopes.contains(&rule.source.scope) {
        return Err(refusal(
            profile,
            field,
            &rule.source.id,
            ProfileRefusal::ScopeMismatch,
        ));
    }
    Ok(())
}

fn refusal(path: &ProfileFile, field: &str, rule: &str, reason: ProfileRefusal) -> PackError {
    PackError {
        file: path.path.clone(),
        field: field.to_owned(),
        failure: PackFailure::ProfileRefusal {
            rule: rule.to_owned(),
            reason,
        },
    }
}

fn acyclic(fact: &FactFile) -> Result<(), PackError> {
    let Some(map) = &fact.source.mappings else {
        return Ok(());
    };
    for start in map.keys() {
        let mut seen = std::collections::BTreeSet::new();
        let mut at = Some(start.clone());
        while let Some(current) = at {
            if !seen.insert(current.clone()) {
                return Err(PackError {
                    file: fact.path.clone(),
                    field: "mappings".to_owned(),
                    failure: PackFailure::CyclicMapping { at: current },
                });
            }
            at = map.get(&current).cloned();
        }
    }
    Ok(())
}
