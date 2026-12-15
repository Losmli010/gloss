//! 请求构造：诊断清单到修复请求行清单的纯折算。同一字段同一规则的多处命中
//! 并成一行，位置并列升序去重；行按严重度降序、首位位置升序排定，同级同位
//! 再按字段序与规则号字典序作全序；超过行数上限的行截去，交回截断标记，截
//! 断注措辞由宿主附上。行只携带位置、规则号与动作措辞，不携带任何文本；同
//! 输入两次构造逐位相同，行清单经点名展开直接喂给验收判据。

use super::accept::NamedDiagnostic;
use crate::core::ids::RuleId;
use crate::core::span::Span;
use crate::core::weight::Severity;
use crate::engine::report::Finding;

pub struct RequestItem<'a> {
    pub field: usize,
    pub rule: &'a RuleId,
    pub span: Span,
    pub severity: Severity,
    pub action: Option<&'a str>,
}

impl<'a> RequestItem<'a> {
    pub fn of_finding(field: usize, finding: &'a Finding) -> Self {
        Self {
            field,
            rule: finding.rule(),
            span: finding.span(),
            severity: finding.severity(),
            action: finding.action(),
        }
    }
}

pub struct RepairRow<'a> {
    pub field: usize,
    pub rule: &'a RuleId,
    pub positions: Vec<Span>,
    pub severity: Severity,
    pub action: Option<&'a str>,
}

pub struct RepairRequest<'a> {
    pub rows: Vec<RepairRow<'a>>,
    pub truncated: bool,
}

pub fn build_request<'a>(items: &'a [RequestItem<'a>], cap: usize) -> RepairRequest<'a> {
    let mut rows: Vec<RepairRow<'a>> = Vec::with_capacity(items.len());
    for item in items {
        let occupied = rows
            .iter_mut()
            .find(|row| row.field == item.field && row.rule == item.rule);
        match occupied {
            Some(row) => row.positions.push(item.span),
            None => rows.push(RepairRow {
                field: item.field,
                rule: item.rule,
                positions: vec![item.span],
                severity: item.severity,
                action: item.action,
            }),
        }
    }
    for row in &mut rows {
        row.positions.sort();
        row.positions.dedup();
    }
    rows.sort_by(|left, right| {
        right
            .severity
            .points()
            .cmp(&left.severity.points())
            .then_with(|| left.positions.first().cmp(&right.positions.first()))
            .then_with(|| left.field.cmp(&right.field))
            .then_with(|| left.rule.cmp(right.rule))
    });
    let truncated = rows.len() > cap;
    rows.truncate(cap);
    RepairRequest { rows, truncated }
}

pub fn named_positions(rows: &[RepairRow<'_>]) -> Vec<NamedDiagnostic> {
    let mut named = Vec::new();
    for row in rows {
        for &span in &row.positions {
            named.push(NamedDiagnostic::new(row.rule.clone(), span));
        }
    }
    named
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::weight::{Authority, Confidence};
    use crate::engine::rule::{CompiledConstraints, CompiledEmit, CompiledRule, Guide, Status};
    use crate::r#match::{CharsBody, Matcher, Scope, TargetLang};

    fn rule_id(raw: &str) -> RuleId {
        RuleId::parse(raw).unwrap_or_else(|error| panic!("fixture rule id must parse: {error}"))
    }

    fn span(start: usize, end: usize) -> Span {
        Span::new(start, end).unwrap_or_else(|error| panic!("fixture span must be valid: {error}"))
    }

    const SPACING: &str = "CUS-003.custom.pangu-spacing";
    const FOREIGN: &str = "CUS-005.custom.container-mixed";
    const QUOTE: &str = "C2-022.punctuation.quote-straight";

    fn item<'a>(field: usize, rule: &'a RuleId, span: Span, severity: Severity) -> RequestItem<'a> {
        RequestItem {
            field,
            rule,
            span,
            severity,
            action: Some("夹具动作"),
        }
    }

    #[derive(Debug, PartialEq, Eq)]
    struct RowShape {
        field: usize,
        rule: String,
        positions: Vec<(usize, usize)>,
    }

    fn rows_of(items: &[RequestItem<'_>]) -> Vec<RowShape> {
        build_request(items, usize::MAX)
            .rows
            .iter()
            .map(|row| RowShape {
                field: row.field,
                rule: row.rule.as_str().to_owned(),
                positions: row
                    .positions
                    .iter()
                    .map(|span| (span.start(), span.end()))
                    .collect(),
            })
            .collect()
    }

    fn fixture_finding(rule_raw: &str, start: usize, end: usize) -> Finding {
        let body = Matcher::Chars(
            CharsBody::try_new(&['　'], None, &Default::default())
                .unwrap_or_else(|error| panic!("fixture body must build: {error}")),
        );
        let rule = crate::r#match::Rule::try_new(
            rule_id(rule_raw),
            vec![TargetLang::Zh],
            Scope::Field,
            body,
        )
        .unwrap_or_else(|error| panic!("fixture rule must build: {error}"));
        let compiled = CompiledRule {
            rule,
            version: 1,
            name: "夹具规则".to_owned(),
            category: "character".to_owned(),
            status: Status::Active,
            severity: Severity::Warning,
            authority: Authority::B,
            confidence: Confidence::new(95)
                .unwrap_or_else(|error| panic!("fixture confidence must be valid: {error}")),
            auto_fixable: true,
            emit: CompiledEmit::None,
            constraints: CompiledConstraints::empty(),
            guide: Some(Guide {
                action_zh: "夹具动作".to_owned(),
                action_en: "fixture action".to_owned(),
            }),
            protects: Vec::new(),
            cases: Vec::new(),
        };
        Finding::report(&compiled, span(start, end), TargetLang::Zh, false)
    }

    #[test]
    fn same_field_same_rule_hits_merge_into_one_row_with_ascending_positions() {
        let spacing = rule_id(SPACING);
        let foreign = rule_id(FOREIGN);
        let items = [
            item(2, &spacing, span(7, 9), Severity::Warning),
            item(2, &foreign, span(1, 2), Severity::Error),
            item(2, &spacing, span(2, 3), Severity::Warning),
            item(0, &spacing, span(4, 5), Severity::Warning),
            item(2, &spacing, span(7, 9), Severity::Warning),
        ];
        assert_eq!(
            rows_of(&items),
            vec![
                RowShape {
                    field: 2,
                    rule: FOREIGN.to_owned(),
                    positions: vec![(1, 2)],
                },
                RowShape {
                    field: 2,
                    rule: SPACING.to_owned(),
                    positions: vec![(2, 3), (7, 9)],
                },
                RowShape {
                    field: 0,
                    rule: SPACING.to_owned(),
                    positions: vec![(4, 5)],
                },
            ],
            "same field and rule merge with sorted deduped positions, other fields and \
             rules keep their own rows"
        );
    }

    #[test]
    fn rows_sort_by_severity_desc_then_first_position_then_field_then_rule() {
        let spacing = rule_id(SPACING);
        let quote = rule_id(QUOTE);
        let foreign = rule_id(FOREIGN);
        let items = [
            item(1, &spacing, span(5, 6), Severity::Error),
            item(0, &spacing, span(2, 3), Severity::Warning),
            item(2, &quote, span(2, 4), Severity::Error),
            item(2, &foreign, span(2, 3), Severity::Error),
        ];
        assert_eq!(
            rows_of(&items),
            vec![
                RowShape {
                    field: 2,
                    rule: FOREIGN.to_owned(),
                    positions: vec![(2, 3)],
                },
                RowShape {
                    field: 2,
                    rule: QUOTE.to_owned(),
                    positions: vec![(2, 4)],
                },
                RowShape {
                    field: 1,
                    rule: SPACING.to_owned(),
                    positions: vec![(5, 6)],
                },
                RowShape {
                    field: 0,
                    rule: SPACING.to_owned(),
                    positions: vec![(2, 3)],
                },
            ],
            "errors lead, positions ascend, ties break by field order then rule id"
        );
    }

    #[test]
    fn capped_request_flags_truncation_and_drops_the_off_budget_rows() {
        let spacing = rule_id(SPACING);
        let quote = rule_id(QUOTE);
        let foreign = rule_id(FOREIGN);
        let items = [
            item(0, &spacing, span(1, 2), Severity::Info),
            item(0, &quote, span(3, 4), Severity::Warning),
            item(0, &foreign, span(5, 6), Severity::Error),
        ];
        let request = build_request(&items, 2);
        assert_eq!(request.rows.len(), 2, "the cap holds two rows");
        assert!(request.truncated, "the capped list carries the flag");
        assert_eq!(
            request
                .rows
                .iter()
                .map(|row| row.rule.as_str())
                .collect::<Vec<_>>(),
            vec![FOREIGN, QUOTE],
            "the highest sorted rows stay, the off-budget one is dropped"
        );
    }

    #[test]
    fn request_within_the_cap_carries_no_truncation_flag() {
        let spacing = rule_id(SPACING);
        let quote = rule_id(QUOTE);
        let items = [
            item(0, &spacing, span(1, 2), Severity::Warning),
            item(0, &quote, span(3, 4), Severity::Error),
        ];
        let request = build_request(&items, 2);
        assert_eq!(request.rows.len(), 2);
        assert!(!request.truncated);
    }

    #[test]
    fn empty_items_build_an_empty_untruncated_request() {
        let request = build_request(&[], 2);
        assert!(request.rows.is_empty());
        assert!(!request.truncated);
    }

    #[test]
    fn finding_projection_carries_field_rule_span_severity_and_action() {
        let finding = fixture_finding(SPACING, 2, 3);
        let item = RequestItem::of_finding(3, &finding);
        assert_eq!(item.field, 3);
        assert_eq!(item.rule.as_str(), SPACING);
        assert_eq!((item.span.start(), item.span.end()), (2, 3));
        assert_eq!(item.severity, Severity::Warning);
        assert_eq!(item.action, Some("夹具动作"));
    }

    #[test]
    fn named_positions_flatten_rows_into_rule_position_pairs() {
        let spacing = rule_id(SPACING);
        let foreign = rule_id(FOREIGN);
        let items = [
            item(1, &foreign, span(0, 2), Severity::Error),
            item(1, &spacing, span(4, 5), Severity::Warning),
            item(1, &spacing, span(7, 8), Severity::Warning),
        ];
        let request = build_request(&items, usize::MAX);
        let named = named_positions(&request.rows);
        let flattened: Vec<(String, usize, usize)> = named
            .iter()
            .map(|entry| {
                (
                    entry.rule.as_str().to_owned(),
                    entry.span.start(),
                    entry.span.end(),
                )
            })
            .collect();
        assert_eq!(
            flattened,
            vec![
                (FOREIGN.to_owned(), 0, 2),
                (SPACING.to_owned(), 4, 5),
                (SPACING.to_owned(), 7, 8),
            ],
            "every row position becomes one named diagnostic"
        );
    }
}
