//! 装载错误：一条错误答三问——哪份文件、哪个字段、什么毛病。文件与字段是
//! 错误的固定形状，装载链的每一步都按此填报，嵌入包损坏在运行期交回的第一
//! 手信息因此可以直接指到缺陷落点，不必再靠人读全文定位；毛病的类别是封闭
//! 枚举，消息只带规则号、文件名与字段名这类治理标识，不携带任何用例文本或
//! 语料正文。类别清单随装载链的校验面走，链条加一道校验这里就多一类，不放
//! 异常穿出装载边界。

use core::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileRefusal {
    TargetMismatch,
    ScopeMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackFailure {
    Budget {
        limit: usize,
        actual: usize,
    },
    Syntax {
        message: String,
    },
    UnknownField,
    Identity {
        expected: String,
    },
    GroupDirectory {
        directory: String,
    },
    ConfidenceReview {
        confidence: u8,
    },
    Duplicate,
    DanglingRule {
        reference: String,
    },
    DanglingFace {
        name: String,
    },
    ProfileRefusal {
        rule: String,
        reason: ProfileRefusal,
    },
    CyclicMapping {
        at: String,
    },
    EnableNonTrial {
        rule: String,
    },
    GuideMissing {
        rule: String,
    },
    FaceCount {
        face: String,
        count: usize,
    },
    AgentDefinition {
        count: usize,
    },
    Sheets {
        message: String,
    },
    Matcher {
        message: String,
    },
}

impl fmt::Display for PackFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Budget { limit, actual } => {
                write!(
                    f,
                    "length budget exceeded: {actual} bytes, limit is {limit}"
                )
            }
            Self::Syntax { message } => write!(f, "the pack file is malformed: {message}"),
            Self::UnknownField => write!(f, "the pack file carries a field the schema refuses"),
            Self::Identity { expected } => {
                write!(
                    f,
                    "the file identity disagrees with its content, expected {expected}"
                )
            }
            Self::GroupDirectory { directory } => write!(
                f,
                "the rule crosses its group: directory {directory} disagrees with the rule id"
            ),
            Self::ConfidenceReview { confidence } => write!(
                f,
                "confidence {confidence} sits below the review line; the rule must not be fixable"
            ),
            rest => cross_file(rest, f),
        }
    }
}

fn cross_file(failure: &PackFailure, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match failure {
        PackFailure::Duplicate => write!(f, "the pack carries two files of the same identity"),
        PackFailure::DanglingRule { reference } => {
            write!(f, "the referenced rule {reference} is not in the pack")
        }
        PackFailure::DanglingFace { name } => {
            write!(f, "the referenced fact face {name} is not in the pack")
        }
        PackFailure::ProfileRefusal { rule, reason } => write!(
            f,
            "the profile names rule {rule} outside its charter: {}",
            charter_axis(reason)
        ),
        PackFailure::CyclicMapping { at } => {
            write!(f, "the mapping loops back onto itself at {at}")
        }
        PackFailure::EnableNonTrial { rule } => {
            write!(
                f,
                "the enable list names rule {rule} which is not in trial status"
            )
        }
        PackFailure::GuideMissing { rule } => write!(
            f,
            "the rule {rule} reaches the popup semantic channel without a guide; \
             action wordings must be complete in both languages"
        ),
        PackFailure::FaceCount { face, count } => {
            write!(
                f,
                "the fact face {face} appears {count} times, expected exactly one"
            )
        }
        PackFailure::AgentDefinition { count } => {
            write!(
                f,
                "the pack carries {count} agent definitions, expected exactly one"
            )
        }
        PackFailure::Sheets { message } => write!(f, "the fact faces do not assemble: {message}"),
        PackFailure::Matcher { message } => {
            write!(f, "the match body does not compile: {message}")
        }
        _ => Ok(()),
    }
}

fn charter_axis(reason: &ProfileRefusal) -> &'static str {
    match reason {
        ProfileRefusal::TargetMismatch => "target language",
        ProfileRefusal::ScopeMismatch => "scope",
    }
}

impl std::error::Error for PackFailure {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackError {
    pub file: String,
    pub field: String,
    pub failure: PackFailure,
}

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.field.is_empty() {
            write!(f, "{}: {}", self.file, self.failure)
        } else {
            write!(f, "{} field {}: {}", self.file, self.field, self.failure)
        }
    }
}

impl std::error::Error for PackError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_display_names_file_field_and_cause() {
        let with_field = PackError {
            file: "rules/c2-punctuation/C2-022.punctuation.quote-straight.toml".to_owned(),
            field: "confidence".to_owned(),
            failure: PackFailure::ConfidenceReview { confidence: 70 },
        };
        assert!(with_field.to_string().contains("confidence"));
        assert!(with_field.to_string().contains("C2-022"));
        let whole_file = PackError {
            file: "facts/han_ranges.toml".to_owned(),
            field: String::new(),
            failure: PackFailure::FaceCount {
                face: "han_ranges".to_owned(),
                count: 2,
            },
        };
        assert!(whole_file.to_string().contains("han_ranges"));
        assert!(!whole_file.to_string().contains("field"));
    }

    #[test]
    fn budget_failure_reports_both_sides_of_the_bound() {
        let failure = PackFailure::Budget {
            limit: 256,
            actual: 512,
        };
        assert!(failure.to_string().contains("512"));
        assert!(failure.to_string().contains("256"));
    }

    #[test]
    fn profile_refusal_names_the_charter_axis() {
        let target = PackFailure::ProfileRefusal {
            rule: "C1-001.character.zero-width-space".to_owned(),
            reason: ProfileRefusal::TargetMismatch,
        };
        assert!(target.to_string().contains("target language"));
        let scope = PackFailure::ProfileRefusal {
            rule: "REF-001.refs.title".to_owned(),
            reason: ProfileRefusal::ScopeMismatch,
        };
        assert!(scope.to_string().contains("scope"));
    }
}
