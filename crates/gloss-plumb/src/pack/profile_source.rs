//! 档案文件的线格式：一份场景声明，只做四件事——声明目标语言、声明接受
//! 的作用面、开关规则、设机械通道门槛；档案里出现这四件事（外加身份与预
//! 算两件结构字段）之外的内容一律拒绝，不静默忽略，纪律随迁移来源照搬。
//! 开关规则三段清单逐条带缘由，缘由不许空；启用清单只收试验中的规则，点
//! 名的规则跨文件核对悬空与否归校验环。作用面的数据名与匹配层的封闭四面
//! 同名——设计样例把正文（prose）与文献（references）写作别名，装载层只
//! 认引擎的封闭集（正文即字段面，文献即文献面）。目标语言缺席即不限：音
//! 标档只认音标作用面，启用面不再按语言过滤，两种目标语言的音标字段共用
//! 一份档案。

use serde::Deserialize;

use super::error::{PackError, PackFailure};
use super::rule_source::{ScopeName, TargetName};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AutoApply {
    Off,
    #[serde(rename = "A")]
    A,
    #[serde(rename = "B")]
    B,
    #[serde(rename = "C")]
    C,
    #[serde(rename = "D")]
    D,
    #[serde(rename = "E")]
    E,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BudgetSource {
    pub max_rounds: Option<u32>,
    pub max_chars: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileSource {
    pub id: String,
    pub title: String,
    pub target: Option<TargetName>,
    pub scopes: Vec<ScopeName>,
    pub auto_apply_min_authority: AutoApply,
    pub budget: Option<BudgetSource>,
    pub disables: Option<std::collections::BTreeMap<String, String>>,
    pub advises: Option<std::collections::BTreeMap<String, String>>,
    pub enables: Option<std::collections::BTreeMap<String, String>>,
}

pub fn check_profile(path: &str, profile: &ProfileSource) -> Result<(), PackError> {
    identity(path, profile)?;
    if profile.title.trim().is_empty() {
        return Err(empty(path, "title"));
    }
    if profile.scopes.is_empty() {
        return Err(empty(path, "scopes"));
    }
    named_lists(path, profile)
}

fn identity(path: &str, profile: &ProfileSource) -> Result<(), PackError> {
    let stem = path.rsplit('/').next().unwrap_or(path);
    let stem = stem.strip_suffix(".toml").unwrap_or(stem);
    if stem != profile.id {
        return Err(PackError {
            file: path.to_owned(),
            field: "id".to_owned(),
            failure: PackFailure::Identity {
                expected: stem.to_owned(),
            },
        });
    }
    crate::core::ids::ProfileId::parse(&profile.id)
        .map(|_| ())
        .map_err(|error| PackError {
            file: path.to_owned(),
            field: "id".to_owned(),
            failure: PackFailure::Syntax {
                message: error.to_string(),
            },
        })
}

fn named_lists(path: &str, profile: &ProfileSource) -> Result<(), PackError> {
    for (field, list) in [
        ("disables", &profile.disables),
        ("advises", &profile.advises),
        ("enables", &profile.enables),
    ] {
        if let Some(list) = list
            && list.values().any(|reason| reason.trim().is_empty())
        {
            return Err(PackError {
                file: path.to_owned(),
                field: field.to_owned(),
                failure: PackFailure::Syntax {
                    message: "every named rule carries a reason".to_owned(),
                },
            });
        }
        if let Some(list) = list
            && list
                .keys()
                .any(|name| crate::core::ids::RuleId::parse(name).is_err())
        {
            return Err(PackError {
                file: path.to_owned(),
                field: field.to_owned(),
                failure: PackFailure::Syntax {
                    message: "every named rule carries a rule id".to_owned(),
                },
            });
        }
    }
    Ok(())
}

pub fn target_of(name: TargetName) -> crate::r#match::TargetLang {
    match name {
        TargetName::Zh => crate::r#match::TargetLang::Zh,
        TargetName::En => crate::r#match::TargetLang::En,
    }
}

fn empty(path: &str, field: &str) -> PackError {
    PackError {
        file: path.to_owned(),
        field: field.to_owned(),
        failure: PackFailure::Syntax {
            message: "the value must not be empty".to_owned(),
        },
    }
}
