//! 语言体例门段（编排层的第二段）：任务契约修复轮通过后，回复先过机械通
//! 道闭环（规范形随审计交付），剩余的语义通道诊断触发独立预算的语言修复
//! 轮——底稿取规范形（行位置随规范形文本），每轮产物过验收判据：清零收
//! 工、改善采纳为新底座、劣化丢弃、零改善即停；预算耗尽带清单降级。语言
//! 修复轮暗跑：轮内增量不进流式回调，逐轮原文经回调交出；轮数只进计数与
//! 日志，文本不出编排层。任务契约类违约恒对修正前的回复判定（先判后修的
//! 顺序不得颠倒）。判定与策略表在核心库同名顶层模块，本段只做轮次编排。

use gloss_plumb::repair::{Assessment, accept, build_request};

use crate::engine::{RepairPhase, RunOutput};
use crate::lang_gate;
use crate::lang_gate::LangViolation;
use crate::log::{thread, warn};
use crate::model::{GlossError, Lang};
use crate::ports::AiEngine;
use crate::ports::EngineRequest;
use crate::prompt::ChatMessage;
use crate::prompt::PromptRegistry;
use crate::repair::{RepairLoop, RepairStage};
use crate::schema;
use crate::task::{TaskInput, TaskKind};

use super::engine::{
    CONTENT_FILTER_DIAGNOSTIC, FINISH_CONTENT_FILTER, LANG_REPAIR_ROW_CAP, RoundReply,
    collect_round,
};
use crate::ports::ThinkingMode;
use gloss_plumb::repair::Outcome;

pub(super) const LANG_REPAIRS: u32 = 3;

pub(super) struct LangStage<'a> {
    pub engine: &'a dyn AiEngine,
    pub prompts: &'a PromptRegistry,
    pub kind: TaskKind,
    pub input: &'a TaskInput,
    pub target: Lang,
    pub base: &'a [ChatMessage],
    pub model: &'a str,
    pub locale: crate::model::Locale,
    pub task_repairs: u32,
}

pub(super) struct RoundBase<'a> {
    items: Vec<gloss_plumb::repair::RequestItem<'a>>,
    named: Vec<gloss_plumb::repair::NamedDiagnostic>,
    findings: Vec<gloss_plumb::repair::NamedDiagnostic>,
    text: Vec<char>,
    external: Vec<gloss_plumb::core::span::Span>,
}

pub(super) fn round_base(audit: &lang_gate::ReplyAudit) -> RoundBase<'_> {
    let items = audit.request_items();
    let named = {
        let request = build_request(&items, LANG_REPAIR_ROW_CAP);
        audit.named_of_rows(&request.rows)
    };
    RoundBase {
        items,
        named,
        findings: audit.named_findings(),
        text: audit.chars_joined(),
        external: audit.external_joined(),
    }
}

fn judge_round(base: &RoundBase<'_>, after: &lang_gate::ReplyAudit) -> Outcome {
    let verdict = accept(&Assessment {
        named: &base.named,
        before: &base.findings,
        after: &after.named_findings(),
        before_text: &base.text,
        after_text: &after.chars_joined(),
        before_external: &base.external,
        after_external: &after.external_joined(),
    });
    verdict.outcome
}

async fn collect_language_round(
    stage: &LangStage<'_>,
    messages: Vec<ChatMessage>,
    on_round: &mut impl FnMut(&str),
) -> Result<RoundReply, GlossError> {
    let request = EngineRequest {
        messages,
        model: stage.model.to_owned(),
        thinking: ThinkingMode::Follow,
    };
    let mut sink = |_: String| {};
    let round = collect_round(stage.engine, request, &mut sink).await?;
    on_round(&round.body);
    if round.finish_reason.as_deref() == Some(FINISH_CONTENT_FILTER) {
        return Err(GlossError::EngineResponse(CONTENT_FILTER_DIAGNOSTIC.into()));
    }
    Ok(round)
}

enum RoundVerdict {
    Cleared(lang_gate::ReplyAudit),
    Improved(lang_gate::ReplyAudit),
    Broken,
    NoProgress,
    Shrunk,
}

fn judge_language_round(
    stage: &LangStage<'_>,
    base: &RoundBase<'_>,
    round: &RoundReply,
) -> RoundVerdict {
    let Some(after) = reply_audit(stage, &round.body) else {
        warn_broken_repair_round();
        return RoundVerdict::Broken;
    };
    match judge_round(base, &after) {
        Outcome::Cleared => RoundVerdict::Cleared(after),
        Outcome::Improved => RoundVerdict::Improved(after),
        Outcome::Worse if after.named_findings().len() >= base.findings.len() => {
            warn_no_reduction();
            RoundVerdict::NoProgress
        }
        Outcome::Worse => RoundVerdict::Shrunk,
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "进入、轮转与结算是同一连续时序，拆开展示反而断开底稿与规范形的状态流"
)]
pub(super) async fn run_lang_rounds(
    stage: LangStage<'_>,
    mut reply: RoundReply,
    mut on_repair: impl FnMut(RepairPhase),
    mut on_round: impl FnMut(&str),
) -> Result<RunOutput, GlossError> {
    let mut repairs = RepairLoop::new(RepairStage::Lang, LANG_REPAIRS);
    let Some(mut audit) = reply_audit(&stage, &reply.body) else {
        warn_contract_invalid_reply();
        let spent = repairs.spent();
        return Ok(lang_output(&stage, reply, None, Vec::new(), true, spent));
    };
    let mut normalized = audit.normalized.take();
    if audit.violations.is_empty() {
        let spent = repairs.spent();
        return Ok(lang_output(
            &stage,
            reply,
            normalized,
            Vec::new(),
            false,
            spent,
        ));
    }
    let adopted = |normalized: &Option<String>, reply: &RoundReply| {
        normalized.clone().unwrap_or_else(|| reply.body.clone())
    };
    let mut working = adopted(&normalized, &reply);
    let mut settled = None;
    loop {
        let base = round_base(&audit);
        let request = build_request(&base.items, LANG_REPAIR_ROW_CAP);
        let summary = LangViolation::summary(&audit.violations);
        let Some(next) = repairs.next_round(stage.base, Some(&working), summary, || {
            stage
                .prompts
                .render_language_repair(stage.locale, &audit, &request)
        }) else {
            break;
        };
        on_repair(RepairPhase::Language);
        let round = collect_language_round(&stage, next, &mut on_round).await?;
        match judge_language_round(&stage, &base, &round) {
            RoundVerdict::Cleared(after) => {
                let degraded = !after.violations.is_empty();
                settled = Some((round, after.normalized, after.violations, degraded));
                break;
            }
            RoundVerdict::Improved(after) => {
                reply = round;
                audit = after;
                normalized = audit.normalized.take();
                working = adopted(&normalized, &reply);
            }
            RoundVerdict::Broken | RoundVerdict::NoProgress => break,
            RoundVerdict::Shrunk => {}
        }
    }
    let spent = repairs.spent();
    let (reply, normalized, violations, degraded) =
        settled.unwrap_or((reply, normalized, audit.violations, true));
    Ok(lang_output(
        &stage, reply, normalized, violations, degraded, spent,
    ))
}

fn warn_contract_invalid_reply() {
    warn!(
        thread = thread::TOKIO,
        "language gate saw a contract-invalid reply, delivering degraded"
    );
}

fn warn_broken_repair_round() {
    warn!(
        thread = thread::TOKIO,
        "language repair round broke the output contract, keeping the adopted reply"
    );
}

fn warn_no_reduction() {
    warn!(
        thread = thread::TOKIO,
        "language repair round did not reduce diagnostics, stopping"
    );
}

fn reply_audit(stage: &LangStage<'_>, reply: &str) -> Option<lang_gate::ReplyAudit> {
    let (note, structured) = schema::validate_task(stage.kind, reply).ok()?;
    let outcome = crate::task::TaskOutcome {
        kind: stage.kind,
        note,
        structured,
        degraded: false,
        lang_violations: Vec::new(),
    };
    Some(lang_gate::audit_reply(
        stage.kind,
        &stage.target,
        stage.input,
        &outcome,
    ))
}

#[allow(clippy::too_many_arguments, reason = "结算面六件一次交齐")]
pub(super) fn lang_output(
    stage: &LangStage<'_>,
    reply: RoundReply,
    normalized: Option<String>,
    violations: Vec<LangViolation>,
    degraded: bool,
    lang_repairs: u32,
) -> RunOutput {
    RunOutput {
        kind: stage.kind,
        raw: reply.body,
        normalized,
        finish_reason: reply.finish_reason,
        repairs: stage.task_repairs,
        lang_repairs,
        lang_degraded: degraded,
        lang_violations: violations,
    }
}
