//! 已编译：装载链的终点。编译环把校验环的产物装成引擎可执行的面——匹配段
//! 编译成匹配器（模式过线性门，写进环视或反向引用的规则装不进包）、事实表
//! 组装成字符归类底座、档案求出启用面、代理定义核恰一份、对原文算出包指
//! 纹。运行面类型（已编译的规则与档案）住闭环层（层方向：装载边界依赖闭
//! 环），本环只做装配；匹配体的编译住匹配体件（bodies），产出面的折算住产
//! 出件（emit），字符归类底座的组装住底座件（sheets），权重随定级四件折
//! 算、偏置由运行入口给。本层不写日志、不读时钟、不取随机数、不做输入输
//! 出，一切异常都是返回值。

use std::collections::BTreeMap;

use crate::core::ids::RuleId;
use crate::core::weight::{Authority, Confidence, Severity};
use crate::engine::rule::{
    Budget, CompiledConstraints, CompiledProfile, CompiledRule, Guide, RuleCase, Status,
    mechanical_channel,
};
use crate::engine::run::DEFAULT_MAX_ROUNDS;
use crate::r#match::{Rule, Scope, TargetLang};
use crate::scan::class::Sheets;

use super::bodies::compile_body;
use super::emit::compile_emit;
use super::error::{PackError, PackFailure};
use super::fact_source::FactKind;
use super::fingerprint::fingerprint;
use super::profile_source::{AutoApply, BudgetSource, target_of};
use super::rule_source::{AuthorityName, SeverityName};
use super::sheets::sheets;
use super::validate::ValidatedPack;

#[derive(Debug, Clone)]
pub struct CompiledPack {
    rules: Vec<CompiledRule>,
    profiles: Vec<CompiledProfile>,
    sheets: Sheets,
    sentence_finals: Vec<char>,
    agents: Vec<(String, String)>,
    fingerprint: u64,
}

impl CompiledPack {
    pub fn rules(&self) -> &[CompiledRule] {
        &self.rules
    }

    pub fn rule(&self, id: &RuleId) -> Option<&CompiledRule> {
        self.rules.iter().find(|rule| rule.rule.id() == id)
    }

    pub fn profiles(&self) -> &[CompiledProfile] {
        &self.profiles
    }

    pub fn sheets(&self) -> &Sheets {
        &self.sheets
    }

    pub fn sentence_finals(&self) -> &[char] {
        &self.sentence_finals
    }

    pub fn agent_definition(&self) -> Option<&(String, String)> {
        self.agents.first()
    }

    pub fn fingerprint(&self) -> u64 {
        self.fingerprint
    }
}

pub fn compile(validated: ValidatedPack) -> Result<CompiledPack, PackError> {
    let sheets = sheets(&validated.facts)?;
    let sentence_finals = sentence_finals(&validated.facts)?;
    let rules = compile_rules(&validated)?;
    let profiles = compile_profiles(&validated)?;
    let agents = agent_definitions(&validated)?;
    let fingerprint = fingerprint(&validated.texts);
    Ok(CompiledPack {
        rules,
        profiles,
        sheets,
        sentence_finals,
        agents,
        fingerprint,
    })
}

fn agent_definitions(validated: &ValidatedPack) -> Result<Vec<(String, String)>, PackError> {
    let agents = validated
        .agents
        .iter()
        .map(|(path, text)| (path.clone(), text.clone()))
        .collect::<Vec<_>>();
    if agents.len() != 1 {
        return Err(PackError {
            file: agents
                .first()
                .map(|(path, _)| path.clone())
                .unwrap_or_default(),
            field: String::new(),
            failure: PackFailure::AgentDefinition {
                count: agents.len(),
            },
        });
    }
    Ok(agents)
}

fn sentence_finals(facts: &[super::parse::FactFile]) -> Result<Vec<char>, PackError> {
    let fact = facts
        .iter()
        .find(|fact| {
            fact.source.meta.name == "sentence_finals" && fact.source.kind == FactKind::CharSets
        })
        .ok_or_else(|| PackError {
            file: String::new(),
            field: String::new(),
            failure: PackFailure::FaceCount {
                face: "sentence_finals".to_owned(),
                count: 0,
            },
        })?;
    let faces = fact.source.faces.as_ref().ok_or_else(|| PackError {
        file: fact.path.clone(),
        field: "faces".to_owned(),
        failure: PackFailure::FaceCount {
            face: "sentence_finals".to_owned(),
            count: 0,
        },
    })?;
    let face = faces.get("finals").ok_or_else(|| PackError {
        file: fact.path.clone(),
        field: "faces.finals".to_owned(),
        failure: PackFailure::DanglingFace {
            name: "sentence_finals.finals".to_owned(),
        },
    })?;
    Ok(face.chars().collect())
}

fn compile_rules(validated: &ValidatedPack) -> Result<Vec<CompiledRule>, PackError> {
    validated
        .rules
        .iter()
        .map(|file| compile_rule(file, &validated.facts))
        .collect()
}

fn compile_rule(
    file: &super::parse::RuleFile,
    facts: &[super::parse::FactFile],
) -> Result<CompiledRule, PackError> {
    let source = &file.source;
    let matcher = compile_body(file, facts)?;
    let id = RuleId::parse(&source.id).map_err(|error| PackError {
        file: file.path.clone(),
        field: "id".to_owned(),
        failure: PackFailure::Syntax {
            message: error.to_string(),
        },
    })?;
    let targets: Vec<TargetLang> = source.targets.iter().map(|t| target_of(*t)).collect();
    let scope = scope_of(source.scope);
    let rule = Rule::try_new(id, targets, scope, matcher).map_err(|error| PackError {
        file: file.path.clone(),
        field: "targets".to_owned(),
        failure: PackFailure::Syntax {
            message: error.to_string(),
        },
    })?;
    let confidence = Confidence::new(source.confidence).map_err(|error| PackError {
        file: file.path.clone(),
        field: "confidence".to_owned(),
        failure: PackFailure::Syntax {
            message: error.to_string(),
        },
    })?;
    let constraints = compile_constraints(file)?;
    let protects = compile_protects(file)?;
    Ok(CompiledRule {
        rule,
        version: source.version,
        name: source.name.clone(),
        category: source.category.clone(),
        status: source.status,
        severity: severity_of(source.severity),
        authority: authority_of(source.authority),
        confidence,
        auto_fixable: source.auto_fixable,
        emit: compile_emit(file, facts, &source.emit)?,
        constraints,
        guide: source.guide.clone().map(|g| Guide {
            action_zh: g.action_zh,
            action_en: g.action_en,
        }),
        protects,
        cases: cases_of(&source.tests),
    })
}

fn cases_of(tests: &[super::rule_source::CaseSource]) -> Vec<RuleCase> {
    tests
        .iter()
        .map(|case| RuleCase {
            name: case.name.clone(),
            input: case.input.clone(),
            expect: case.expect.clone(),
            expect_no_change: case.expect_no_change.unwrap_or(false),
            expect_diagnostics: case.expect_diagnostics,
            target_variant: case.target_variant.clone(),
        })
        .collect()
}

fn scope_of(scope: super::rule_source::ScopeName) -> Scope {
    match scope {
        super::rule_source::ScopeName::Field => Scope::Field,
        super::rule_source::ScopeName::Phonetic => Scope::Phonetic,
        super::rule_source::ScopeName::Document => Scope::Document,
        super::rule_source::ScopeName::Refs => Scope::Refs,
    }
}

fn severity_of(severity: SeverityName) -> Severity {
    match severity {
        SeverityName::Error => Severity::Error,
        SeverityName::Warning => Severity::Warning,
        SeverityName::Info => Severity::Info,
    }
}

fn authority_of(authority: AuthorityName) -> Authority {
    match authority {
        AuthorityName::A => Authority::A,
        AuthorityName::B => Authority::B,
        AuthorityName::C => Authority::C,
        AuthorityName::D => Authority::D,
        AuthorityName::E => Authority::E,
    }
}

fn forbid_error(file: &super::parse::RuleFile, message: String) -> PackError {
    PackError {
        file: file.path.clone(),
        field: "constraints.forbids".to_owned(),
        failure: PackFailure::Matcher { message },
    }
}

fn compile_constraints(file: &super::parse::RuleFile) -> Result<CompiledConstraints, PackError> {
    let source = file.source.constraints.as_ref();
    let forbids = source
        .and_then(|c| c.forbids.as_ref())
        .map(|peers| {
            peers
                .iter()
                .map(|peer| {
                    RuleId::parse(peer).map_err(|error| forbid_error(file, error.to_string()))
                })
                .collect::<Result<Vec<RuleId>, PackError>>()
        })
        .transpose()?
        .unwrap_or_default();
    Ok(CompiledConstraints {
        group: source
            .and_then(|c| c.group.clone())
            .filter(|g| !g.trim().is_empty()),
        avoids: source
            .and_then(|c| c.avoids.as_ref())
            .cloned()
            .unwrap_or_default(),
        within: source
            .and_then(|c| c.within.as_ref())
            .cloned()
            .unwrap_or_default(),
        forbids,
        max_span: source
            .and_then(|c| c.max_span)
            .and_then(|span| usize::try_from(span).ok()),
        fallback: file.source.fallback.unwrap_or(false),
    })
}

fn compile_protects(file: &super::parse::RuleFile) -> Result<Vec<RuleId>, PackError> {
    file.source
        .r#match
        .protects
        .iter()
        .flatten()
        .map(|peer| {
            RuleId::parse(peer).map_err(|error| PackError {
                file: file.path.clone(),
                field: "match.protects".to_owned(),
                failure: PackFailure::Syntax {
                    message: error.to_string(),
                },
            })
        })
        .collect()
}

fn compile_profiles(validated: &ValidatedPack) -> Result<Vec<CompiledProfile>, PackError> {
    validated
        .profiles
        .iter()
        .map(|profile| compile_profile(profile, &validated.rules))
        .collect()
}

fn compile_profile(
    profile: &super::parse::ProfileFile,
    rules: &[super::parse::RuleFile],
) -> Result<CompiledProfile, PackError> {
    let source = &profile.source;
    let target = source.target.map(target_of);
    let enables = source.enables.as_ref();
    let disables = source.disables.as_ref();
    let advises = source.advises.as_ref();
    let popup = source.id.starts_with("popup");
    let mut enabled = Vec::new();
    let mut advised = Vec::new();
    for rule in rules {
        let id = rule_id_of(rule)?;
        let in_target = covers_target(rule, target);
        let matches = in_target && source.scopes.contains(&rule.source.scope);
        let named = |list: Option<&BTreeMap<String, String>>| {
            list.is_some_and(|list| list.contains_key(rule.source.id.as_str()))
        };
        let base = matches
            && (rule.source.status == Status::Active
                || (rule.source.status == Status::Trial && named(enables)));
        if named(disables) || !base {
            continue;
        }
        if let Some(error) = guide_refusal(popup, rule, named(advises)) {
            return Err(error);
        }
        if named(advises) {
            advised.push(id);
        } else {
            enabled.push(id);
        }
    }
    let id = crate::core::ids::ProfileId::parse(&source.id).map_err(|error| PackError {
        file: profile.path.clone(),
        field: "id".to_owned(),
        failure: PackFailure::Syntax {
            message: error.to_string(),
        },
    })?;
    Ok(CompiledProfile {
        id,
        title: source.title.clone(),
        target,
        scopes: source.scopes.iter().map(|s| scope_of(*s)).collect(),
        threshold: threshold_of(source.auto_apply_min_authority),
        budget: source.budget.map(budget_of),
        enabled,
        advised,
    })
}

fn covers_target(rule: &super::parse::RuleFile, target: Option<TargetLang>) -> bool {
    match target {
        Some(profile_target) => rule
            .source
            .targets
            .iter()
            .any(|t| target_of(*t) == profile_target),
        None => true,
    }
}

fn rule_id_of(rule: &super::parse::RuleFile) -> Result<RuleId, PackError> {
    RuleId::parse(&rule.source.id).map_err(|error| PackError {
        file: rule.path.clone(),
        field: "id".to_owned(),
        failure: PackFailure::Syntax {
            message: error.to_string(),
        },
    })
}

fn guide_refusal(popup: bool, rule: &super::parse::RuleFile, advised: bool) -> Option<PackError> {
    if !(popup && semantic_channel(rule, advised) && rule.source.guide.is_none()) {
        return None;
    }
    Some(PackError {
        file: rule.path.clone(),
        field: "guide".to_owned(),
        failure: PackFailure::GuideMissing {
            rule: rule.source.id.clone(),
        },
    })
}

fn semantic_channel(rule: &super::parse::RuleFile, advised: bool) -> bool {
    let source = &rule.source;
    let has_normalize = source
        .emit
        .as_ref()
        .and_then(|emit| emit.normalize.as_ref())
        .is_some_and(|map| !map.is_empty());
    advised
        || !mechanical_channel(
            source.status,
            source.auto_fixable,
            authority_of(source.authority),
            has_normalize,
            Some(Authority::B),
        )
}

fn threshold_of(threshold: AutoApply) -> Option<Authority> {
    match threshold {
        AutoApply::Off => None,
        AutoApply::A => Some(Authority::A),
        AutoApply::B => Some(Authority::B),
        AutoApply::C => Some(Authority::C),
        AutoApply::D => Some(Authority::D),
        AutoApply::E => Some(Authority::E),
    }
}

fn budget_of(source: BudgetSource) -> Budget {
    Budget {
        max_rounds: source.max_rounds.unwrap_or(DEFAULT_MAX_ROUNDS),
        max_chars: source.max_chars.and_then(|cap| usize::try_from(cap).ok()),
    }
}
