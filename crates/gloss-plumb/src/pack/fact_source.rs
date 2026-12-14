//! 事实表的线格式：一表一文件，表名即文件名。事实表按种类封闭——字符面
//! （一键一目标）、词表（一词一目标）、命名字符面（一面一名字符串）、汉
//! 字区段、弯引号对、括号对与单位符号；前两类被匹配段引用，后四类组装成
//! 字符归类的运行底座，装载期各恰有一份；命名字符面是集合类事实（允许
//! 面、附随面、判据面）的载体，随消费批次被装载期组合或补类。表体在本环
//! 只查自身形状——映射非空、键值为单字符、面名非空、面内字符无重、串非
//! 空、对端相异、符号非空——升序互斥与有序无重的组装契约归编译环与字符
//! 归类件；元数据的七个说明字段（名称、标题、来源、范围、明确不收、消费
//! 边界、维护约定）名称必填，其余随表落位时补全，说明只写在元数据字段
//! 里，头注释不复制。

use serde::Deserialize;

use super::error::{PackError, PackFailure};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactKind {
    Chars,
    Terms,
    CharSets,
    HanRanges,
    CurlyPair,
    BracketPairs,
    Units,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RangeFace {
    pub start: u32,
    pub end: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PairFace {
    pub open: char,
    pub close: char,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FactMeta {
    pub name: String,
    pub title: Option<String>,
    pub source: Option<String>,
    pub scope: Option<String>,
    pub exclude: Option<String>,
    pub consume: Option<String>,
    pub maintain: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FactSource {
    pub meta: FactMeta,
    pub kind: FactKind,
    pub mappings: Option<std::collections::BTreeMap<String, String>>,
    pub faces: Option<std::collections::BTreeMap<String, String>>,
    pub runs: Option<Vec<String>>,
    pub ranges: Option<Vec<RangeFace>>,
    pub open: Option<char>,
    pub close: Option<char>,
    pub pairs: Option<Vec<PairFace>>,
    pub symbols: Option<Vec<String>>,
}

pub fn check_fact(path: &str, fact: &FactSource) -> Result<(), PackError> {
    identity(path, fact)?;
    match fact.kind {
        FactKind::Chars | FactKind::Terms => mapping_shape(path, fact)?,
        FactKind::CharSets => charset_shape(path, fact)?,
        FactKind::HanRanges => range_shape(path, fact)?,
        FactKind::CurlyPair => curly_shape(path, fact)?,
        FactKind::BracketPairs => bracket_shape(path, fact)?,
        FactKind::Units => unit_shape(path, fact)?,
    }
    strays(path, fact)
}

fn identity(path: &str, fact: &FactSource) -> Result<(), PackError> {
    let stem = path.rsplit('/').next().unwrap_or(path);
    let stem = stem.strip_suffix(".toml").unwrap_or(stem);
    if stem != fact.meta.name {
        return Err(PackError {
            file: path.to_owned(),
            field: "meta.name".to_owned(),
            failure: PackFailure::Identity {
                expected: stem.to_owned(),
            },
        });
    }
    if fact.meta.name.trim().is_empty() {
        return Err(empty(path, "meta.name"));
    }
    Ok(())
}

fn mapping_shape(path: &str, fact: &FactSource) -> Result<(), PackError> {
    let Some(map) = &fact.mappings else {
        return Err(missing(path, "mappings", fact.kind));
    };
    if map.is_empty() {
        return Err(empty(path, "mappings"));
    }
    if fact.kind == FactKind::Chars
        && let Some((key, _)) = map
            .iter()
            .find(|(k, v)| single_char(k).is_none() || single_char(v).is_none())
    {
        return Err(PackError {
            file: path.to_owned(),
            field: "mappings".to_owned(),
            failure: PackFailure::Syntax {
                message: format!("the char face carries a non-single-char key or value: {key:?}"),
            },
        });
    }
    Ok(())
}

fn charset_shape(path: &str, fact: &FactSource) -> Result<(), PackError> {
    let has_faces = fact.faces.as_ref().is_some_and(|faces| !faces.is_empty());
    let has_runs = fact.runs.as_ref().is_some_and(|runs| !runs.is_empty());
    if !has_faces && !has_runs {
        return Err(PackError {
            file: path.to_owned(),
            field: "faces".to_owned(),
            failure: PackFailure::Syntax {
                message: "the char-set face must declare faces or runs".to_owned(),
            },
        });
    }
    if let Some(faces) = &fact.faces {
        for (name, face) in faces {
            if name.trim().is_empty() || face.is_empty() {
                return Err(PackError {
                    file: path.to_owned(),
                    field: "faces".to_owned(),
                    failure: PackFailure::Syntax {
                        message: format!("the char-set face {name:?} must not be empty"),
                    },
                });
            }
            let chars: Vec<char> = face.chars().collect();
            let mut seen = chars.clone();
            seen.sort_unstable();
            seen.dedup();
            if seen.len() != chars.len() {
                return Err(PackError {
                    file: path.to_owned(),
                    field: "faces".to_owned(),
                    failure: PackFailure::Syntax {
                        message: format!("the char-set face {name:?} repeats a symbol"),
                    },
                });
            }
        }
    }
    if let Some(runs) = &fact.runs
        && runs.iter().any(|run| run.trim().is_empty())
    {
        return Err(PackError {
            file: path.to_owned(),
            field: "runs".to_owned(),
            failure: PackFailure::Syntax {
                message: "the char-set face carries an empty run".to_owned(),
            },
        });
    }
    Ok(())
}

fn range_shape(path: &str, fact: &FactSource) -> Result<(), PackError> {
    let Some(ranges) = &fact.ranges else {
        return Err(missing(path, "ranges", fact.kind));
    };
    if ranges.is_empty() {
        return Err(empty(path, "ranges"));
    }
    Ok(())
}

fn curly_shape(path: &str, fact: &FactSource) -> Result<(), PackError> {
    let open = fact.open.ok_or_else(|| missing(path, "open", fact.kind))?;
    let close = fact
        .close
        .ok_or_else(|| missing(path, "close", fact.kind))?;
    if open == close {
        return Err(PackError {
            file: path.to_owned(),
            field: "open".to_owned(),
            failure: PackFailure::Syntax {
                message: "the curly pair collapses onto one glyph".to_owned(),
            },
        });
    }
    Ok(())
}

fn bracket_shape(path: &str, fact: &FactSource) -> Result<(), PackError> {
    let Some(pairs) = &fact.pairs else {
        return Err(missing(path, "pairs", fact.kind));
    };
    if pairs.is_empty() {
        return Err(empty(path, "pairs"));
    }
    if pairs.iter().any(|pair| pair.open == pair.close) {
        return Err(PackError {
            file: path.to_owned(),
            field: "pairs".to_owned(),
            failure: PackFailure::Syntax {
                message: "a bracket pair collapses onto one glyph".to_owned(),
            },
        });
    }
    Ok(())
}

fn unit_shape(path: &str, fact: &FactSource) -> Result<(), PackError> {
    let Some(symbols) = &fact.symbols else {
        return Err(missing(path, "symbols", fact.kind));
    };
    if symbols.iter().any(String::is_empty) {
        return Err(PackError {
            file: path.to_owned(),
            field: "symbols".to_owned(),
            failure: PackFailure::Syntax {
                message: "the unit face carries an empty symbol".to_owned(),
            },
        });
    }
    Ok(())
}

fn strays(path: &str, fact: &FactSource) -> Result<(), PackError> {
    let carried = [
        ("mappings", fact.mappings.is_some()),
        ("faces", fact.faces.is_some()),
        ("runs", fact.runs.is_some()),
        ("ranges", fact.ranges.is_some()),
        ("open", fact.open.is_some()),
        ("close", fact.close.is_some()),
        ("pairs", fact.pairs.is_some()),
        ("symbols", fact.symbols.is_some()),
    ];
    let kind = fact.kind;
    let belongs = |field: &str| match kind {
        FactKind::Chars | FactKind::Terms => field == "mappings",
        FactKind::CharSets => field == "faces" || field == "runs",
        FactKind::HanRanges => field == "ranges",
        FactKind::CurlyPair => field == "open" || field == "close",
        FactKind::BracketPairs => field == "pairs",
        FactKind::Units => field == "symbols",
    };
    if let Some((field, _)) = carried
        .into_iter()
        .find(|(field, carried)| *carried && !belongs(field))
    {
        return Err(PackError {
            file: path.to_owned(),
            field: field.to_owned(),
            failure: PackFailure::Syntax {
                message: "the field does not belong to this fact kind".to_owned(),
            },
        });
    }
    Ok(())
}

fn single_char(raw: &str) -> Option<char> {
    let mut chars = raw.chars();
    let head = chars.next()?;
    chars.next().is_none().then_some(head)
}

fn empty(path: &str, field: &str) -> PackError {
    PackError {
        file: path.to_owned(),
        field: field.to_owned(),
        failure: PackFailure::Syntax {
            message: "the face must not be empty".to_owned(),
        },
    }
}

fn missing(path: &str, field: &str, kind: FactKind) -> PackError {
    PackError {
        file: path.to_owned(),
        field: field.to_owned(),
        failure: PackFailure::Syntax {
            message: format!("the {kind:?} face must declare {field}"),
        },
    }
}
