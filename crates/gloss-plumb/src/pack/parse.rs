//! 已解析：装载链第二环。原文逐文件反序列化成线格式类型——数据结构即模式，
//! 未知字段由反序列化拒绝，封闭词表由派生枚举钉死；反序列化之后跑各文件类
//! 的本环文法（种类与字段相称、产出段相称、身份即文件名），任一不过即拒绝。
//! 代理定义的行文是散文数据，不进反序列化，按原文平移。本环只看单文件，跨
//! 文件的核对是下一环的事。原文随产物一并平移——指纹在编译环对原文计，原
//! 文是链上各环共同携带的凭据。

use serde::de::DeserializeOwned;

use super::error::{PackError, PackFailure};
use super::fact_source::{FactSource, check_fact};
use super::profile_source::{ProfileSource, check_profile};
use super::raw::RawPack;
use super::rule_shape::check_rule;
use super::rule_source::RuleSource;

#[derive(Debug, Clone)]
pub struct RuleFile {
    pub path: String,
    pub text: String,
    pub source: RuleSource,
}

#[derive(Debug, Clone)]
pub struct FactFile {
    pub path: String,
    pub text: String,
    pub source: FactSource,
}

#[derive(Debug, Clone)]
pub struct ProfileFile {
    pub path: String,
    pub text: String,
    pub source: ProfileSource,
}

#[derive(Debug, Clone)]
pub struct ParsedPack {
    pub rules: Vec<RuleFile>,
    pub facts: Vec<FactFile>,
    pub profiles: Vec<ProfileFile>,
    pub agents: Vec<(String, String)>,
    pub texts: Vec<(String, String)>,
}

pub fn parse(raw: RawPack) -> Result<ParsedPack, PackError> {
    let mut out = ParsedPack {
        rules: Vec::new(),
        facts: Vec::new(),
        profiles: Vec::new(),
        agents: Vec::new(),
        texts: Vec::new(),
    };
    for (path, text) in raw.into_files() {
        out.texts.push((path.clone(), text.clone()));
        match path.split('/').next().unwrap_or_default() {
            "rules" => {
                let source = decode::<RuleSource>(&path, &text)?;
                check_rule(&path, &source)?;
                out.rules.push(RuleFile {
                    path: path.clone(),
                    text,
                    source,
                });
            }
            "facts" => {
                let source = decode::<FactSource>(&path, &text)?;
                check_fact(&path, &source)?;
                out.facts.push(FactFile {
                    path: path.clone(),
                    text,
                    source,
                });
            }
            "profiles" => {
                let source = decode::<ProfileSource>(&path, &text)?;
                check_profile(&path, &source)?;
                out.profiles.push(ProfileFile {
                    path: path.clone(),
                    text,
                    source,
                });
            }
            "agents" => out.agents.push((path, text)),
            _ => return Err(path_error(&path)),
        }
    }
    Ok(out)
}

fn decode<T: DeserializeOwned>(path: &str, text: &str) -> Result<T, PackError> {
    toml::from_str(text).map_err(|error| syntax_error(path, &error.to_string()))
}

fn path_error(path: &str) -> PackError {
    PackError {
        file: path.to_owned(),
        field: String::new(),
        failure: PackFailure::Syntax {
            message: "the pack path is outside the three kinds".to_owned(),
        },
    }
}

fn syntax_error(path: &str, message: &str) -> PackError {
    match unknown_field(message) {
        Some(field) => PackError {
            file: path.to_owned(),
            field,
            failure: PackFailure::UnknownField,
        },
        None => PackError {
            file: path.to_owned(),
            field: String::new(),
            failure: PackFailure::Syntax {
                message: message.to_owned(),
            },
        },
    }
}

fn unknown_field(message: &str) -> Option<String> {
    const MARKER: &str = "unknown field `";
    let at = message.find(MARKER)? + MARKER.len();
    let rest = message.get(at..)?;
    let end = rest.find('`')?;
    rest.get(..end).map(str::to_owned)
}
