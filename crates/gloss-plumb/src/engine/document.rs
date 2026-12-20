//! 整篇输入面与整篇审计入口：结构化输入（Structured）在字段之上带适配器送入的标题层级
//! 与区间（等长掩蔽的全文、外部区域随字段承载），标记语言本身不进引擎；整
//! 篇审计先验输入面（标记越界、乱序、重叠、零级交回类型化错误），再扫要素
//! 表，最后跑行内规则——整篇作用面的判定在要素序列匹配批次接入本入口，本
//! 批次不预造来源。整篇记录只审计：闭环（normalize）只对字段开放。

use crate::core::span::{Span, SpanError};
use crate::engine::field::Field;
use crate::engine::report::{Finding, order};
use crate::engine::run::{Engine, RunError, Selection};
use crate::r#match::EntryKind;
use crate::scan::document::{self, HeadingMark};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Structured {
    field: Field,
    headings: Vec<HeadingMark>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutError {
    Reversed {
        start: usize,
        end: usize,
    },
    BeyondEnd {
        end: usize,
        length: usize,
    },
    LevelZero {
        start: usize,
    },
    Unordered {
        previous: (usize, usize),
        next: (usize, usize),
    },
    Overlapping {
        previous: (usize, usize),
        next: (usize, usize),
    },
}

impl core::fmt::Display for LayoutError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Reversed { start, end } => {
                write!(f, "heading mark start {start} sits after its end {end}")
            }
            Self::BeyondEnd { end, length } => {
                write!(
                    f,
                    "heading mark end {end} is beyond the {length}-character document"
                )
            }
            Self::LevelZero { start } => {
                write!(
                    f,
                    "heading mark at {start} declares level 0; levels start at 1"
                )
            }
            Self::Unordered { previous, next } => write!(
                f,
                "heading marks are unordered: [{}, {}) comes after [{}, {})",
                next.0, next.1, previous.0, previous.1
            ),
            Self::Overlapping { previous, next } => write!(
                f,
                "heading marks overlap: [{}, {}) and [{}, {})",
                previous.0, previous.1, next.0, next.1
            ),
        }
    }
}

impl std::error::Error for LayoutError {}

impl Structured {
    pub fn plain(field: Field) -> Self {
        Self {
            field,
            headings: Vec::new(),
        }
    }

    pub fn with_headings(
        field: Field,
        headings: &[(usize, usize, u32)],
    ) -> Result<Self, LayoutError> {
        let length = field.chars().len();
        let mut built = Vec::with_capacity(headings.len());
        let mut previous: Option<Span> = None;
        for &(start, end, level) in headings {
            if start > end {
                return Err(LayoutError::Reversed { start, end });
            }
            if end > length {
                return Err(LayoutError::BeyondEnd { end, length });
            }
            if level == 0 {
                return Err(LayoutError::LevelZero { start });
            }
            let span = Span::new(start, end).map_err(|error| match error {
                SpanError::Reversed { .. } => LayoutError::Reversed { start, end },
            })?;
            if let Some(before) = previous {
                if span < before {
                    return Err(LayoutError::Unordered {
                        previous: (before.start(), before.end()),
                        next: (start, end),
                    });
                }
                if span.start() < before.end() {
                    return Err(LayoutError::Overlapping {
                        previous: (before.start(), before.end()),
                        next: (start, end),
                    });
                }
            }
            previous = Some(span);
            built.push(HeadingMark::new(span, level));
        }
        Ok(Self {
            field,
            headings: built,
        })
    }

    pub fn field(&self) -> &Field {
        &self.field
    }

    pub fn headings(&self) -> &[HeadingMark] {
        &self.headings
    }
}

impl Engine<'_> {
    pub fn audit_document(
        &self,
        doc: &Structured,
        sel: &Selection<'_>,
    ) -> Result<Vec<Finding>, RunError> {
        let field = doc.field();
        document::scan_document(field.chars(), field.external(), doc.headings())
            .map_err(RunError::Document)?;
        let round = self.round(field.chars(), field.external(), sel, None, EntryKind::Field)?;
        Ok(order(round.findings))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::core::ids::RuleId;
    use crate::core::weight::{Authority, Confidence, Severity};
    use crate::engine::rule::{CompiledConstraints, CompiledEmit, CompiledRule, Status};
    use crate::r#match::{CharsBody, Matcher, Rule, Scope, TargetLang};
    use crate::scan::class::Sheets;

    fn rule_id(raw: &str) -> RuleId {
        RuleId::parse(raw).unwrap_or_else(|error| panic!("fixture rule id must parse: {error}"))
    }

    fn percent_rule(raw: &str) -> CompiledRule {
        let rule = Rule::try_new(
            rule_id(raw),
            vec![TargetLang::Zh],
            Scope::Field,
            Matcher::Chars(
                CharsBody::try_new(&['％'], None, &Default::default())
                    .unwrap_or_else(|error| panic!("fixture body must build: {error}")),
            ),
        )
        .unwrap_or_else(|error| panic!("fixture rule must build: {error}"));
        let mut map = BTreeMap::new();
        map.insert('％', '%');
        CompiledRule {
            rule,
            version: 1,
            name: "fixture".to_owned(),
            category: "character".to_owned(),
            status: Status::Active,
            severity: Severity::Warning,
            authority: Authority::B,
            confidence: Confidence::new(95)
                .unwrap_or_else(|error| panic!("fixture confidence must be valid: {error}")),
            auto_fixable: true,
            emit: CompiledEmit::CharMap {
                map,
                pad_after: Vec::new(),
            },
            constraints: CompiledConstraints::empty(),
            guide: None,
            protects: Vec::new(),
            cases: Vec::new(),
        }
    }

    fn selection<'a>(enabled: &'a [RuleId]) -> Selection<'a> {
        Selection::field(TargetLang::Zh, enabled, &[], None)
    }

    #[test]
    fn document_audit_runs_inline_rules_over_the_whole_text() {
        let rules = vec![percent_rule("CUS-001.custom.a-percent")];
        let enabled = [rule_id("CUS-001.custom.a-percent")];
        let sel = selection(&enabled);
        let sheets = Sheets::minimal();
        let engine = Engine::new(&rules, &[], &sheets);
        let doc = Structured::plain(Field::plain("宽度％值"));
        let findings = engine
            .audit_document(&doc, &sel)
            .unwrap_or_else(|error| panic!("document audit must run: {error}"));
        assert_eq!(
            findings.len(),
            1,
            "the inline rule fires across the document"
        );
        assert_eq!((findings[0].start(), findings[0].end()), (2, 3));
    }

    #[test]
    fn document_audit_rejects_unvalidated_regions_with_a_document_error() {
        let sheets = Sheets::minimal();
        let engine = Engine::new(&[], &[], &sheets);
        let sel = selection(&[]);
        let mut field = Field::plain("甲乙");
        field.extend_external(vec![(1, 5)]);
        let doc = Structured::plain(field);
        let outcome = engine.audit_document(&doc, &sel);
        assert!(
            matches!(&outcome, Err(RunError::Document(error)) if error.to_string().contains("beyond")),
            "an unvalidated region is refused with a typed document error: {outcome:?}"
        );
    }

    #[test]
    fn structured_input_validates_heading_marks_and_plain_carries_none() {
        let field = Field::plain("第一章 总则\n第二章 分则\n");
        let reversed = Structured::with_headings(field.clone(), &[(6, 2, 1)]);
        assert!(matches!(reversed, Err(LayoutError::Reversed { .. })));
        let zero = Structured::with_headings(field.clone(), &[(0, 6, 0)]);
        assert!(matches!(zero, Err(LayoutError::LevelZero { .. })));
        let beyond = Structured::with_headings(field.clone(), &[(0, 99, 1)]);
        assert!(matches!(beyond, Err(LayoutError::BeyondEnd { .. })));
        let unordered = Structured::with_headings(field.clone(), &[(7, 13, 1), (0, 6, 1)]);
        assert!(matches!(unordered, Err(LayoutError::Unordered { .. })));
        let overlapping = Structured::with_headings(field.clone(), &[(0, 8, 1), (7, 13, 1)]);
        assert!(matches!(overlapping, Err(LayoutError::Overlapping { .. })));
        let message = LayoutError::LevelZero { start: 0 }.to_string();
        assert!(
            message.contains("levels start at 1"),
            "the message names the level bound: {message}"
        );
        let doc = Structured::with_headings(field, &[(0, 6, 1), (7, 13, 1)])
            .unwrap_or_else(|error| panic!("fixture marks must be valid: {error}"));
        assert_eq!(doc.headings().len(), 2);
        assert_eq!(doc.headings()[1].level(), 1);
        assert_eq!(doc.field().chars().len(), 14);
        assert!(Structured::plain(Field::plain("甲")).headings().is_empty());
    }
}
