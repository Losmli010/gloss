//! 大语言模型（LLM）任务服务（编排层）：意图定型 → 提示词渲染 → 流式转发 →
//! 契约修复轮 → 语言体例门。
//!
//! 文本输入先走一次大语言模型（LLM）分类（异常在分类模块内消化，恒有类别），
//! 图像输入固定映射图像解读并跳过分类。引擎错误（网络、
//! 鉴权、限流、格式模式、模态）一律不重试、原样上抛；契约违约走修复
//! 轮常量修复，耗尽后把原始文本交给调用方去降级；契约通过后跑第二道
//! 语言体例门：语义通道的诊断全部触发独立预算（三轮）的语言修复轮，行
//! 清单经修复件的请求构造聚合，每轮产物过验收判据——清零收工、改善采
//! 纳为新底座继续修、劣化丢弃这一轮、诊断没有减少即停；预算耗尽带清单
//! 降级，降级标识与已判得的违约清单随产物落缓存（契约无效直降的清单为
//! 空，界面批注照单渲染、不经重判；判定器与策略表在核心库同名顶层模块）。
//! 语言修复轮暗跑：轮内增量不进流式回调，界面留上一条回复靠修复标记提示，
//! 只有过了验收的产物随运行产出交付。语言修复轮数随运行产出交出，只进
//! 计数与日志，文本不出编排层。“零缓存零配置”：模型取自任务选项，查与写
//! 缓存及产物组装归调用方。
//! 评测不拼装编排内部：固定任务经任务服务的评测门面直跑任务段，
//! 返回生产交付值，逐轮原文经回调交出。

use std::sync::Arc;

use gloss_plumb::repair::{Assessment, Outcome, accept, build_request};

use crate::classify::{CLASSIFY_FALLBACK, classify};
use crate::lang_gate;
use crate::lang_gate::LangViolation;
use crate::log::{thread, warn};
use crate::model::{GlossError, Lang};
use crate::ports::{AiEngine, EngineRequest, TaskChunk, ThinkingMode};
use crate::prompt::{ChatMessage, PromptRegistry};
use crate::repair::{RepairLoop, RepairStage};
use crate::schema::{self, Violation};
use crate::task::{Task, TaskInput, TaskKind, TaskOptions};

const TASK_REPAIRS: u32 = 3;

const LANG_REPAIRS: u32 = 3;

const LANG_REPAIR_ROW_CAP: usize = 12;

const MAX_REPLY_BYTES: usize = 1024 * 1024;

const FINISH_CONTENT_FILTER: &str = "content_filter";

const CONTENT_FILTER_DIAGNOSTIC: &str = "reply stopped by the server content filter";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RepairPhase {
    Task,
    Language,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOutput {
    pub kind: TaskKind,
    pub raw: String,
    pub finish_reason: Option<String>,
    pub repairs: u32,
    pub lang_repairs: u32,
    pub lang_degraded: bool,
    pub lang_violations: Vec<LangViolation>,
}

pub struct AiTaskService {
    engine: Arc<dyn AiEngine>,
    prompts: PromptRegistry,
}

impl AiTaskService {
    pub fn new(engine: Arc<dyn AiEngine>) -> Self {
        Self {
            engine,
            prompts: PromptRegistry::new(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn run(
        &self,
        input: TaskInput,
        options: TaskOptions,
        mut on_classified: impl FnMut(TaskKind),
        on_chunk: impl FnMut(String),
        on_repair: impl FnMut(RepairPhase),
    ) -> Result<RunOutput, GlossError> {
        ensure_model(&options)?;

        let kind = match &input {
            TaskInput::Text { .. } => match classify(
                self.engine.as_ref(),
                &options.model,
                options.prompt_locale.unwrap_or_default(),
                &input,
            )
            .await
            {
                Ok(kind) => kind,
                Err(error) => {
                    warn!(
                        thread = thread::TOKIO,
                        error = %error,
                        "classification failed, falling back to the default kind"
                    );
                    CLASSIFY_FALLBACK
                }
            },
            TaskInput::Image { .. } => TaskKind::ImageExplain,
        };
        on_classified(kind);

        self.execute_task(
            Task::new(kind, input, options)?,
            on_chunk,
            on_repair,
            |_| {},
        )
        .await
    }

    pub async fn run_fixed_task(
        &self,
        task: Task,
        on_round: impl FnMut(&str),
    ) -> Result<RunOutput, GlossError> {
        ensure_model(task.options())?;
        self.execute_task(task, |_| {}, |_| {}, on_round).await
    }

    async fn execute_task(
        &self,
        task: Task,
        on_chunk: impl FnMut(String),
        on_repair: impl FnMut(RepairPhase),
        on_round: impl FnMut(&str),
    ) -> Result<RunOutput, GlossError> {
        let locale = task.options().prompt_locale.unwrap_or_default();
        let base = self.prompts.render(&task)?;
        run_task_rounds(
            TaskStage {
                engine: self.engine.as_ref(),
                prompts: &self.prompts,
                kind: task.kind(),
                base,
                model: &task.options().model,
                locale,
                input: task.input(),
                target: task
                    .options()
                    .target_lang
                    .unwrap_or(crate::prompt::DEFAULT_TARGET),
            },
            on_chunk,
            on_repair,
            on_round,
        )
        .await
    }
}

fn ensure_model(options: &TaskOptions) -> Result<(), GlossError> {
    if options.model.trim().is_empty() {
        return Err(GlossError::Config("empty model id".into()));
    }
    Ok(())
}

struct RoundReply {
    body: String,
    finish_reason: Option<String>,
    empty_completion: bool,
}

async fn collect_round(
    engine: &dyn AiEngine,
    request: EngineRequest,
    on_chunk: &mut impl FnMut(String),
) -> Result<RoundReply, GlossError> {
    let mut stream = engine.execute(request).await?;
    let mut body = String::new();
    let mut finish_reason = None;
    let mut empty_completion = false;
    while let Some(item) = std::future::poll_fn(|cx| stream.as_mut().poll_next(cx)).await {
        match item {
            Ok(TaskChunk::Delta(delta)) => {
                if body.len().saturating_add(delta.len()) > MAX_REPLY_BYTES {
                    return Err(GlossError::EngineResponse(
                        "streamed reply exceeds the size budget".into(),
                    ));
                }
                body.push_str(&delta);
                on_chunk(delta);
            }
            Ok(TaskChunk::Done {
                finish_reason: reason,
            }) => finish_reason = reason,
            Err(error) => {
                if body.is_empty() && matches!(error, GlossError::EmptyCompletion) {
                    empty_completion = true;
                    break;
                }
                return Err(error);
            }
        }
    }
    Ok(RoundReply {
        body,
        finish_reason,
        empty_completion,
    })
}

pub(crate) struct TaskStage<'a> {
    pub(crate) engine: &'a dyn AiEngine,
    pub(crate) prompts: &'a PromptRegistry,
    pub(crate) kind: TaskKind,
    pub(crate) base: Vec<ChatMessage>,
    pub(crate) model: &'a str,
    pub(crate) locale: crate::model::Locale,
    pub(crate) input: &'a TaskInput,
    pub(crate) target: Lang,
}

pub(crate) async fn run_task_rounds(
    TaskStage {
        engine,
        prompts,
        kind,
        base,
        model,
        locale,
        input,
        target,
    }: TaskStage<'_>,
    mut on_chunk: impl FnMut(String),
    mut on_repair: impl FnMut(RepairPhase),
    mut on_round: impl FnMut(&str),
) -> Result<RunOutput, GlossError> {
    let mut messages = base.clone();
    let mut repairs = RepairLoop::new(RepairStage::Task, TASK_REPAIRS);
    loop {
        let request = EngineRequest {
            messages,
            model: model.to_owned(),
            thinking: ThinkingMode::Follow,
        };
        let reply = collect_round(engine, request, &mut on_chunk).await?;
        on_round(&reply.body);
        if reply.finish_reason.as_deref() == Some(FINISH_CONTENT_FILTER) {
            return Err(GlossError::EngineResponse(CONTENT_FILTER_DIAGNOSTIC.into()));
        }

        let violation = task_violation(kind, &reply);
        let Some(violation) = violation else {
            let stage = LangStage {
                engine,
                prompts,
                kind,
                input,
                target,
                base: &base,
                model,
                locale,
                task_repairs: repairs.spent(),
            };
            return run_lang_rounds(stage, reply, on_repair, on_round).await;
        };
        let resend = (!matches!(violation, Violation::EmptyReply)).then_some(reply.body.as_str());
        let detail = schema::format_detail(violation, &reply.body);
        let Some(next) = repairs.next_round(&base, resend, violation, || {
            prompts.render_repair(locale, violation, detail)
        }) else {
            return Ok(RunOutput {
                kind,
                raw: reply.body,
                finish_reason: reply.finish_reason,
                repairs: repairs.spent(),
                lang_repairs: 0,
                lang_degraded: false,
                lang_violations: Vec::new(),
            });
        };
        messages = next;
        on_repair(RepairPhase::Task);
    }
}

fn task_violation(kind: TaskKind, reply: &RoundReply) -> Option<Violation> {
    if reply.empty_completion {
        return Some(Violation::EmptyReply);
    }
    schema::validate_task(kind, &reply.body).err()
}

pub(crate) struct LangStage<'a> {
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

struct RoundBase<'a> {
    items: Vec<gloss_plumb::repair::RequestItem<'a>>,
    named: Vec<gloss_plumb::repair::NamedDiagnostic>,
    findings: Vec<gloss_plumb::repair::NamedDiagnostic>,
    text: Vec<char>,
    external: Vec<gloss_plumb::core::span::Span>,
}

fn round_base(audit: &lang_gate::ReplyAudit) -> RoundBase<'_> {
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

async fn run_lang_rounds(
    stage: LangStage<'_>,
    mut reply: RoundReply,
    mut on_repair: impl FnMut(RepairPhase),
    mut on_round: impl FnMut(&str),
) -> Result<RunOutput, GlossError> {
    let mut repairs = RepairLoop::new(RepairStage::Lang, LANG_REPAIRS);
    let Some(mut audit) = reply_audit(&stage, &reply.body) else {
        warn_contract_invalid_reply();
        let spent = repairs.spent();
        return Ok(lang_output(&stage, reply, Vec::new(), true, spent));
    };
    if audit.violations.is_empty() {
        let spent = repairs.spent();
        return Ok(lang_output(&stage, reply, Vec::new(), false, spent));
    }
    let mut settled = None;
    loop {
        let base = round_base(&audit);
        let request = build_request(&base.items, LANG_REPAIR_ROW_CAP);
        let summary = LangViolation::summary(&audit.violations);
        let Some(next) = repairs.next_round(stage.base, Some(&reply.body), summary, || {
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
                settled = Some((round, after.violations, degraded));
                break;
            }
            RoundVerdict::Improved(after) => {
                reply = round;
                audit = after;
            }
            RoundVerdict::Broken | RoundVerdict::NoProgress => break,
            RoundVerdict::Shrunk => {}
        }
    }
    let spent = repairs.spent();
    let (reply, violations, degraded) = settled.unwrap_or((reply, audit.violations, true));
    Ok(lang_output(&stage, reply, violations, degraded, spent))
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

fn lang_output(
    stage: &LangStage<'_>,
    reply: RoundReply,
    violations: Vec<LangViolation>,
    degraded: bool,
    lang_repairs: u32,
) -> RunOutput {
    RunOutput {
        kind: stage.kind,
        raw: reply.body,
        finish_reason: reply.finish_reason,
        repairs: stage.task_repairs,
        lang_repairs,
        lang_degraded: degraded,
        lang_violations: violations,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use super::{AiEngine, AiTaskService, LANG_REPAIRS, RunOutput, TASK_REPAIRS};
    use crate::model::{GlossError, Lang};
    use crate::ports::{BoxFuture, EngineRequest, TaskChunk, TaskStream};
    use crate::prompt::{MessageContent, Role};
    use crate::stubs::engine::MockEngine;
    use crate::task::{Task, TaskInput, TaskKind, TaskOptions};

    fn make_service(engine: &MockEngine) -> (Arc<MockEngine>, AiTaskService) {
        let engine = Arc::new(engine.clone());
        let service = AiTaskService::new(Arc::clone(&engine) as Arc<dyn AiEngine>);
        (engine, service)
    }

    fn text_input(text: &str) -> TaskInput {
        TaskInput::Text { text: text.into() }
    }

    fn image_input() -> TaskInput {
        TaskInput::Image {
            png: Arc::from(&b"png"[..]),
        }
    }

    fn options() -> TaskOptions {
        TaskOptions {
            target_lang: Some(Lang::Zh),
            ..Default::default()
        }
    }

    fn delta(chunk: &str) -> Result<TaskChunk, GlossError> {
        Ok(TaskChunk::Delta(chunk.into()))
    }

    fn done(reason: &str) -> Result<TaskChunk, GlossError> {
        Ok(TaskChunk::Done {
            finish_reason: Some(reason.into()),
        })
    }

    fn message_texts(request: &EngineRequest) -> Vec<(Role, String)> {
        request
            .messages
            .iter()
            .map(|message| {
                let text = match &message.content {
                    MessageContent::Text(text) => text.clone(),
                    MessageContent::Parts(_) => String::new(),
                };
                (message.role, text)
            })
            .collect()
    }

    fn count_with_prefix(events: &[String], prefix: &str) -> usize {
        events
            .iter()
            .filter(|event| event.starts_with(prefix))
            .count()
    }

    fn assert_repair_instruction_wording(instruction: &str) {
        assert!(
            instruction.contains("回复不是裸 JSON 对象：NotJson——"),
            "the instruction rides the violation-level registry row (this prose reply has \
             no detail): {instruction}"
        );
        assert!(
            instruction.contains("违约清单如下") && instruction.contains("请逐条修正后"),
            "the shared skeleton (header and closing) frames the row: {instruction}"
        );
        assert!(
            !instruction.contains("{\"note\""),
            "the repair instruction no longer quotes a contract schema line: {instruction}"
        );
        assert!(
            !instruction.contains("MARKER-bad-reply"),
            "the instruction must not quote the bad reply: {instruction}"
        );
        assert!(
            !instruction.contains("empty reply"),
            "the wording matches the actual violation: {instruction}"
        );
    }

    struct DoneScript {
        deltas: Vec<String>,
        finish_reason: Option<String>,
    }

    impl AiEngine for DoneScript {
        fn execute(
            &self,
            _request: crate::ports::EngineRequest,
        ) -> BoxFuture<'static, Result<TaskStream, GlossError>> {
            let deltas = self.deltas.clone();
            let finish_reason = self.finish_reason.clone();
            Box::pin(async move {
                let items: Vec<Result<TaskChunk, GlossError>> = deltas
                    .into_iter()
                    .map(|delta| Ok(TaskChunk::Delta(delta)))
                    .chain(std::iter::once(Ok(TaskChunk::Done { finish_reason })))
                    .collect();
                Ok(Box::pin(futures::stream::iter(items)) as TaskStream)
            })
        }
    }

    #[tokio::test]
    async fn classified_kind_arrives_before_any_chunk() {
        let (_, service) = make_service(
            &MockEngine::new().with_chunks(vec![Ok("{\"note\":\"你".into()), Ok("好\"}".into())]),
        );
        let events = Arc::new(Mutex::new(Vec::<&'static str>::new()));
        let classified = Arc::clone(&events);
        let chunks = Arc::clone(&events);
        service
            .run(
                text_input("hello"),
                options(),
                move |kind| {
                    classified.lock().expect("events").push(match kind {
                        TaskKind::General => "classified:General",
                        other => panic!("unexpected kind {other:?}"),
                    });
                },
                move |delta| {
                    chunks.lock().expect("events").push("chunk");
                    let _ = delta;
                },
                |_| {},
            )
            .await
            .expect("run should succeed");
        let events = events.lock().expect("events");
        assert_eq!(events.first(), Some(&"classified:General"));
        assert_eq!(events.iter().filter(|event| **event == "chunk").count(), 2);
    }

    #[test]
    fn classify_request_failure_falls_back_without_retrying() {
        let _serial = crate::log::test_support::lock_dispatchers();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .expect("runtime should build");
        let line = (0..3)
            .find_map(|_| {
                let (engine, service) = make_service(
                    &MockEngine::new()
                        .with_execute_failure_once(GlossError::EngineRateLimited)
                        .with_chunks(vec![Ok("{\"note\":\"兜底产物\"}".into())]),
                );
                let logs = crate::log::capture(|| {
                    let output = rt
                        .block_on(service.run(
                            text_input("第一次划词"),
                            options(),
                            |_| {},
                            |_| {},
                            |_| {},
                        ))
                        .expect("the digest inside classify must let the task run");
                    assert_eq!(output.kind, TaskKind::General);
                });
                assert_eq!(
                    engine.call_count(),
                    2,
                    "the failed classify call is not retried: one classify + one task call"
                );
                logs.lines()
                    .find(|line| line.contains("classify request failed"))
                    .inspect(|line| {
                        assert!(
                            !line.contains("第一次划词"),
                            "the fallback warn must not carry the selection content: {line}"
                        );
                    })
                    .map(str::to_owned)
            })
            .is_some();
        assert!(line, "the fallback must leave a trace");
    }

    #[tokio::test]
    async fn raw_text_is_returned_verbatim() {
        let (_, service) = make_service(
            &MockEngine::new()
                .with_chunks(vec![Ok("{\"note\":\"光泽".into()), Ok("：注释\"}".into())]),
        );
        let output = service
            .run(text_input("gloss"), options(), |_| {}, |_| {}, |_| {})
            .await
            .expect("run should succeed");
        assert_eq!(output.raw, "{\"note\":\"光泽：注释\"}");
    }

    #[tokio::test]
    async fn run_fixed_task_hands_out_round_texts_and_returns_the_production_output() {
        let bad_reply = "整段散文，不是 JSON";
        let good_reply = "{\"note\":\"句译完成\",\"structured\":{\"examples\":[]}}";
        let (engine, service) = make_service(
            &MockEngine::new()
                .with_script_queue(vec![vec![delta(bad_reply)], vec![delta(good_reply)]]),
        );
        let rounds = Arc::new(Mutex::new(Vec::<String>::new()));
        let sink = Arc::clone(&rounds);
        let output = service
            .run_fixed_task(
                Task::new(
                    TaskKind::TranslateSentence,
                    text_input("hello"),
                    TaskOptions {
                        model: "m".into(),
                        ..options()
                    },
                )
                .expect("the test task is legal"),
                move |round| {
                    sink.lock().expect("rounds").push(round.to_owned());
                },
            )
            .await
            .expect("the fixed task should converge");
        assert_eq!(
            *rounds.lock().expect("rounds"),
            vec![bad_reply.to_owned(), good_reply.to_owned()],
            "every round's raw text rides the callback in order"
        );
        assert_eq!(output.kind, TaskKind::TranslateSentence);
        assert_eq!(output.repairs, 1);
        assert_eq!(output.raw, good_reply);
        assert_eq!(
            engine.call_count(),
            2,
            "two task rounds: the fixed task never classifies"
        );
    }

    #[tokio::test]
    async fn run_fixed_task_hands_out_language_repair_round_texts() {
        let first = r#"{"note":"中文word混在正文里。","structured":{"examples":[]}}"#;
        let second = r#"{"note":"中文词语混在正文里。","structured":{"examples":[]}}"#;
        let (engine, service) = make_service(
            &MockEngine::new().with_script_queue(vec![vec![delta(first)], vec![delta(second)]]),
        );
        let rounds = Arc::new(Mutex::new(Vec::<String>::new()));
        let sink = Arc::clone(&rounds);
        let output = service
            .run_fixed_task(
                Task::new(
                    TaskKind::TranslateSentence,
                    text_input("hello"),
                    TaskOptions {
                        model: "m".into(),
                        ..options()
                    },
                )
                .expect("the test task is legal"),
                move |round| {
                    sink.lock().expect("rounds").push(round.to_owned());
                },
            )
            .await
            .expect("the language repair should converge");
        assert_eq!(
            *rounds.lock().expect("rounds"),
            vec![first.to_owned(), second.to_owned()],
            "the language repair round's raw text rides the callback too"
        );
        assert_eq!(output.repairs, 0, "the language round is not a task repair");
        assert!(!output.lang_degraded);
        assert_eq!(engine.call_count(), 2);
    }

    #[tokio::test]
    async fn run_output_counts_entered_language_repair_rounds() {
        let (engine, service, _first, _second, _third) = two_improving_then_clearing_rounds();
        let output = service
            .run(image_input(), options(), |_| {}, |_| {}, |_| {})
            .await
            .expect("two improving rounds converge clean");
        assert_eq!(
            output.lang_repairs, 2,
            "the output counts the two entered language repair rounds"
        );
        assert_eq!(output.repairs, 0, "language rounds stay out of repairs");
        assert_eq!(engine.call_count(), 3);
    }

    #[tokio::test]
    async fn language_rounds_run_dark_without_forwarding_chunks() {
        let violating = r#"{"note":"中文word混在正文里。","structured":{"examples":[]}}"#;
        let cleared = r#"{"note":"中文词语混在正文里。","structured":{"examples":[]}}"#;
        let (engine, service) = make_service(
            &MockEngine::new()
                .with_script_queue(vec![vec![delta(violating)], vec![delta(cleared)]]),
        );
        let events = Arc::new(Mutex::new(Vec::<String>::new()));
        let chunk_sink = Arc::clone(&events);
        let phase_sink = Arc::clone(&events);
        let output = service
            .run(
                image_input(),
                options(),
                |_| {},
                move |delta| {
                    chunk_sink
                        .lock()
                        .expect("events")
                        .push(format!("chunk:{delta}"));
                },
                move |phase| {
                    phase_sink
                        .lock()
                        .expect("events")
                        .push(format!("repair:{phase:?}"));
                },
            )
            .await
            .expect("the dark language round should converge");
        let events = events.lock().expect("events");
        assert_eq!(
            *events,
            vec![format!("chunk:{violating}"), "repair:Language".to_owned(),],
            "the base reply streams first, the dark round emits only the language marker: {events:?}"
        );
        assert_eq!(output.raw, cleared, "the accepted round rides out");
        assert_eq!(output.lang_repairs, 1);
        assert_eq!(engine.call_count(), 2);
    }

    #[tokio::test]
    async fn run_fixed_task_blank_model_fails_before_the_engine() {
        let (engine, service) = make_service(&MockEngine::new());
        let task = Task::new(
            TaskKind::TranslateSentence,
            text_input("hello"),
            TaskOptions {
                model: "   ".into(),
                ..options()
            },
        )
        .expect("the test task is legal");
        assert!(matches!(
            service.run_fixed_task(task, |_| {}).await,
            Err(GlossError::Config(_))
        ));
        assert_eq!(engine.call_count(), 0);
    }

    #[tokio::test]
    async fn run_task_rounds_executes_a_fixed_kind_stream_without_classification() {
        let engine = Arc::new(MockEngine::new().with_script_queue(vec![
            vec![delta("整段散文，不是 JSON")],
            vec![delta(
                "{\"note\":\"句译完成\",\"structured\":{\"examples\":[]}}",
            )],
        ]));
        let registry = crate::prompt::PromptRegistry::new();
        let base = registry
            .render(
                &Task::new(TaskKind::TranslateSentence, text_input("hello"), options())
                    .expect("the test task is legal"),
            )
            .expect("render should pass the modality check");
        let task = Task::new(TaskKind::TranslateSentence, text_input("hello"), options())
            .expect("the test task is legal");
        let output = super::run_task_rounds(
            super::TaskStage {
                engine: engine.as_ref(),
                prompts: &registry,
                kind: TaskKind::TranslateSentence,
                base,
                model: "m",
                locale: crate::model::Locale::Zh,
                input: task.input(),
                target: Lang::Zh,
            },
            |_| {},
            |_| {},
            |_| {},
        )
        .await
        .expect("the repaired round should converge");
        assert_eq!(
            output.kind,
            TaskKind::TranslateSentence,
            "the kind is the caller's decision, never classified"
        );
        assert_eq!(output.repairs, 1);
        assert_eq!(
            output.raw,
            "{\"note\":\"句译完成\",\"structured\":{\"examples\":[]}}"
        );
        assert_eq!(
            engine.call_count(),
            2,
            "two task rounds: no classify call in front"
        );
    }

    #[tokio::test]
    async fn run_output_carries_the_server_finish_reason() {
        let service = AiTaskService::new(Arc::new(DoneScript {
            deltas: vec!["{\"note\":\"光".into(), "泽\"}".into()],
            finish_reason: Some("stop".into()),
        }));
        let output = service
            .run(text_input("gloss"), options(), |_| {}, |_| {}, |_| {})
            .await
            .expect("run should succeed");
        assert_eq!(output.raw, "{\"note\":\"光泽\"}");
        assert_eq!(output.finish_reason.as_deref(), Some("stop"));

        let service = AiTaskService::new(Arc::new(DoneScript {
            deltas: vec!["{\"note\":\"光".into(), "泽\"}".into()],
            finish_reason: Some("length".into()),
        }));
        let output = service
            .run(text_input("gloss"), options(), |_| {}, |_| {}, |_| {})
            .await
            .expect("run should succeed");
        assert_eq!(output.finish_reason.as_deref(), Some("length"));
        assert_eq!(
            output.repairs, 0,
            "a contract-valid reply never repairs, finish reason notwithstanding"
        );
    }

    #[tokio::test]
    async fn run_output_finish_reason_stays_none_without_a_done_marker() {
        let (_, service) =
            make_service(&MockEngine::new().with_chunks(vec![Ok("{\"note\":\"光泽\"}".into())]));
        let output = service
            .run(text_input("gloss"), options(), |_| {}, |_| {}, |_| {})
            .await
            .expect("run should succeed");
        assert_eq!(output.finish_reason, None);
    }

    #[tokio::test]
    async fn image_input_skips_classification_and_lands_on_image_explain() {
        let (engine, service) = make_service(
            &MockEngine::new().with_chunks(vec![Ok("{\"note\":\"图\"".into()), Ok("}".into())]),
        );
        let events = Arc::new(Mutex::new(Vec::<String>::new()));
        let classified = Arc::clone(&events);
        let chunks = Arc::clone(&events);
        let output = service
            .run(
                image_input(),
                options(),
                move |kind| {
                    classified
                        .lock()
                        .expect("events")
                        .push(format!("classified:{kind:?}"));
                },
                move |delta| {
                    chunks
                        .lock()
                        .expect("events")
                        .push(format!("chunk:{delta}"));
                },
                |_| {},
            )
            .await
            .expect("image task should run");
        assert_eq!(output.kind, TaskKind::ImageExplain);
        assert_eq!(output.raw, "{\"note\":\"图\"}");
        let events = events.lock().expect("events");
        assert_eq!(
            count_with_prefix(&events, "classified:"),
            1,
            "the fixed kind is reported exactly once: {events:?}"
        );
        assert_eq!(
            events.first().map(String::as_str),
            Some("classified:ImageExplain"),
            "the fixed kind precedes every chunk: {events:?}"
        );
        assert_eq!(count_with_prefix(&events, "chunk:"), 2);
        assert_eq!(
            engine.call_count(),
            1,
            "image input skips classification: one engine call in total"
        );
    }

    #[tokio::test]
    async fn blank_model_is_a_config_failure_before_the_engine() {
        let (engine, service) = make_service(&MockEngine::new());
        let options = TaskOptions {
            model: "   ".into(),
            ..Default::default()
        };
        assert!(matches!(
            service
                .run(text_input("hello"), options, |_| {}, |_| {}, |_| {})
                .await,
            Err(GlossError::Config(_))
        ));
        assert_eq!(engine.call_count(), 0);
    }

    #[tokio::test]
    async fn engine_failures_propagate_and_earlier_chunks_are_kept() {
        let (_, service) =
            make_service(&MockEngine::new().with_execute_failure(GlossError::EngineRateLimited));
        assert_eq!(
            service
                .run(text_input("gloss"), options(), |_| {}, |_| {}, |_| {})
                .await,
            Err(GlossError::EngineRateLimited),
            "the task-stage engine failure propagates as-is (classify digests its own)"
        );

        let (_, service) = make_service(
            &MockEngine::new().with_chunks(vec![Ok("半截".into()), Err(GlossError::EngineNetwork)]),
        );
        let mut seen = Vec::new();
        let result: Result<RunOutput, GlossError> = service
            .run(
                text_input("gloss"),
                options(),
                |_| {},
                |d| seen.push(d),
                |_| {},
            )
            .await;
        assert_eq!(result, Err(GlossError::EngineNetwork));
        assert_eq!(
            seen,
            vec!["半截"],
            "chunks before the failure are delivered"
        );
    }

    #[tokio::test]
    async fn a_contract_violation_repairs_with_the_bad_reply_in_the_history() {
        let bad_reply = "MARKER-bad-reply-7f3a 整段散文，不是 JSON";
        let good_reply = "{\"note\":\"图面有折线\",\"structured\":{\"examples\":[]}}";
        let (engine, service) = make_service(
            &MockEngine::new()
                .with_script_queue(vec![vec![delta(bad_reply)], vec![delta(good_reply)]]),
        );
        let repairs = Arc::new(Mutex::new(0u32));
        let repair_sink = Arc::clone(&repairs);
        let output = service
            .run(
                image_input(),
                options(),
                |_| {},
                |_| {},
                move |_phase| {
                    *repair_sink.lock().expect("repairs") += 1;
                },
            )
            .await
            .expect("the repaired round should converge");
        assert_eq!(output.repairs, 1);
        assert_eq!(output.raw, good_reply);
        assert_eq!(*repairs.lock().expect("repairs"), 1);
        assert_eq!(
            engine.call_count(),
            2,
            "one violated round + one repair round"
        );

        let requests = engine.recorded_requests();
        assert_eq!(requests[0].messages.len(), 2, "the first round is bare");
        let repair_roles: Vec<Role> = requests[1].messages.iter().map(|m| m.role).collect();
        assert_eq!(
            repair_roles,
            [Role::System, Role::User, Role::Assistant, Role::User],
            "repair conversation: [system][user][assistant][user]"
        );
        assert!(
            matches!(&requests[1].messages[1].content, MessageContent::Parts(_)),
            "the image rides the repair conversation again"
        );
        assert_eq!(
            message_texts(&requests[1])[2].1,
            bad_reply,
            "the bad reply rides as the assistant history"
        );
        let instruction = message_texts(&requests[1])[3].1.clone();
        assert_repair_instruction_wording(&instruction);
    }

    #[test]
    fn the_repair_round_warn_carries_the_category_and_round_only() {
        let _serial = crate::log::test_support::lock_dispatchers();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .expect("runtime should build");
        let bad_reply = "MARKER-选区与回复都不得出现在日志";
        let line = (0..3)
            .find_map(|_| {
                let (_, service) = make_service(&MockEngine::new().with_script_queue(vec![
                    vec![delta(bad_reply)],
                    vec![delta("{\"note\":\"图\"}")],
                ]));
                let logs = crate::log::capture(|| {
                    let output = rt
                        .block_on(service.run(image_input(), options(), |_| {}, |_| {}, |_| {}))
                        .expect("the repair should converge");
                    assert_eq!(output.repairs, 1);
                });
                logs.lines()
                    .find(|line| line.contains("task reply violated the contract"))
                    .inspect(|line| {
                        assert!(
                            !line.contains("MARKER"),
                            "the violation warn must not carry reply content: {line}"
                        );
                        assert!(
                            line.contains("reply is not a bare JSON object"),
                            "the warn carries the fixed category: {line}"
                        );
                        assert!(
                            line.contains("\"attempt\":1"),
                            "the warn carries the round number: {line}"
                        );
                    })
                    .map(str::to_owned)
            })
            .is_some();
        assert!(line, "the violated round must leave a trace");
    }

    #[tokio::test]
    async fn an_empty_reply_repairs_by_resending_without_an_assistant_turn() {
        let (engine, service) = make_service(
            &MockEngine::new()
                .with_script_queue(vec![Vec::new(), vec![delta("{\"note\":\"图\"}")]]),
        );
        let output = service
            .run(image_input(), options(), |_| {}, |_| {}, |_| {})
            .await
            .expect("the resent round should converge");
        assert_eq!(output.repairs, 1);
        assert_eq!(output.raw, "{\"note\":\"图\"}");
        let requests = engine.recorded_requests();
        assert_eq!(requests.len(), 2);
        let repair_roles: Vec<Role> = requests[1].messages.iter().map(|m| m.role).collect();
        assert_eq!(
            repair_roles,
            [Role::System, Role::User],
            "EmptyReply has nothing to repair: resend as-is, no assistant turn"
        );
    }

    #[tokio::test]
    async fn a_zero_increment_empty_completion_enters_the_repair_path() {
        let (engine, service) = make_service(&MockEngine::new().with_script_queue(vec![
            vec![Err(GlossError::EmptyCompletion)],
            vec![delta("{\"note\":\"图\"}")],
        ]));
        let output = service
            .run(image_input(), options(), |_| {}, |_| {}, |_| {})
            .await
            .expect("the empty completion must repair, not fail");
        assert_eq!(output.repairs, 1);
        assert_eq!(engine.call_count(), 2);
    }

    #[tokio::test]
    async fn task_repairs_are_budgeted_then_the_raw_reply_is_handed_over() {
        let bad_reply = "MARKER-still-violating";
        let (engine, service) =
            make_service(&MockEngine::new().with_script_queue(vec![vec![delta(bad_reply)]]));
        let repairs = Arc::new(Mutex::new(0u32));
        let repair_sink = Arc::clone(&repairs);
        let output = service
            .run(
                image_input(),
                options(),
                |_| {},
                |_| {},
                move |_phase| {
                    *repair_sink.lock().expect("repairs") += 1;
                },
            )
            .await
            .expect("exhausted repairs hand the raw reply over, not an error");
        assert_eq!(output.repairs, TASK_REPAIRS);
        assert_eq!(output.raw, bad_reply, "the last violating reply rides out");
        assert_eq!(*repairs.lock().expect("repairs"), TASK_REPAIRS);
        assert_eq!(
            engine.call_count(),
            1 + TASK_REPAIRS as usize,
            "one first round plus one round per repair"
        );
    }

    #[tokio::test]
    async fn task_stage_engine_errors_are_never_retried() {
        let (engine, service) =
            make_service(&MockEngine::new().with_execute_failure(GlossError::EngineNetwork));
        assert_eq!(
            service
                .run(image_input(), options(), |_| {}, |_| {}, |_| {})
                .await,
            Err(GlossError::EngineNetwork),
        );
        assert_eq!(engine.call_count(), 1, "engine errors are never repaired");

        let (_, service) = make_service(&MockEngine::new().with_chunks(vec![Err(
            GlossError::EngineResponse("unparsable stream chunk: x".into()),
        )]));
        assert!(
            matches!(
                service
                    .run(image_input(), options(), |_| {}, |_| {}, |_| {})
                    .await,
                Err(GlossError::EngineResponse(_))
            ),
            "a zero-increment protocol error is a request exception, not an EmptyReply"
        );
    }

    #[tokio::test]
    async fn a_content_filter_finish_fails_without_a_retry() {
        let (engine, service) = make_service(&MockEngine::new().with_script_queue(vec![vec![
            delta("{\"note\":\"被拦"),
            done("content_filter"),
        ]]));
        let result = service
            .run(image_input(), options(), |_| {}, |_| {}, |_| {})
            .await;
        match result {
            Err(GlossError::EngineResponse(detail)) => {
                assert_eq!(detail, "reply stopped by the server content filter");
            }
            other => panic!("expected a content filter failure, got {other:?}"),
        }
        assert_eq!(engine.call_count(), 1, "content filter is terminal");
    }

    #[tokio::test]
    async fn a_length_finish_repairs_without_a_truncation_hint() {
        let (engine, service) = make_service(&MockEngine::new().with_script_queue(vec![
            vec![delta("{\"note\":\"被截断"), done("length")],
            vec![
                delta("{\"note\":\"完整\",\"structured\":{\"examples\":[]}}"),
                done("stop"),
            ],
        ]));
        let output = service
            .run(image_input(), options(), |_| {}, |_| {}, |_| {})
            .await
            .expect("the truncated reply should repair like any other violation");
        assert_eq!(output.repairs, 1);
        assert_eq!(output.finish_reason.as_deref(), Some("stop"));
        let requests = engine.recorded_requests();
        assert_eq!(requests.len(), 2);
        let instruction = message_texts(&requests[1])[3].1.clone();
        assert!(
            !instruction.contains("输出被截断"),
            "the repair template has no truncation hint anymore: {instruction}"
        );
    }

    #[tokio::test]
    async fn a_fenced_reply_repairs_like_any_other_violation() {
        let (engine, service) = make_service(&MockEngine::new().with_script_queue(vec![
            vec![delta("```json\n{\"note\":\"围栏也违约\"}\n```")],
            vec![delta("{\"note\":\"图\"}")],
        ]));
        let output = service
            .run(image_input(), options(), |_| {}, |_| {}, |_| {})
            .await
            .expect("fenced output repairs like any other violation");
        assert_eq!(output.repairs, 1);
        assert_eq!(engine.call_count(), 2);
    }

    #[tokio::test]
    async fn an_oversized_stream_fails_instead_of_accumulating_without_bound() {
        let big = "x".repeat(4096);
        let deltas: Vec<Result<String, GlossError>> = (0..300).map(|_| Ok(big.clone())).collect();
        let (_, service) = make_service(&MockEngine::new().with_chunks(deltas));
        let mut forwarded = 0usize;
        let result = service
            .run(
                image_input(),
                options(),
                |_| {},
                |d| forwarded += d.len(),
                |_| {},
            )
            .await;
        assert!(
            matches!(result, Err(GlossError::EngineResponse(_))),
            "a runaway stream must fail, not accumulate without bound"
        );
        assert!(
            forwarded <= super::MAX_REPLY_BYTES,
            "forwarded bytes stay within the budget"
        );
    }

    #[tokio::test]
    async fn language_violations_repair_with_a_row_list_instruction() {
        let bad_reply = r#"{"note":"中文word混在正文里。","structured":{"examples":[]}}"#;
        let good_reply = r#"{"note":"中文词语混在正文里。","structured":{"examples":[]}}"#;
        let (engine, service) = make_service(
            &MockEngine::new()
                .with_script_queue(vec![vec![delta(bad_reply)], vec![delta(good_reply)]]),
        );
        let repairs = Arc::new(Mutex::new(0u32));
        let repair_sink = Arc::clone(&repairs);
        let output = service
            .run(
                image_input(),
                options(),
                |_| {},
                |_| {},
                move |_phase| {
                    *repair_sink.lock().expect("repairs") += 1;
                },
            )
            .await
            .expect("the language repair should converge");
        assert_eq!(
            output.repairs, 0,
            "the reply passes the format contract first try"
        );
        assert!(!output.lang_degraded);
        assert_eq!(output.raw, good_reply);
        assert_eq!(*repairs.lock().expect("repairs"), 1);
        assert_eq!(
            engine.call_count(),
            2,
            "one violated round + one language repair"
        );

        assert_language_repair_conversation(&engine.recorded_requests()[1]);
    }

    fn assert_language_repair_conversation(request: &crate::ports::EngineRequest) {
        assert_eq!(request.messages.len(), 4, "[system][user][assistant][user]");
        let roles: Vec<Role> = request.messages.iter().map(|m| m.role).collect();
        assert_eq!(
            roles,
            [Role::System, Role::User, Role::Assistant, Role::User],
            "language repair rides the same conversation shape"
        );
        let instruction = message_texts(request)[3].1.clone();
        assert!(
            instruction.contains("C5-034.mixed.bare-latin-annotate"),
            "the row list carries the plumb rule id: {instruction}"
        );
        assert!(
            instruction.contains("note："),
            "rows carry the field position: {instruction}"
        );
        assert!(
            !instruction.contains("中文word"),
            "the instruction carries positions and rule ids, never reply text: {instruction}"
        );
    }

    #[tokio::test]
    async fn an_advisory_only_violation_still_triggers_the_language_repair_round() {
        let bad_reply = r#"{"note":"他说：\"你好\"了。","structured":{"examples":[]}}"#;
        let good_reply = r#"{"note":"他说：“你好”了。","structured":{"examples":[]}}"#;
        let (engine, service) = make_service(
            &MockEngine::new()
                .with_script_queue(vec![vec![delta(bad_reply)], vec![delta(good_reply)]]),
        );
        let output = service
            .run(image_input(), options(), |_| {}, |_| {}, |_| {})
            .await
            .expect("the advised quote rule must still open a repair round");
        assert!(!output.lang_degraded);
        assert_eq!(output.raw, good_reply);
        assert_eq!(engine.call_count(), 2, "advised findings repair too");
        let instruction = message_texts(&engine.recorded_requests()[1])[3].1.clone();
        assert!(
            instruction.contains("C2-022.punctuation.quote-straight"),
            "the advised quote rule rides the row list with its guide: {instruction}"
        );
    }

    #[tokio::test]
    async fn a_language_round_fixing_only_named_spots_clears_in_one_round() {
        let bad_reply = r#"{"note":"中文word混在正文里。","structured":{"examples":[]}}"#;
        let good_reply = r#"{"note":"中文词语混在正文里。","structured":{"examples":[]}}"#;
        let (engine, service) = make_service(
            &MockEngine::new()
                .with_script_queue(vec![vec![delta(bad_reply)], vec![delta(good_reply)]]),
        );
        let output = service
            .run(image_input(), options(), |_| {}, |_| {}, |_| {})
            .await
            .expect("a clearing round delivers clean");
        assert!(!output.lang_degraded);
        assert!(output.lang_violations.is_empty(), "cleared means no list");
        assert_eq!(output.raw, good_reply);
        assert_eq!(engine.call_count(), 2);
    }

    fn two_improving_then_clearing_rounds()
    -> (Arc<MockEngine>, AiTaskService, String, String, String) {
        let first =
            r#"{"note":"中文word混着，好评👍再见了。","structured":{"examples":[]}}"#.to_owned();
        let second =
            r#"{"note":"中文word混着，好评再见了。","structured":{"examples":[]}}"#.to_owned();
        let third =
            r#"{"note":"中文词语混着，好评再见了。","structured":{"examples":[]}}"#.to_owned();
        let (engine, service) = make_service(&MockEngine::new().with_script_queue(vec![
            vec![delta(&first)],
            vec![delta(&second)],
            vec![delta(&third)],
        ]));
        (engine, service, first, second, third)
    }

    #[tokio::test]
    async fn a_partially_fixing_round_is_adopted_and_the_next_round_clears() {
        let (engine, service, _first, _second, third) = two_improving_then_clearing_rounds();
        let output = service
            .run(image_input(), options(), |_| {}, |_| {}, |_| {})
            .await
            .expect("two improving rounds converge clean");
        assert!(!output.lang_degraded);
        assert_eq!(output.raw, third, "the cleared round rides out");
        assert_eq!(
            engine.call_count(),
            3,
            "one violated round plus two repair rounds"
        );
    }

    #[tokio::test]
    async fn a_worse_but_shrinking_round_is_discarded_and_the_loop_continues() {
        let base = r#"{"note":"中文word混着，好评👍再见了。","structured":{"examples":[]}}"#;
        let stray = r#"{"note":"中文word混着，好评再见了呀。","structured":{"examples":[]}}"#;
        let clean = r#"{"note":"中文词语混着，好评再见了。","structured":{"examples":[]}}"#;
        let (engine, service) = make_service(&MockEngine::new().with_script_queue(vec![
            vec![delta(base)],
            vec![delta(stray)],
            vec![delta(clean)],
        ]));
        let output = service
            .run(image_input(), options(), |_| {}, |_| {}, |_| {})
            .await
            .expect("a discarded shrinking round keeps retrying within the budget");
        assert!(!output.lang_degraded);
        assert_eq!(
            output.raw, clean,
            "the discarded round's text never rides out; the retry clears on the base"
        );
        assert!(
            output.lang_violations.is_empty(),
            "the cleared retry leaves no violation list"
        );
        assert_eq!(
            engine.call_count(),
            3,
            "the shrink-only worse round is discarded and the loop retries the base"
        );
    }

    #[tokio::test]
    async fn a_round_that_grows_diagnostics_is_discarded_and_stops_on_the_base() {
        let base_reply = r#"{"note":"中文word混在正文里。","structured":{"examples":[]}}"#;
        let worse_reply = r#"{"note":"中文word混着，好评👍再见了。","structured":{"examples":[]}}"#;
        let (engine, service) = make_service(
            &MockEngine::new()
                .with_script_queue(vec![vec![delta(base_reply)], vec![delta(worse_reply)]]),
        );
        let output = service
            .run(image_input(), options(), |_| {}, |_| {}, |_| {})
            .await
            .expect("a worse round degrades instead of failing");
        assert!(
            output.lang_degraded,
            "a discarded round hands the base reply over degraded"
        );
        assert_eq!(
            output.raw, base_reply,
            "the worse round never replaces the base reply"
        );
        assert!(
            output
                .lang_violations
                .iter()
                .any(|violation| violation.category.rule_id() == "ForeignRun"),
            "the judged rules ride the degraded list: {:?}",
            output.lang_violations
        );
        assert_eq!(
            engine.call_count(),
            2,
            "the worse round stops the loop before the budget burns"
        );
    }

    #[tokio::test]
    async fn a_round_without_progress_keeps_the_base_and_degrades_early() {
        let base_reply = r#"{"note":"中文word混在正文里。","structured":{"examples":[]}}"#;
        let stale_reply = r#"{"note":"中文word混着呢。","structured":{"examples":[]}}"#;
        let (engine, service) = make_service(
            &MockEngine::new()
                .with_script_queue(vec![vec![delta(base_reply)], vec![delta(stale_reply)]]),
        );
        let output = service
            .run(image_input(), options(), |_| {}, |_| {}, |_| {})
            .await
            .expect("a no-progress round degrades instead of failing");
        assert!(output.lang_degraded);
        assert_eq!(
            output.raw, base_reply,
            "zero improvement keeps the original reply"
        );
        assert_eq!(
            output.lang_repairs, 1,
            "the no-progress stop still counts its entered round"
        );
        assert_eq!(
            engine.call_count(),
            2,
            "the loop stops at the no-progress round, saving the remaining budget"
        );
    }

    #[tokio::test]
    async fn a_worse_third_round_keeps_the_first_two_rounds_gains() {
        let base = r#"{"note":"中文word混着，好评👍，這是正文。","structured":{"examples":[]}}"#;
        let round_one = r#"{"note":"中文word混着，好评，這是正文。","structured":{"examples":[]}}"#;
        let round_two = r#"{"note":"中文word混着，好评，这是正文。","structured":{"examples":[]}}"#;
        let round_three =
            r#"{"note":"中文word混着，好评👍，这是正文。","structured":{"examples":[]}}"#;
        let (engine, service) = make_service(&MockEngine::new().with_script_queue(vec![
            vec![delta(base)],
            vec![delta(round_one)],
            vec![delta(round_two)],
            vec![delta(round_three)],
        ]));
        let output = service
            .run(image_input(), options(), |_| {}, |_| {}, |_| {})
            .await
            .expect("two adopted rounds survive a worse third round");
        assert!(output.lang_degraded);
        assert_eq!(
            output.raw, round_two,
            "the adopted base after two rounds rides out, the worse third never does"
        );
        assert!(
            output
                .lang_violations
                .iter()
                .any(|violation| violation.category.rule_id() == "ForeignRun"),
            "the remaining violations ride the degraded list: {:?}",
            output.lang_violations
        );
        assert_eq!(engine.call_count(), 4, "the budget covers three rounds");
    }

    #[tokio::test]
    async fn language_repairs_exhaust_the_budget_and_deliver_the_best_reply_degraded() {
        let base = r#"{"note":"中文word混着，好评👍，這是正文，正文里的,逗号。","structured":{"examples":[]}}"#;
        let round_one = r#"{"note":"中文word混着，好评，這是正文，正文里的,逗号。","structured":{"examples":[]}}"#;
        let round_two = r#"{"note":"中文word混着，好评，这是正文，正文里的,逗号。","structured":{"examples":[]}}"#;
        let round_three = r#"{"note":"中文word混着，好评，这是正文，正文里的，逗号。","structured":{"examples":[]}}"#;
        let (engine, service) = make_service(&MockEngine::new().with_script_queue(vec![
            vec![delta(base)],
            vec![delta(round_one)],
            vec![delta(round_two)],
            vec![delta(round_three)],
        ]));
        let output = service
            .run(image_input(), options(), |_| {}, |_| {}, |_| {})
            .await
            .expect("exhausted language repairs hand the best reply over, not an error");
        assert_eq!(output.repairs, 0, "language rounds are not task repairs");
        assert_eq!(
            output.lang_repairs, LANG_REPAIRS,
            "the exhaustion path counts every entered round"
        );
        assert!(
            output.lang_degraded,
            "the budget is three rounds, then degrade with the list"
        );
        assert_eq!(
            output.raw, round_three,
            "the last adopted (improved) reply rides out"
        );
        assert!(
            output
                .lang_violations
                .iter()
                .any(|violation| violation.category.rule_id() == "ForeignRun"),
            "the remaining violation rides the degraded list: {:?}",
            output.lang_violations
        );
        assert_eq!(
            engine.call_count(),
            4,
            "one first round plus one round per budgeted repair"
        );
    }

    #[tokio::test]
    async fn contract_invalid_direct_degrade_delivers_an_empty_violation_list() {
        let stage = super::LangStage {
            engine: &MockEngine::new(),
            prompts: &crate::prompt::PromptRegistry::new(),
            kind: TaskKind::TranslateSentence,
            input: &image_input(),
            target: Lang::Zh,
            base: &[],
            model: "m",
            locale: crate::model::Locale::Zh,
            task_repairs: 0,
        };
        let reply = super::RoundReply {
            body: "MARKER-契约无效的直降回复，不是 JSON".into(),
            finish_reason: Some("stop".into()),
            empty_completion: false,
        };
        let output = super::run_lang_rounds(stage, reply, |_| {}, |_| {})
            .await
            .expect("the direct degrade hands the reply over, not an error");
        assert!(output.lang_degraded);
        assert!(
            output.lang_violations.is_empty(),
            "the contract-invalid path carries no judged list (the reply never validated)"
        );
        assert_eq!(
            output.raw, "MARKER-契约无效的直降回复，不是 JSON",
            "the raw reply rides out verbatim"
        );
    }

    #[tokio::test]
    async fn a_contract_broken_language_repair_keeps_the_last_valid_reply() {
        let valid = r#"{"note":"中文word混在正文里。","structured":{"examples":[]}}"#;
        let (engine, service) = make_service(&MockEngine::new().with_script_queue(vec![
            vec![delta(valid)],
            vec![delta("MARKER-修复轮退化了，整段散文，不是 JSON")],
        ]));
        let output = service
            .run(image_input(), options(), |_| {}, |_| {}, |_| {})
            .await
            .expect("a broken repair round still delivers the last valid reply");
        assert!(output.lang_degraded);
        assert_eq!(
            output.raw, valid,
            "an unparseable repair reply never replaces the valid one"
        );
        assert_eq!(engine.call_count(), 2);
    }

    #[tokio::test]
    async fn cancellation_cuts_through_the_repair_round() {
        let engine = MockEngine::new()
            .with_chunk_delay(Duration::from_millis(150))
            .with_script_queue(vec![
                vec![delta("{\"note\":\"被截断")],
                vec![delta("{\"note\":\"完整\"}")],
            ]);
        let (_, service) = make_service(&engine);
        let repair_started = Arc::new(tokio::sync::Notify::new());
        let sink = Arc::clone(&repair_started);
        let mut run = std::pin::pin!(service.run(
            image_input(),
            options(),
            |_| {},
            |_| {},
            move |_phase| sink.notify_one(),
        ));
        let outcome = tokio::select! {
            _ = async {
                repair_started.notified().await;
            } => true,
            result = &mut run => {
                result.expect("the repair should converge without cancellation");
                false
            }
        };
        assert!(
            outcome,
            "the racing cancellation must win while the repair round streams"
        );
    }
}
