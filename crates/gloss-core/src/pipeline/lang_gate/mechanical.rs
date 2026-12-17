//! 机械通道：弹窗档案门槛开启后的逐字段闭环与回复级规范形重建（设计 6.2）。
//! 门槛（档案的机械通道准入字段）关闭时本件只走单轮审计——与工作包 4.2 的
//! 判定行为逐位相同，门槛改回“不自动改”即整体关闭，回滚是数据变更；开启
//! 时逐字段跑不动点闭环：先落地机械修正，再对终稿审计出剩余诊断。四种失
//! 败模式各有处置：嵌入包损坏或档案缺席整体让位（不判不改，警告在嵌入包
//! 装载点留痕）；字段超字符预算只判不改（闭环入口的预算判定）；不收敛整
//! 体作废（闭环把终稿退回原文、发现对原文重出一遍）；规范形文本交回前必
//! 须再过一次输出契约，过不了整份丢弃（由调用方重审计后交原回复）。修正
//! 只作用在解析后的字段上：按输出形状重新序列化出一份规范形回复文本，原
//! 始回复永不回写。

use gloss_plumb::core::span::Span;
use gloss_plumb::engine::DEFAULT_MAX_ROUNDS;
use gloss_plumb::engine::report::Termination;
use gloss_plumb::engine::{Budget, CompiledProfile, Engine, Field, Selection};

use crate::log::{thread, warn};
use crate::model::Lang;
use crate::schema;
use crate::task::OutcomeStructured;

use super::audit::AuditFinding;
use super::target_lang;
use super::violation::LangField;

pub(crate) struct FieldVerdict {
    pub(crate) findings: Vec<AuditFinding>,
    pub(crate) chars: Vec<char>,
    pub(crate) external: Vec<Span>,
    pub(crate) fixed: Option<String>,
}

pub(crate) struct FieldChannel<'a> {
    pub(crate) profile: Option<&'a CompiledProfile>,
    pub(crate) external: &'a [(usize, usize)],
    pub(crate) target: &'a Lang,
    pub(crate) force_audit: bool,
}

pub(crate) fn judge_field(
    engine: Option<&Engine<'static>>,
    raw: &str,
    channel: &FieldChannel<'_>,
) -> FieldVerdict {
    let (Some(engine), Some(profile)) = (engine, channel.profile) else {
        if engine.is_some() {
            warn!(
                thread = thread::TOKIO,
                "language gate profile is missing from the embedded pack, the field yields"
            );
        }
        return yielded(raw, channel.external);
    };
    let field_view = Field::with_opaque(raw, channel.external).unwrap_or_else(|error| {
        warn!(
            thread = thread::TOKIO,
            error = %error,
            "language gate regions are ill-formed, the field yields"
        );
        Field::plain(raw)
    });
    let sel = Selection::field(
        target_lang(channel.target),
        &profile.enabled,
        &profile.advised,
        profile.threshold,
    );
    if channel.force_audit || profile.threshold.is_none() {
        return audit_verdict(engine, &field_view, &sel, raw, channel.external);
    }
    normalize_verdict(engine, profile, &field_view, &sel, raw)
        .unwrap_or_else(|()| yielded(raw, channel.external))
}

fn audit_verdict(
    engine: &Engine<'_>,
    field_view: &Field,
    sel: &Selection<'_>,
    raw: &str,
    external: &[(usize, usize)],
) -> FieldVerdict {
    match engine.audit(field_view, sel) {
        Ok(findings) => FieldVerdict {
            findings: findings.iter().map(AuditFinding::of_engine).collect(),
            chars: raw.chars().collect(),
            external: spans_of(external),
            fixed: None,
        },
        Err(error) => {
            warn!(
                thread = thread::TOKIO,
                error = %error,
                "language gate engine audit failed, the field yields without judgments"
            );
            yielded(raw, external)
        }
    }
}

fn normalize_verdict(
    engine: &Engine<'_>,
    profile: &CompiledProfile,
    field_view: &Field,
    sel: &Selection<'_>,
    raw: &str,
) -> Result<FieldVerdict, ()> {
    let budget = profile.budget.unwrap_or(Budget {
        max_rounds: DEFAULT_MAX_ROUNDS,
        max_chars: None,
    });
    match engine.normalize(field_view, sel, budget) {
        Ok(outcome) => {
            let chars = outcome.text().to_vec();
            let final_text = chars.iter().collect::<String>();
            Ok(FieldVerdict {
                findings: outcome
                    .findings()
                    .iter()
                    .map(AuditFinding::of_engine)
                    .collect(),
                external: outcome.external().to_vec(),
                fixed: closed_loop_fix(outcome.termination(), raw, &final_text),
                chars,
            })
        }
        Err(error) => {
            warn!(
                thread = thread::TOKIO,
                error = %error,
                "language gate closed loop failed, the field yields without judgments"
            );
            Err(())
        }
    }
}

fn closed_loop_fix(termination: Termination, raw: &str, final_text: &str) -> Option<String> {
    match termination {
        Termination::Converged if final_text != raw => Some(final_text.to_owned()),
        _ => None,
    }
}

fn spans_of(external: &[(usize, usize)]) -> Vec<Span> {
    external
        .iter()
        .filter_map(|&(start, end)| Span::new(start, end).ok())
        .collect()
}

fn yielded(raw: &str, external: &[(usize, usize)]) -> FieldVerdict {
    FieldVerdict {
        findings: Vec::new(),
        chars: raw.chars().collect(),
        external: spans_of(external),
        fixed: None,
    }
}

pub(crate) struct FieldFix {
    pub(crate) field: LangField,
    pub(crate) text: String,
}

pub(crate) fn rebuilt_reply(
    outcome: &crate::task::TaskOutcome,
    fixes: &[FieldFix],
) -> Option<String> {
    if fixes.is_empty() {
        return None;
    }
    let mut note = outcome.note.clone();
    let mut structured = outcome.structured.clone();
    for fix in fixes {
        match fix.field {
            LangField::Note => note = fix.text.clone(),
            LangField::Phonetic => {
                let OutcomeStructured::WordCard {
                    phonetic: Some(slot),
                    ..
                } = &mut structured
                else {
                    return None;
                };
                *slot = fix.text.clone();
            }
            LangField::Example(index) => {
                let slot = match &mut structured {
                    OutcomeStructured::WordCard { examples, .. }
                    | OutcomeStructured::Plain { examples }
                    | OutcomeStructured::Code { examples, .. } => examples.get_mut(index)?,
                };
                *slot = fix.text.clone();
            }
        }
    }
    Some(reply_json(&note, &structured))
}

fn reply_json(note: &str, structured: &OutcomeStructured) -> String {
    let mut payload = serde_json::Map::new();
    match structured {
        OutcomeStructured::WordCard { phonetic, examples } => {
            if let Some(phonetic) = phonetic {
                payload.insert(
                    "phonetic".into(),
                    serde_json::Value::String(phonetic.clone()),
                );
            }
            payload.insert("examples".into(), serde_json::json!(examples));
        }
        OutcomeStructured::Code {
            examples,
            code_language,
        } => {
            if let Some(code_language) = code_language {
                payload.insert(
                    "code_language".into(),
                    serde_json::Value::String(code_language.clone()),
                );
            }
            payload.insert("examples".into(), serde_json::json!(examples));
        }
        OutcomeStructured::Plain { examples } => {
            payload.insert("examples".into(), serde_json::json!(examples));
        }
    }
    let mut reply = serde_json::Map::new();
    reply.insert("note".into(), serde_json::Value::String(note.to_owned()));
    reply.insert("structured".into(), serde_json::Value::Object(payload));
    serde_json::Value::Object(reply).to_string()
}

pub(crate) fn passes_contract(kind: crate::task::TaskKind, text: &str) -> bool {
    schema::validate_task(kind, text).is_ok()
}

#[cfg(test)]
mod tests {
    use crate::model::Lang;
    use gloss_plumb::core::ids::ProfileId;
    use gloss_plumb::core::weight::Authority;
    use gloss_plumb::engine::TargetLang;
    use gloss_plumb::r#match::Scope;

    use crate::schema;
    use crate::task::{OutcomeStructured, TaskInput, TaskKind, TaskOutcome};

    use super::super::tests_fixtures::outcome;
    use super::*;

    fn audit_of(note: &str) -> super::super::audit::ReplyAudit {
        super::super::audit_reply(
            TaskKind::TranslateSentence,
            &Lang::Zh,
            &TaskInput::Text {
                text: "gloss".to_owned(),
            },
            &TaskOutcome {
                kind: TaskKind::TranslateSentence,
                note: note.to_owned(),
                structured: OutcomeStructured::Plain {
                    examples: Vec::new(),
                },
                degraded: false,
                lang_violations: Vec::new(),
            },
        )
    }

    #[test]
    fn a_missing_pack_yields_without_judgments_or_fixes() {
        let channel = FieldChannel {
            profile: None,
            external: &[(2, 3)],
            target: &Lang::Zh,
            force_audit: false,
        };
        let verdict = judge_field(None, "正文　草稿。", &channel);
        assert!(verdict.findings.is_empty(), "no engine, no judgments");
        assert!(verdict.fixed.is_none(), "no engine, no fixes");
        assert_eq!(verdict.chars, "正文　草稿。".chars().collect::<Vec<_>>());
        assert_eq!(verdict.external.len(), 1, "the regions ride through");
    }

    #[test]
    fn an_oversized_field_is_judged_without_being_fixed() {
        let comma = "C1-007.character.comma-halfwidth";
        let budgeted = CompiledProfile {
            id: ProfileId::parse("popup_budget_probe")
                .unwrap_or_else(|error| panic!("fixture profile id must parse: {error}")),
            title: "预算探针档".to_owned(),
            target: Some(TargetLang::Zh),
            scopes: vec![Scope::Field],
            threshold: Some(Authority::B),
            budget: Some(Budget {
                max_rounds: 4,
                max_chars: Some(3),
            }),
            enabled: vec![crate::lang_gate::tests_fixtures::rule_id(comma)],
            advised: Vec::new(),
        };
        let channel = FieldChannel {
            profile: Some(&budgeted),
            external: &[],
            target: &Lang::Zh,
            force_audit: false,
        };
        let verdict = judge_field(super::super::engine(), "甲,乙。", &channel);
        assert!(
            verdict.fixed.is_none(),
            "beyond the char budget the field is judged, never fixed"
        );
        assert!(
            !verdict.findings.is_empty(),
            "the over-budget field still gets its diagnostics: {:?}",
            verdict.findings
        );
        assert!(
            verdict.chars == "甲,乙。".chars().collect::<Vec<_>>(),
            "the judged text is the unfixed original"
        );
    }

    #[test]
    fn a_non_converging_field_reverts_to_diagnostics_only() {
        let run = "。".repeat(17);
        let audit = audit_of(&run);
        assert!(
            audit.normalized.is_none(),
            "an exhausted closed loop discards its fixes"
        );
        assert!(
            !audit.violations.is_empty(),
            "the reverted text is re-audited: {:?}",
            audit.violations
        );
    }

    #[test]
    fn a_normalization_that_blanks_the_note_is_discarded() {
        let outcome = outcome(
            TaskKind::TranslateSentence,
            "正文。",
            OutcomeStructured::Plain {
                examples: Vec::new(),
            },
        );
        let fixes = [FieldFix {
            field: LangField::Note,
            text: String::new(),
        }];
        let rebuilt = rebuilt_reply(&outcome, &fixes).expect("the rebuild succeeds");
        assert!(
            !passes_contract(TaskKind::TranslateSentence, &rebuilt),
            "a blanked note fails the output contract: {rebuilt}"
        );
    }

    #[test]
    fn every_delivered_normalization_passes_the_contract() {
        for note in ["中文,逗号。", "写完了。。。。。"] {
            let audit = audit_of(note);
            if let Some(text) = &audit.normalized {
                assert!(
                    passes_contract(TaskKind::TranslateSentence, text),
                    "a delivered normalization must pass the contract: {text}"
                );
            }
        }
    }

    #[test]
    fn a_mechanical_fix_is_applied_and_the_normalized_note_carries_it() {
        let audit = audit_of("中文,逗号。");
        assert!(
            audit.violations.is_empty(),
            "the halfwidth comma is mechanically fixed, no diagnostic remains: {:?}",
            audit.violations
        );
        let normalized = audit.normalized.expect("the fix rebuilds the reply");
        let (note, _) = schema::validate_task(TaskKind::TranslateSentence, &normalized)
            .expect("the normalized reply passes the contract");
        assert_eq!(note, "中文，逗号。");
    }

    #[test]
    fn an_unchanged_reply_carries_no_normalized_text() {
        let audit = audit_of("干净的正文。");
        assert!(audit.normalized.is_none());
        assert!(audit.violations.is_empty());
    }

    #[test]
    fn the_rebuilt_reply_keeps_the_output_shape() {
        let outcome = outcome(
            TaskKind::TranslateWord,
            "义释,带逗号。",
            OutcomeStructured::WordCard {
                phonetic: Some("/ɡlɒs/".into()),
                examples: vec!["例句,一。".into()],
            },
        );
        let fixes = [
            FieldFix {
                field: LangField::Note,
                text: "义释，带逗号。".into(),
            },
            FieldFix {
                field: LangField::Example(0),
                text: "例句，一。".into(),
            },
        ];
        let rebuilt = rebuilt_reply(&outcome, &fixes).expect("the rebuild succeeds");
        let (note, structured) =
            schema::validate_task(TaskKind::TranslateWord, &rebuilt).expect("contract holds");
        assert_eq!(note, "义释，带逗号。");
        assert_eq!(
            structured,
            OutcomeStructured::WordCard {
                phonetic: Some("/ɡlɒs/".into()),
                examples: vec!["例句，一。".into()],
            }
        );
    }

    #[test]
    fn a_plain_variant_keeps_its_own_shape() {
        let outcome = outcome(
            TaskKind::TranslateSentence,
            "义释。",
            OutcomeStructured::Plain {
                examples: vec!["展开".into()],
            },
        );
        let fixes = [FieldFix {
            field: LangField::Example(0),
            text: "展开，改。".into(),
        }];
        let rebuilt = rebuilt_reply(&outcome, &fixes).expect("the rebuild succeeds");
        let (_, structured) =
            schema::validate_task(TaskKind::TranslateSentence, &rebuilt).expect("contract holds");
        assert_eq!(
            structured,
            OutcomeStructured::Plain {
                examples: vec!["展开，改。".into()],
            }
        );
    }

    #[test]
    fn a_fix_for_an_absent_structured_slot_abandons_the_rebuild() {
        let outcome = outcome(
            TaskKind::TranslateWord,
            "义释。",
            OutcomeStructured::WordCard {
                phonetic: None,
                examples: Vec::new(),
            },
        );
        let fixes = [FieldFix {
            field: LangField::Phonetic,
            text: "/ɡlɒs/".into(),
        }];
        assert!(
            rebuilt_reply(&outcome, &fixes).is_none(),
            "the original reply never had a phonetic slot; no shape invents one"
        );
    }

    #[test]
    fn an_out_of_range_example_slot_abandons_the_rebuild() {
        let outcome = outcome(
            TaskKind::TranslateSentence,
            "义释。",
            OutcomeStructured::Plain {
                examples: Vec::new(),
            },
        );
        let fixes = [FieldFix {
            field: LangField::Example(3),
            text: "越界".into(),
        }];
        assert!(rebuilt_reply(&outcome, &fixes).is_none());
    }

    #[test]
    fn no_fixes_carry_no_normalized_text() {
        let outcome = outcome(
            TaskKind::TranslateSentence,
            "正文。",
            OutcomeStructured::Plain {
                examples: Vec::new(),
            },
        );
        assert!(rebuilt_reply(&outcome, &[]).is_none());
    }

    #[test]
    fn the_contract_gate_rejects_a_blanked_note() {
        assert!(!passes_contract(
            TaskKind::TranslateSentence,
            "{\"note\":\"\",\"structured\":{\"examples\":[]}}"
        ));
        assert!(passes_contract(
            TaskKind::TranslateSentence,
            "{\"note\":\"正文。\",\"structured\":{\"examples\":[]}}"
        ));
    }
}
