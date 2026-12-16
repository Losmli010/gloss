//! 回复审计：语言门判定与修复轮共用的逐字段审计记录。一次审计同时产出
//! 两样——显示违约清单（类别级，与判定入口的历史形状逐位一致），与修复
//! 件消费的发现记录（规则号、跨度、严重度、引导动作）：请求构造的行、
//! 验收判据的点名与前后比对、跨字段拼接视图都从同一条发现流派生。任务契
//! 约类检查（禁记号、括注成句、原文重合、记号未闭合）不在规范包内，没有
//! 规则号——它们以自有组号段之外的任务行标签参与行清单与验收点名，跨度
//! 记整段字段：任务契约的修正本来就不限位点，整段点名让此类修正过得了验
//! 收，越界改动仍被未点名段判据拦住。拼接视图按字段序（注、音标、例句）
//! 串接，跨度和外部区域随字段起点平移；同输入两次审计逐位相同。

use std::collections::BTreeMap;
use std::sync::OnceLock;

use gloss_plumb::core::ids::RuleId;
use gloss_plumb::core::span::Span;
use gloss_plumb::core::weight::Severity;
use gloss_plumb::engine::report::Finding;
use gloss_plumb::engine::{Field, Selection};
use gloss_plumb::repair::{NamedDiagnostic, RepairRow, RequestItem};

use crate::log::{thread, warn};
use crate::model::Lang;
use crate::task::{OutcomeStructured, TaskInput, TaskKind, TaskOutcome};

use super::containers;
use super::document;
use super::overlap;
use super::tables::{self, LangPolicy, TaskPolicy};
use super::violation::{LangCategory, LangField, LangViolation};

const MARKDOWN_LABEL: &str = "CUS-901.task.markdown-forbidden";
const SENTENCE_LABEL: &str = "CUS-902.task.sentence-in-parens";
const OVERLAP_LABEL: &str = "CUS-903.task.source-overlap";
const UNCLOSED_LABEL: &str = "CUS-904.task.container-unclosed";

#[derive(Debug, Clone)]
pub(crate) struct AuditFinding {
    pub(crate) rule: RuleId,
    pub(crate) span: Span,
    pub(crate) severity: Severity,
    pub(crate) action: Option<String>,
}

impl AuditFinding {
    fn of_engine(finding: &Finding) -> Self {
        Self {
            rule: finding.rule().clone(),
            span: finding.span(),
            severity: finding.severity(),
            action: finding.action().map(str::to_owned),
        }
    }

    fn of_task_contract(raw: &'static str, extent: usize) -> Option<Self> {
        let rule = pseudo_rule(raw)?;
        let span = Span::new(0, extent).ok()?;
        Some(Self {
            rule,
            span,
            severity: Severity::Error,
            action: None,
        })
    }

    fn named(&self, offset: usize) -> Option<NamedDiagnostic> {
        shift_span(self.span, offset).map(|span| NamedDiagnostic::new(self.rule.clone(), span))
    }
}

pub(crate) struct FieldAudit {
    pub(crate) field: LangField,
    pub(crate) chars: Vec<char>,
    pub(crate) external: Vec<Span>,
    pub(crate) findings: Vec<AuditFinding>,
    pub(crate) body: String,
}

pub(crate) struct ReplyAudit {
    pub(crate) fields: Vec<FieldAudit>,
    pub(crate) violations: Vec<LangViolation>,
    task_contract: Vec<(LangField, LangCategory)>,
}

impl ReplyAudit {
    #[cfg(test)]
    pub(crate) fn render_fixture(fields: Vec<FieldAudit>) -> Self {
        Self {
            fields,
            violations: Vec::new(),
            task_contract: Vec::new(),
        }
    }

    pub(crate) fn field_at(&self, index: usize) -> Option<LangField> {
        self.fields.get(index).map(|field| field.field)
    }

    pub(crate) fn request_items(&self) -> Vec<RequestItem<'_>> {
        let mut items = Vec::new();
        for (index, field) in self.fields.iter().enumerate() {
            for finding in &field.findings {
                items.push(RequestItem {
                    field: index,
                    rule: &finding.rule,
                    span: finding.span,
                    severity: finding.severity,
                    action: finding.action.as_deref(),
                });
            }
        }
        items
    }

    pub(crate) fn chars_joined(&self) -> Vec<char> {
        let mut joined = Vec::new();
        for field in &self.fields {
            joined.extend_from_slice(&field.chars);
        }
        joined
    }

    pub(crate) fn external_joined(&self) -> Vec<Span> {
        let mut joined = Vec::new();
        let mut offset = 0;
        for field in &self.fields {
            joined.extend(
                field
                    .external
                    .iter()
                    .filter_map(|&span| shift_span(span, offset)),
            );
            offset += field.chars.len();
        }
        joined
    }

    pub(crate) fn named_findings(&self) -> Vec<NamedDiagnostic> {
        let mut named = Vec::new();
        let mut offset = 0;
        for field in &self.fields {
            named.extend(
                field
                    .findings
                    .iter()
                    .filter_map(|finding| finding.named(offset)),
            );
            offset += field.chars.len();
        }
        named
    }

    pub(crate) fn named_of_rows(&self, rows: &[RepairRow<'_>]) -> Vec<NamedDiagnostic> {
        let mut named = Vec::new();
        for row in rows {
            let offset = self
                .fields
                .iter()
                .take(row.field.min(self.fields.len()))
                .map(|field| field.chars.len())
                .sum();
            named.extend(row.positions.iter().filter_map(|&span| {
                shift_span(span, offset).map(|span| NamedDiagnostic::new(row.rule.clone(), span))
            }));
        }
        named
    }

    fn name_task_contract_findings(&mut self) {
        let mut extras: Vec<(LangField, AuditFinding)> = Vec::new();
        for &(field, category) in &self.task_contract {
            let Some(raw) = pseudo_label_of(category) else {
                continue;
            };
            let Some(extent) = self
                .fields
                .iter()
                .find(|entry| entry.field == field)
                .map(|entry| entry.chars.len())
            else {
                continue;
            };
            let Some(finding) = AuditFinding::of_task_contract(raw, extent) else {
                continue;
            };
            extras.push((field, finding));
        }
        for field in self.fields.iter_mut() {
            field.findings.extend(
                extras
                    .iter()
                    .filter(|(key, _)| *key == field.field)
                    .map(|(_, finding)| finding.clone()),
            );
        }
    }

    fn record_task_contract(&mut self, field: LangField, category: LangCategory) {
        if !self.task_contract.contains(&(field, category)) {
            self.task_contract.push((field, category));
        }
    }
}

fn shift_span(span: Span, offset: usize) -> Option<Span> {
    Span::new(span.start() + offset, span.end() + offset).ok()
}

fn pseudo_label_of(category: LangCategory) -> Option<&'static str> {
    match category {
        LangCategory::MarkdownForbidden => Some(MARKDOWN_LABEL),
        LangCategory::SentenceInParens => Some(SENTENCE_LABEL),
        LangCategory::SourceOverlap => Some(OVERLAP_LABEL),
        LangCategory::UnclosedContainer => Some(UNCLOSED_LABEL),
        _ => None,
    }
}

fn pseudo_rule(raw: &'static str) -> Option<RuleId> {
    static PARSED: OnceLock<BTreeMap<&'static str, RuleId>> = OnceLock::new();
    let parsed = PARSED.get_or_init(|| {
        let mut parsed = BTreeMap::new();
        for raw in [
            MARKDOWN_LABEL,
            SENTENCE_LABEL,
            OVERLAP_LABEL,
            UNCLOSED_LABEL,
        ] {
            match RuleId::parse(raw) {
                Ok(rule) => {
                    parsed.insert(raw, rule);
                }
                Err(error) => warn!(
                    thread = thread::TOKIO,
                    label = raw,
                    error = %error,
                    "task contract row label failed to parse, its violations go unnamed in \
                     repair rounds"
                ),
            }
        }
        parsed
    });
    parsed.get(raw).cloned()
}

struct ScanCtx<'a> {
    kind: TaskKind,
    target: &'a Lang,
    lang: LangPolicy,
    task: TaskPolicy,
}

pub(crate) fn audit_reply(
    kind: TaskKind,
    target: &Lang,
    input: &TaskInput,
    outcome: &TaskOutcome,
) -> ReplyAudit {
    let ctx = ScanCtx {
        kind,
        target,
        lang: tables::lang_policy(target),
        task: tables::task_policy(kind),
    };
    let mut audit = ReplyAudit {
        fields: Vec::new(),
        violations: Vec::new(),
        task_contract: Vec::new(),
    };
    scan_field(&ctx, LangField::Note, &outcome.note, &mut audit);
    if let OutcomeStructured::WordCard {
        phonetic: Some(phonetic),
        ..
    } = &outcome.structured
    {
        scan_phonetic(target, phonetic, &mut audit);
    }
    for (index, example) in outcome.structured.examples().iter().enumerate() {
        scan_field(&ctx, LangField::Example(index), example, &mut audit);
    }
    if let TaskInput::Text { text } = input {
        let bodies: Vec<(LangField, String)> = audit
            .fields
            .iter()
            .map(|field| (field.field, field.body.clone()))
            .collect();
        let mut overlapped: Vec<LangViolation> = Vec::new();
        overlap::check_overlap(text, &bodies, &mut overlapped);
        for violation in overlapped {
            audit.record_task_contract(violation.field, violation.category);
            audit.violations.push(violation);
        }
    }
    audit.name_task_contract_findings();
    audit.violations.sort();
    audit.violations.dedup();
    audit
}

fn scan_field(ctx: &ScanCtx<'_>, field: LangField, raw: &str, audit: &mut ReplyAudit) {
    let (kind, target, lang, task) = (ctx.kind, ctx.target, &ctx.lang, &ctx.task);
    let document = document::parse_field(task.markdown_allowed, task.quote_container, target, raw);
    let chars: Vec<char> = raw.chars().collect();
    if document.markdown_forbidden {
        audit.record_task_contract(field, LangCategory::MarkdownForbidden);
        audit
            .violations
            .push(LangViolation::new(field, LangCategory::MarkdownForbidden));
    }
    if document::odd_markdown_pairs(task.markdown_allowed, raw) {
        audit.record_task_contract(field, LangCategory::UnclosedContainer);
        audit
            .violations
            .push(LangViolation::new(field, LangCategory::UnclosedContainer));
    }
    let mut findings = audit_engine_field(ctx, field, raw, &document, audit);
    let mask = document::mask_of(chars.len(), &document.external);
    let scan = containers::scan_containers(&chars, &mask, lang, task.quote_container);
    let contents: Vec<(usize, usize)> = scan
        .containers
        .iter()
        .map(|container| (container.open + 1, container.close - 1))
        .collect();
    if kind == TaskKind::TranslateSentence {
        sentence_parens(field, &chars, &scan, &document, audit);
    }
    let body = overlap_body(lang, task, &chars, &document, &contents);
    audit.fields.push(FieldAudit {
        field,
        external: document
            .external
            .iter()
            .filter_map(|&(start, end)| Span::new(start, end).ok())
            .collect(),
        findings: std::mem::take(&mut findings),
        chars,
        body,
    });
}

fn sentence_parens(
    field: LangField,
    chars: &[char],
    scan: &containers::Scan,
    document: &document::FieldDocument,
    audit: &mut ReplyAudit,
) {
    let before = audit.violations.len();
    for container in scan.containers.iter().filter(|c| !c.is_quote) {
        let direct = containers::subtract_math(
            &containers::direct_ranges(&scan.containers, container),
            &document.math,
        );
        containers::check_sentence_parens(field, chars, &direct, &mut audit.violations);
    }
    if audit.violations.len() > before {
        audit.record_task_contract(field, LangCategory::SentenceInParens);
    }
}

fn audit_engine_field(
    ctx: &ScanCtx<'_>,
    field: LangField,
    raw: &str,
    document: &document::FieldDocument,
    audit: &mut ReplyAudit,
) -> Vec<AuditFinding> {
    let Some(engine) = super::engine() else {
        return Vec::new();
    };
    let profile_id = tables::profile_id(ctx.kind, ctx.target);
    let Some(profile) = engine.profile(profile_id) else {
        warn!(
            thread = thread::TOKIO,
            profile = profile_id,
            "language gate profile is missing from the embedded pack, the field yields"
        );
        return Vec::new();
    };
    let field_view = Field::with_opaque(raw, &document.external).unwrap_or_else(|error| {
        warn!(
            thread = thread::TOKIO,
            error = %error,
            "language gate regions are ill-formed, the field yields"
        );
        Field::plain(raw)
    });
    let sel = Selection::field(
        super::target_lang(ctx.target),
        &profile.enabled,
        &profile.advised,
    );
    match engine.audit(&field_view, &sel) {
        Ok(findings) => {
            for finding in &findings {
                audit.violations.push(LangViolation::new(
                    field,
                    super::category_of(finding.rule().as_str()),
                ));
            }
            findings.iter().map(AuditFinding::of_engine).collect()
        }
        Err(error) => {
            warn!(
                thread = thread::TOKIO,
                error = %error,
                "language gate engine audit failed, the field yields without judgments"
            );
            Vec::new()
        }
    }
}

fn scan_phonetic(target: &Lang, phonetic: &str, audit: &mut ReplyAudit) {
    let Some(engine) = super::engine() else {
        return;
    };
    let Some(profile) = engine.profile(tables::PHONETIC_PROFILE) else {
        warn!(
            thread = thread::TOKIO,
            profile = tables::PHONETIC_PROFILE,
            "language gate phonetic profile is missing from the embedded pack, the field yields"
        );
        return;
    };
    let sel = Selection::field(
        super::target_lang(target),
        &profile.enabled,
        &profile.advised,
    );
    match engine.audit(&Field::plain(phonetic), &sel) {
        Ok(findings) if !findings.is_empty() => {
            audit.violations.push(LangViolation::new(
                LangField::Phonetic,
                LangCategory::PhoneticCharset,
            ));
            audit.fields.push(FieldAudit {
                field: LangField::Phonetic,
                chars: phonetic.chars().collect(),
                external: Vec::new(),
                findings: findings.iter().map(AuditFinding::of_engine).collect(),
                body: String::new(),
            });
        }
        Ok(_) => {}
        Err(error) => warn!(
            thread = thread::TOKIO,
            error = %error,
            "language gate phonetic audit failed, the field yields without judgments"
        ),
    }
}

fn overlap_body(
    lang: &LangPolicy,
    task: &TaskPolicy,
    chars: &[char],
    document: &document::FieldDocument,
    contents: &[(usize, usize)],
) -> String {
    let mut masked: Vec<(usize, usize)> = contents.to_vec();
    masked.extend(document.external.iter().copied());
    let ranges = super::body::body_ranges(chars.len(), &document.math, &masked);
    let body = super::body::BodyCheck {
        lang,
        task,
        field: LangField::Note,
        chars,
        ranges: &ranges,
    };
    let mut out = String::new();
    for &(start, end) in &ranges {
        for &c in chars.iter().take(end).skip(start) {
            if body.is_delimiter(c) {
                continue;
            }
            out.push(c);
        }
    }
    out
}
