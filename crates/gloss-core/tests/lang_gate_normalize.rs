//! 语言门机械通道的集成测试（第一层，进程内时序）：经公共判定入口与任务
//! 服务的产物面驱动，嵌入包的真实档案与规则面全量参与，锁机械通道开启后
//! 的四件事——规范形回复文本随运行产出交付且过得了输出契约、无改动不带规
//! 范形、超预算字段只判不改、不收敛字段整体作废只报诊断。走真实引擎审计
//! 的同类内联测试在内存检查配方预算之外（全包审计在解释器下不可收敛），
//! 按仓库既有口径移到本件；纯函数判据仍留机械通道模块的内联测试里。

use std::sync::Arc;

use gloss_core::engine::{AiTaskService, RunOutput};
use gloss_core::lang_gate::{LangCategory, check};
use gloss_core::model::{GlossError, Lang};
use gloss_core::ports::{AiEngine, TaskChunk};
use gloss_core::schema;
use gloss_core::task::{OutcomeStructured, TaskInput, TaskKind, TaskOutcome};

mod stubs;
use stubs::engine::MockEngine;

fn service(engine: &MockEngine) -> AiTaskService {
    AiTaskService::new(Arc::new(engine.clone()) as Arc<dyn AiEngine>)
}

fn image_input() -> TaskInput {
    TaskInput::Image {
        png: Arc::from(&b"png"[..]),
    }
}

fn delta(reply: &str) -> Result<TaskChunk, GlossError> {
    Ok(TaskChunk::Delta(reply.to_owned()))
}

fn chunk(reply: &str) -> Result<String, GlossError> {
    Ok(reply.to_owned())
}

#[allow(clippy::expect_used, clippy::panic)]
async fn run(service: &AiTaskService, input: &TaskInput) -> RunOutput {
    service
        .run(input.clone(), Default::default(), |_| {}, |_| {}, |_| {})
        .await
        .expect("the scripted task should run")
}

fn plain(examples: &[&str]) -> OutcomeStructured {
    OutcomeStructured::Plain {
        examples: examples.iter().map(|s| (*s).to_owned()).collect(),
    }
}

#[tokio::test]
async fn a_mechanical_fix_is_adopted_into_the_normalized_output() {
    let raw = r#"{"note":"中文,逗号修一下。","structured":{"examples":[]}}"#;
    let output = run(
        &service(&MockEngine::new().with_chunks(vec![chunk(raw)])),
        &image_input(),
    )
    .await;
    let normalized = output
        .normalized
        .as_deref()
        .expect("the mechanical fix rebuilds the reply");
    let (note, _) = schema::validate_task(TaskKind::ImageExplain, normalized)
        .expect("the delivered normalization passes the contract");
    assert_eq!(note, "中文，逗号修一下。");
    assert_eq!(output.raw, raw, "the original reply is never rewritten");
    assert!(!output.lang_degraded);
    assert!(output.lang_violations.is_empty());
}

#[tokio::test]
async fn an_unchanged_reply_carries_no_normalized_output() {
    let raw = r#"{"note":"干净的正文。","structured":{"examples":[]}}"#;
    let output = run(
        &service(&MockEngine::new().with_chunks(vec![chunk(raw)])),
        &image_input(),
    )
    .await;
    assert!(output.normalized.is_none());
    assert!(!output.lang_degraded);
}

#[tokio::test]
async fn an_oversized_field_is_judged_without_being_fixed() {
    let note = format!("中文,逗号。{}", "。".repeat(65_540));
    let raw = format!(r#"{{"note":"{note}","structured":{{"examples":[]}}}}"#);
    let output = run(
        &service(&MockEngine::new().with_chunks(vec![chunk(&raw)])),
        &image_input(),
    )
    .await;
    assert!(
        output.normalized.is_none(),
        "beyond the char budget the field is judged, never fixed"
    );
    assert!(
        !output.lang_degraded || !output.lang_violations.is_empty(),
        "the over-budget field still gets its diagnostics"
    );
    let violations = check(
        TaskKind::ImageExplain,
        &Lang::Zh,
        &TaskInput::Text {
            text: "gloss".to_owned(),
        },
        &TaskOutcome {
            kind: TaskKind::ImageExplain,
            note: note.clone(),
            structured: plain(&[]),
            degraded: false,
            lang_violations: Vec::new(),
        },
    );
    assert!(
        violations
            .iter()
            .any(|violation| violation.category == LangCategory::PunctuationMismatch),
        "the halfwidth comma diagnostic rides when the fix cannot land: {violations:?}"
    );
}

#[tokio::test]
async fn a_non_converging_field_reverts_to_diagnostics_only() {
    let note = "。".repeat(17);
    let raw = format!(r#"{{"note":"{note}","structured":{{"examples":[]}}}}"#);
    let engine = MockEngine::new().with_script_queue(vec![vec![delta(&raw)], vec![delta(&raw)]]);
    let output = run(&service(&engine), &image_input()).await;
    assert!(
        output.normalized.is_none(),
        "an exhausted closed loop discards its fixes"
    );
    assert!(output.lang_degraded);
    assert_eq!(
        output.raw, raw,
        "the reverted original reply rides out verbatim"
    );
    assert!(
        output
            .lang_violations
            .iter()
            .any(|violation| violation.category == LangCategory::PunctuationMismatch),
        "the period-run diagnostic rides the degraded list: {:?}",
        output.lang_violations
    );
}

#[tokio::test]
async fn every_delivered_normalization_passes_the_contract() {
    for raw in [
        r#"{"note":"中文,逗号修一下。","structured":{"examples":[]}}"#,
        r#"{"note":"干净的正文。","structured":{"examples":[]}}"#,
    ] {
        let output = run(
            &service(&MockEngine::new().with_chunks(vec![chunk(raw)])),
            &image_input(),
        )
        .await;
        if let Some(text) = &output.normalized {
            assert!(
                schema::validate_task(TaskKind::ImageExplain, text).is_ok(),
                "a delivered normalization must pass the contract: {text}"
            );
        }
    }
}
