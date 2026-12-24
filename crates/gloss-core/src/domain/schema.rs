//! 输出契约（传输契约）与校验器：模型回复的 JSON 格式契约、违约类别与
//! 校验入口，生产（完成态解析）与评测共用同一份。
//!
//! 任务按类别三行同构（注恒为首字段，疏证字段收敛在疏证
//! 对象里，与产物疏证结构同构）：词卡落音标加例句、句译、图像、
//! 通用落展开条目、代码讲解另带模型判定的代码语言；输出示例以各提示词
//! 模板的输出契约为准（与提示词模块同源）。
//!
//! 校验分级：“硬约束”只有两条——整段是合法 JSON 对象、注非空
//! （去空白后），任一失手即记违约进降级（全字段严格校验会把重试
//! 率推高几个量级）；“软约束”就地容错——疏证对象缺失或非对象回落
//! 该类别空变体，变体内音标、例句、代码语言类型错当
//! 缺省、坏条目跳过。解析是严格的裸 JSON 对象格式，无围栏容错：
//! 围栏输出即非法对象违约；注恒为首字段，流式渐进提取不受嵌套影响。
//!
//! 分类回复校验：单字段概率表（probabilities），键取分类模板的四个类别
//! 标识之一（兜底类别是模型可选的兜底类别，映射到通用任务——通用任务
//! 模板就是它的执行落点），值是数值，小数与百分比写法都收，由程序线性
//! 归一化统一口径：按模板序收集、非数值与非有限值跳过、负值钳零、除以
//! 钳位总和，模型点名的类别才进分布。执行类别由归一化分布取最大项
//! （argmax）推导——按模板顺序遍历、只在严格大于时替换，并列自动落
//! 模板序最先，最大项判定只在此实现一次，下游永不重复推导。类别集由
//! 分类模板固定，不再由调用方传清单。所有违约的措辞固定，
//! 不携带回复原文——违约信息进日志与修复指令都只有类别；
//! 格式违约的细分细节也只携带结构事实
//! （围栏、截断、键缺失），由修复指令通道单独取用。
//!
//! 内容红线：本模块的错误与日志不携带输入内容与模型回复原文。

use crate::task::{OutcomeStructured, TaskKind};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Violation {
    EmptyReply,
    NotJson,
    MissingNote,
    KindNotAllowed,
    MissingProbabilities,
}

impl std::fmt::Display for Violation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let wording = match self {
            Violation::EmptyReply => "empty reply",
            Violation::NotJson => "reply is not a bare JSON object",
            Violation::MissingNote => "reply is missing a non-empty note",
            Violation::KindNotAllowed => "reply kind is not one of the classify categories",
            Violation::MissingProbabilities => "reply carries no usable category probabilities",
        };
        f.write_str(wording)
    }
}

impl Violation {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::EmptyReply => "EmptyReply",
            Self::NotJson => "NotJson",
            Self::MissingNote => "MissingNote",
            Self::KindNotAllowed => "KindNotAllowed",
            Self::MissingProbabilities => "MissingProbabilities",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormatDetail {
    Fenced,
    NotAnObject,
    Truncated,
    NoteKeyMissing,
    NoteNotString,
}

impl FormatDetail {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Fenced => "fenced",
            Self::NotAnObject => "not_an_object",
            Self::Truncated => "truncated",
            Self::NoteKeyMissing => "note_key_missing",
            Self::NoteNotString => "note_not_string",
        }
    }
}

const FENCE_MARKER: &str = "```";

pub fn format_detail(violation: Violation, raw: &str) -> Option<FormatDetail> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    match violation {
        Violation::EmptyReply | Violation::KindNotAllowed | Violation::MissingProbabilities => None,
        Violation::NotJson => {
            if trimmed.starts_with(FENCE_MARKER) {
                return Some(FormatDetail::Fenced);
            }
            match serde_json::from_str::<serde_json::Value>(trimmed) {
                Ok(value) => (!value.is_object()).then_some(FormatDetail::NotAnObject),
                Err(error) => error.is_eof().then_some(FormatDetail::Truncated),
            }
        }
        Violation::MissingNote => {
            let value = serde_json::from_str::<serde_json::Value>(trimmed).ok()?;
            match value.get("note") {
                None => Some(FormatDetail::NoteKeyMissing),
                Some(note) => note
                    .as_str()
                    .is_none_or(|text| text.trim().is_empty())
                    .then_some(FormatDetail::NoteNotString),
            }
        }
    }
}

pub const CLASSIFY_CATEGORY_NAMES: [&str; 4] = [
    "ExplainCode",
    "TranslateWord",
    "TranslateSentence",
    "Fallback",
];

#[derive(Debug, Clone, PartialEq)]
pub struct ClassifyChoice {
    pub kind: TaskKind,
    pub probabilities: ClassifyProbabilities,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClassifyProbabilities {
    entries: Vec<(&'static str, f64)>,
}

impl ClassifyProbabilities {
    pub fn get(&self, name: &str) -> Option<f64> {
        self.entries
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| *value)
    }

    pub fn confidence(&self, kind: TaskKind) -> Option<f64> {
        let name = match kind {
            TaskKind::TranslateWord => "TranslateWord",
            TaskKind::TranslateSentence => "TranslateSentence",
            TaskKind::ExplainCode => "ExplainCode",
            TaskKind::General => "Fallback",
            TaskKind::ImageExplain => return None,
        };
        self.get(name)
    }

    pub fn argmax(&self) -> Option<(&'static str, f64)> {
        let mut best: Option<(&'static str, f64)> = None;
        for &(name, value) in &self.entries {
            if best.is_none_or(|(_, top)| value > top) {
                best = Some((name, value));
            }
        }
        best
    }
}

fn classify_kind(name: &str) -> Option<TaskKind> {
    match name {
        "TranslateWord" => Some(TaskKind::TranslateWord),
        "TranslateSentence" => Some(TaskKind::TranslateSentence),
        "ExplainCode" => Some(TaskKind::ExplainCode),
        "Fallback" => Some(TaskKind::General),
        _ => None,
    }
}

pub fn validate_classify(raw: &str) -> Result<ClassifyChoice, Violation> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(Violation::EmptyReply);
    }
    let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) else {
        return Err(Violation::NotJson);
    };
    if !value.is_object() {
        return Err(Violation::NotJson);
    }
    let table = value.get("probabilities").filter(|table| table.is_object());
    let mut entries = Vec::new();
    let mut total = 0.0;
    if let Some(table) = table {
        for name in CLASSIFY_CATEGORY_NAMES {
            let Some(number) = table
                .get(name)
                .and_then(|value| value.as_f64())
                .filter(|number| number.is_finite())
            else {
                continue;
            };
            let probability = number.max(0.0);
            total += probability;
            entries.push((name, probability));
        }
    }
    if !total.is_finite() || total <= 0.0 {
        return Err(Violation::MissingProbabilities);
    }
    let probabilities = ClassifyProbabilities {
        entries: entries
            .into_iter()
            .map(|(name, probability)| (name, probability / total))
            .collect(),
    };
    let Some(kind) = probabilities
        .argmax()
        .and_then(|(name, _)| classify_kind(name))
    else {
        return Err(Violation::MissingProbabilities);
    };
    Ok(ClassifyChoice {
        kind,
        probabilities,
    })
}

pub fn validate_task(kind: TaskKind, raw: &str) -> Result<(String, OutcomeStructured), Violation> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(Violation::EmptyReply);
    }
    let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) else {
        return Err(Violation::NotJson);
    };
    if !value.is_object() {
        return Err(Violation::NotJson);
    }
    let Some(note) = value
        .get("note")
        .and_then(|v| v.as_str())
        .filter(|note| !note.trim().is_empty())
    else {
        return Err(Violation::MissingNote);
    };
    Ok((note.to_owned(), structured_of(kind, &value)))
}

pub fn empty_structured(kind: TaskKind) -> OutcomeStructured {
    match kind {
        TaskKind::TranslateWord => OutcomeStructured::WordCard {
            phonetic: None,
            examples: Vec::new(),
        },
        TaskKind::ExplainCode => OutcomeStructured::Code {
            examples: Vec::new(),
            code_language: None,
        },
        TaskKind::TranslateSentence | TaskKind::ImageExplain | TaskKind::General => {
            OutcomeStructured::Plain {
                examples: Vec::new(),
            }
        }
    }
}

fn structured_of(kind: TaskKind, value: &serde_json::Value) -> OutcomeStructured {
    let structured = value.get("structured").filter(|value| value.is_object());
    match kind {
        TaskKind::TranslateWord => OutcomeStructured::WordCard {
            phonetic: text_field(structured, "phonetic"),
            examples: examples_of(structured),
        },
        TaskKind::ExplainCode => OutcomeStructured::Code {
            examples: examples_of(structured),
            code_language: text_field(structured, "code_language"),
        },
        TaskKind::TranslateSentence | TaskKind::ImageExplain | TaskKind::General => {
            OutcomeStructured::Plain {
                examples: examples_of(structured),
            }
        }
    }
}

fn text_field(value: Option<&serde_json::Value>, key: &str) -> Option<String> {
    value
        .and_then(|value| value.get(key))
        .and_then(|v| v.as_str())
        .map(str::to_owned)
}

fn examples_of(value: Option<&serde_json::Value>) -> Vec<String> {
    value
        .and_then(|value| value.get("examples"))
        .and_then(|value| value.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|entry| entry.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{
        ClassifyChoice, ClassifyProbabilities, Violation, empty_structured, validate_classify,
        validate_task,
    };
    use crate::task::{OutcomeStructured, TaskKind};

    #[test]
    fn format_detail_maps_fence_truncation_and_non_object_shapes() {
        use super::{FormatDetail, format_detail};

        for raw in ["```json\n{\"note\":\"义\"}\n```", "  ```\n散行\n```  "] {
            assert_eq!(
                format_detail(Violation::NotJson, raw),
                Some(FormatDetail::Fenced),
                "{raw}: a trimmed fence prefix is the fenced detail"
            );
        }
        for raw in ["\"TranslateWord\"", "[\"数组也不是对象\"]", "null", "42"] {
            assert_eq!(
                format_detail(Violation::NotJson, raw),
                Some(FormatDetail::NotAnObject),
                "{raw}: valid JSON that is not an object"
            );
        }
        for raw in ["{\"note\":\"义", "{\"kind\":\"TranslateWord\""] {
            assert_eq!(
                format_detail(Violation::NotJson, raw),
                Some(FormatDetail::Truncated),
                "{raw}: an end-of-input parse error is truncation"
            );
        }
        assert_eq!(
            format_detail(Violation::NotJson, "整段散文，不是 JSON"),
            None,
            "a syntax error at the first byte is no truncation"
        );
        assert_eq!(
            format_detail(Violation::NotJson, "```\nMARKER-回复原文\n```"),
            Some(FormatDetail::Fenced),
            "the detail carries the structural fact only, never the fenced content"
        );
    }

    #[test]
    fn format_detail_maps_missing_note_shapes_to_key_or_string_details() {
        use super::{FormatDetail, format_detail};

        for raw in ["{}", "{\"structured\":{\"examples\":[]}}"] {
            assert_eq!(
                format_detail(Violation::MissingNote, raw),
                Some(FormatDetail::NoteKeyMissing),
                "{raw}: an object without the note key"
            );
        }
        for raw in ["{\"note\":null}", "{\"note\":42}", "{\"note\":\"   \"}"] {
            assert_eq!(
                format_detail(Violation::MissingNote, raw),
                Some(FormatDetail::NoteNotString),
                "{raw}: a non-string or blank note"
            );
        }
        assert_eq!(
            format_detail(Violation::MissingNote, "整段散文"),
            None,
            "an unparsable raw carries no note detail"
        );
    }

    #[test]
    fn format_detail_returns_none_for_undetailed_violations_and_legal_input() {
        use super::format_detail;

        for raw in ["", "   ", "{\"note\":\"义\",\"structured\":{}}"] {
            for violation in [
                Violation::EmptyReply,
                Violation::KindNotAllowed,
                Violation::MissingProbabilities,
            ] {
                assert_eq!(
                    format_detail(violation, raw),
                    None,
                    "{violation:?} x {raw:?}: violations without details never detail"
                );
            }
        }
        assert_eq!(
            format_detail(Violation::NotJson, "{\"note\":\"义\"}"),
            None,
            "a legal object is no NotJson detail"
        );
        assert_eq!(
            format_detail(Violation::MissingNote, "{\"note\":\"义\"}"),
            None,
            "a legal note is no MissingNote detail"
        );
    }

    #[test]
    fn classify_category_names_match_the_validator_exactly() {
        use super::CLASSIFY_CATEGORY_NAMES;

        assert_eq!(CLASSIFY_CATEGORY_NAMES.len(), 4);
        for name in CLASSIFY_CATEGORY_NAMES {
            let raw = format!("{{\"probabilities\":{{\"{name}\":1}}}}");
            let choice = validate_classify(&raw)
                .unwrap_or_else(|violation| panic!("{name} must validate: {violation}"));
            assert_eq!(
                choice.probabilities.argmax().map(|(key, _)| key),
                Some(name),
                "{name}: the validator walks the same fixed category set"
            );
        }
        assert!(
            CLASSIFY_CATEGORY_NAMES.contains(&"Fallback"),
            "the model-facing fallback category is part of the fixed category set"
        );
    }

    #[test]
    fn violations_carry_fixed_wording_without_reply_content() {
        for violation in [
            Violation::EmptyReply,
            Violation::NotJson,
            Violation::MissingNote,
            Violation::KindNotAllowed,
            Violation::MissingProbabilities,
        ] {
            let wording = violation.to_string();
            assert!(!wording.is_empty(), "{violation:?} must carry wording");
            for marker in ["选区", "回复原文", "sk-", "note 正文"] {
                assert!(
                    !wording.contains(marker),
                    "{violation:?} wording must never quote reply content: {wording}"
                );
            }
        }
        assert_eq!(Violation::EmptyReply.to_string(), "empty reply");
        assert_eq!(
            Violation::KindNotAllowed.to_string(),
            "reply kind is not one of the classify categories"
        );
        assert_eq!(
            Violation::MissingProbabilities.to_string(),
            "reply carries no usable category probabilities"
        );
    }

    #[test]
    fn classify_violation_matrix_covers_empty_not_json_and_probabilities() {
        assert_eq!(validate_classify(""), Err(Violation::EmptyReply));
        assert_eq!(validate_classify("   \n\t"), Err(Violation::EmptyReply));
        assert_eq!(validate_classify("我觉得这是翻译"), Err(Violation::NotJson));
        assert_eq!(
            validate_classify("{\"probabilities\":{\"TranslateWord\":1"),
            Err(Violation::NotJson),
            "truncated JSON is a violation"
        );
        assert_eq!(
            validate_classify("```json\n{\"probabilities\":{\"ExplainCode\":1}}\n```"),
            Err(Violation::NotJson),
            "fenced output violates the bare-JSON contract"
        );
        assert_eq!(
            validate_classify("\"TranslateWord\""),
            Err(Violation::NotJson),
            "a bare JSON scalar is not an object"
        );
        let unusable = [
            "{}",
            "{\"probabilities\":null}",
            "{\"probabilities\":\"表格\"}",
            "{\"probabilities\":[]}",
            "{\"probabilities\":{}}",
            "{\"probabilities\":{\"Nonsense\":1}}",
            "{\"probabilities\":{\"ImageExplain\":1}}",
            "{\"probabilities\":{\"General\":1}}",
            "{\"probabilities\":{\"TranslateWord\":\"九\"}}",
            "{\"probabilities\":{\"TranslateWord\":null}}",
            "{\"probabilities\":{\"TranslateWord\":-1}}",
            "{\"probabilities\":{\"ExplainCode\":0,\"TranslateWord\":0}}",
            "{\"probabilities\":{\"ExplainCode\":1e308,\"TranslateWord\":1e308}}",
            "{\"kind\":\"TranslateWord\"}",
            "{\"kind\":null}",
            "{\"note\":\"正文\"}",
        ];
        for raw in unusable {
            assert_eq!(
                validate_classify(raw),
                Err(Violation::MissingProbabilities),
                "{raw}: a missing, non-object, keyless, non-positive or overflowing table is \
                 unusable"
            );
        }
    }

    #[test]
    fn classify_accepts_the_template_categories_and_maps_fallback() {
        assert_eq!(
            validate_classify("{\"probabilities\":{\"TranslateWord\":1}}"),
            Ok(ClassifyChoice {
                kind: TaskKind::TranslateWord,
                probabilities: ClassifyProbabilities {
                    entries: vec![("TranslateWord", 1.0)],
                },
            })
        );
        assert_eq!(
            validate_classify("  {\"probabilities\":{\"ExplainCode\":1}}  \n"),
            Ok(ClassifyChoice {
                kind: TaskKind::ExplainCode,
                probabilities: ClassifyProbabilities {
                    entries: vec![("ExplainCode", 1.0)],
                },
            }),
            "surrounding whitespace is trimmed"
        );
        assert_eq!(
            validate_classify("{\"probabilities\":{\"Fallback\":1}}")
                .unwrap()
                .kind,
            TaskKind::General,
            "the model-facing fallback category lands on the general kind"
        );
        assert_eq!(
            validate_classify("{\"probabilities\":{\"TranslateSentence\":2,\"Fallback\":2}}")
                .unwrap(),
            ClassifyChoice {
                kind: TaskKind::TranslateSentence,
                probabilities: ClassifyProbabilities {
                    entries: vec![("TranslateSentence", 0.5), ("Fallback", 0.5)],
                },
            },
            "the normalized distribution rides the choice in template order"
        );
    }

    #[test]
    fn normalized_input_keeps_distribution_and_decision() {
        use super::CLASSIFY_CATEGORY_NAMES;

        let raw = "{\"probabilities\":{\"ExplainCode\":0.05,\"TranslateWord\":0.9,\
                   \"TranslateSentence\":0.03,\"Fallback\":0.02}}";
        let first = validate_classify(raw).expect("a normalized reply must validate");
        assert_eq!(first.kind, TaskKind::TranslateWord);
        let reraw = format!(
            "{{\"probabilities\":{{{}}}}}",
            CLASSIFY_CATEGORY_NAMES
                .iter()
                .filter_map(|name| first
                    .probabilities
                    .get(name)
                    .map(|v| format!("\"{name}\":{v:?}")))
                .collect::<Vec<_>>()
                .join(",")
        );
        let second = validate_classify(&reraw).expect("the rendered distribution revalidates");
        assert_eq!(
            second.kind, first.kind,
            "normalizing twice keeps the decision"
        );
        for name in CLASSIFY_CATEGORY_NAMES {
            let (a, b) = (
                first.probabilities.get(name),
                second.probabilities.get(name),
            );
            match (a, b) {
                (Some(a), Some(b)) => assert!(
                    (a - b).abs() < 1e-12,
                    "{name}: linear division is idempotent within the last-digit error: {a} vs {b}"
                ),
                (None, None) => {}
                _ => panic!("{name}: idempotent normalization keeps the same named set"),
            }
        }
    }

    #[test]
    fn percent_scale_input_normalizes_to_unit_sum() {
        let choice = validate_classify(
            "{\"probabilities\":{\"ExplainCode\":5,\"TranslateWord\":90,\
              \"TranslateSentence\":3,\"Fallback\":2}}",
        )
        .expect("a percent-scale reply must validate");
        assert_eq!(choice.kind, TaskKind::TranslateWord);
        assert_eq!(
            choice.probabilities,
            ClassifyProbabilities {
                entries: vec![
                    ("ExplainCode", 0.05),
                    ("TranslateWord", 0.9),
                    ("TranslateSentence", 0.03),
                    ("Fallback", 0.02),
                ],
            },
            "90/5/3/2 divides down to the unit-sum distribution, argmax unchanged"
        );
    }

    #[test]
    fn negative_values_clamp_to_zero_before_normalizing() {
        let choice =
            validate_classify("{\"probabilities\":{\"TranslateWord\":-3,\"TranslateSentence\":1}}")
                .expect("negative values clamp instead of failing");
        assert_eq!(choice.kind, TaskKind::TranslateSentence);
        assert_eq!(choice.probabilities.get("TranslateWord"), Some(0.0));
        assert_eq!(choice.probabilities.get("TranslateSentence"), Some(1.0));
        assert_eq!(
            choice.probabilities.confidence(TaskKind::TranslateWord),
            Some(0.0)
        );
    }

    #[test]
    fn partial_coverage_normalizes_over_the_named_categories() {
        let choice = validate_classify("{\"probabilities\":{\"TranslateWord\":3,\"Fallback\":1}}")
            .expect("a partially covered table softens into the named entries");
        assert_eq!(choice.kind, TaskKind::TranslateWord);
        assert_eq!(choice.probabilities.get("TranslateWord"), Some(0.75));
        assert_eq!(choice.probabilities.get("Fallback"), Some(0.25));
        assert_eq!(choice.probabilities.get("ExplainCode"), None);
        assert_eq!(
            choice.probabilities.confidence(TaskKind::TranslateWord),
            Some(0.75)
        );
        assert_eq!(
            choice.probabilities.confidence(TaskKind::ImageExplain),
            None
        );
    }

    #[test]
    fn exact_ties_take_the_earlier_template_category() {
        let choice =
            validate_classify("{\"probabilities\":{\"TranslateWord\":1,\"TranslateSentence\":1}}")
                .expect("a tie is a normal reply, not a format error");
        assert_eq!(
            choice.kind,
            TaskKind::TranslateWord,
            "ties fall to the earlier category in the template cascade"
        );
        assert_eq!(
            choice.probabilities.argmax(),
            Some(("TranslateWord", 0.5)),
            "the argmax walks template order and replaces only on strictly greater"
        );
    }

    #[test]
    fn a_four_way_tie_lands_on_the_first_template_category() {
        let choice = validate_classify(
            "{\"probabilities\":{\"Fallback\":1,\"TranslateSentence\":1,\
              \"TranslateWord\":1,\"ExplainCode\":1}}",
        )
        .expect("an all-tie table still normalizes");
        assert_eq!(
            choice.kind,
            TaskKind::ExplainCode,
            "the first template category wins a four-way tie"
        );
    }

    #[test]
    fn off_table_keys_and_non_numeric_values_are_skipped() {
        let choice = validate_classify(
            "{\"probabilities\":{\"Frobnicator\":9,\"TranslateWord\":\"九十\",\
              \"ExplainCode\":null,\"Fallback\":3}}",
        )
        .expect("off-table keys and non-numeric values soften away");
        assert_eq!(choice.kind, TaskKind::General);
        assert_eq!(choice.probabilities.get("Fallback"), Some(1.0));
        assert_eq!(choice.probabilities.get("TranslateWord"), None);
        assert_eq!(choice.probabilities.get("ExplainCode"), None);
    }

    #[test]
    fn probabilities_accessors_distinguish_named_unnamed_and_decided() {
        let empty = ClassifyProbabilities {
            entries: Vec::new(),
        };
        assert_eq!(empty.argmax(), None, "the empty construction defends");
        assert_eq!(empty.get("Fallback"), None);
        assert_eq!(empty.confidence(TaskKind::General), None);

        let choice = validate_classify(
            "{\"probabilities\":{\"ExplainCode\":1,\"TranslateWord\":4,\"Fallback\":3}}",
        )
        .expect("the mixed table validates");
        assert_eq!(
            choice.probabilities.argmax(),
            Some(("TranslateWord", 0.5)),
            "4/(1+4+3) tops the table"
        );
        assert_eq!(choice.probabilities.confidence(choice.kind), Some(0.5));
        assert_eq!(
            choice.probabilities.confidence(TaskKind::General),
            Some(0.375),
            "the fallback category reverse-looks-up by its own key"
        );
        assert_eq!(
            choice.probabilities.confidence(TaskKind::ImageExplain),
            None,
            "image explain has no category key"
        );
    }

    #[test]
    fn task_violation_matrix_covers_empty_not_json_and_missing_note() {
        for kind in [
            TaskKind::TranslateWord,
            TaskKind::TranslateSentence,
            TaskKind::ExplainCode,
            TaskKind::ImageExplain,
            TaskKind::General,
        ] {
            assert_eq!(
                validate_task(kind, ""),
                Err(Violation::EmptyReply),
                "{kind:?}"
            );
            assert_eq!(
                validate_task(kind, "整段正文，不是 JSON"),
                Err(Violation::NotJson),
                "{kind:?}"
            );
            assert_eq!(
                validate_task(kind, "[\"数组也不是对象\"]"),
                Err(Violation::NotJson),
                "{kind:?}: a JSON array is not an object"
            );
            assert_eq!(
                validate_task(kind, "{\"note\":\"义\",\"structured\""),
                Err(Violation::NotJson),
                "{kind:?}: truncated JSON is a violation"
            );
            assert_eq!(
                validate_task(kind, "{\"structured\":{\"examples\":[]}}"),
                Err(Violation::MissingNote),
                "{kind:?}"
            );
            assert_eq!(
                validate_task(kind, "{\"note\":null}"),
                Err(Violation::MissingNote),
                "{kind:?}"
            );
            assert_eq!(
                validate_task(kind, "{\"note\":\"   \"}"),
                Err(Violation::MissingNote),
                "{kind:?}: blank note is empty after trim"
            );
            assert_eq!(
                validate_task(kind, "{\"note\":42}"),
                Err(Violation::MissingNote),
                "{kind:?}: a non-string note is no note"
            );
        }
    }

    #[test]
    fn task_ok_builds_the_three_contract_variants() {
        let (note, structured) = validate_task(
            TaskKind::TranslateWord,
            r#"{"note":"义释","structured":{"phonetic":"/ɡlɒs/","examples":["例句一",42,"例句二"]}}"#,
        )
        .expect("word card contract");
        assert_eq!(note, "义释");
        assert_eq!(
            structured,
            OutcomeStructured::WordCard {
                phonetic: Some("/ɡlɒs/".into()),
                examples: vec!["例句一".into(), "例句二".into()],
            },
            "soft rules skip bad entries"
        );

        let (note, structured) = validate_task(
            TaskKind::ExplainCode,
            r#"{"note":"讲解","structured":{"examples":["展开一"],"code_language":"rust"}}"#,
        )
        .expect("code contract");
        assert_eq!(note, "讲解");
        assert_eq!(
            structured,
            OutcomeStructured::Code {
                examples: vec!["展开一".into()],
                code_language: Some("rust".into()),
            }
        );

        for kind in [
            TaskKind::TranslateSentence,
            TaskKind::ImageExplain,
            TaskKind::General,
        ] {
            let (note, structured) = validate_task(
                kind,
                r#"{"note":"义","structured":{"examples":["条目一","条目二"]}}"#,
            )
            .expect("plain contract");
            assert_eq!(note, "义");
            assert_eq!(
                structured,
                OutcomeStructured::Plain {
                    examples: vec!["条目一".into(), "条目二".into()],
                },
                "{kind:?} lands on the plain variant"
            );
        }
    }

    #[test]
    fn task_soft_rules_fall_back_field_by_field() {
        let (_, structured) = validate_task(TaskKind::TranslateWord, r#"{"note":"只有义"}"#)
            .expect("note-only reply is contractually fine");
        assert_eq!(structured, empty_structured(TaskKind::TranslateWord));

        let (_, structured) = validate_task(
            TaskKind::ExplainCode,
            r#"{"note":"义","structured":"不是对象"}"#,
        )
        .expect("non-object structured falls back");
        assert_eq!(structured, empty_structured(TaskKind::ExplainCode));

        let (_, structured) = validate_task(
            TaskKind::ExplainCode,
            r#"{"note":"义","structured":{"examples":"不是数组","code_language":null}}"#,
        )
        .expect("bad field types fall back");
        assert_eq!(
            structured,
            OutcomeStructured::Code {
                examples: Vec::new(),
                code_language: None,
            }
        );

        let (_, structured) = validate_task(
            TaskKind::TranslateSentence,
            r#"{"note":"义","structured":{"phonetic":"/ɡ/","examples":["例句"],"code_language":"rust"}}"#,
        )
        .expect("extra keys are ignored");
        assert_eq!(
            structured,
            OutcomeStructured::Plain {
                examples: vec!["例句".into()],
            }
        );
    }

    #[test]
    fn empty_structured_covers_every_kind() {
        assert_eq!(
            empty_structured(TaskKind::TranslateWord),
            OutcomeStructured::WordCard {
                phonetic: None,
                examples: Vec::new(),
            }
        );
        assert_eq!(
            empty_structured(TaskKind::ExplainCode),
            OutcomeStructured::Code {
                examples: Vec::new(),
                code_language: None,
            }
        );
        assert_eq!(
            empty_structured(TaskKind::TranslateSentence),
            OutcomeStructured::Plain {
                examples: Vec::new(),
            }
        );
        assert_eq!(
            empty_structured(TaskKind::ImageExplain),
            OutcomeStructured::Plain {
                examples: Vec::new(),
            },
            "image explain lands on the plain variant"
        );
        assert_eq!(
            empty_structured(TaskKind::General),
            OutcomeStructured::Plain {
                examples: Vec::new(),
            },
            "the general kind lands on the plain variant"
        );
    }
}

#[cfg(test)]
mod prop {
    use super::{
        CLASSIFY_CATEGORY_NAMES, FormatDetail, Violation, format_detail, validate_classify,
        validate_task,
    };
    use crate::task::{OutcomeStructured, TaskKind};
    use proptest::prelude::*;

    fn note_object(
        note: String,
        structured: Option<(String, Vec<String>, Option<String>)>,
    ) -> String {
        let mut object = serde_json::Map::new();
        object.insert("note".into(), serde_json::Value::String(note));
        if let Some((phonetic, examples, code_language)) = structured {
            let mut payload = serde_json::Map::new();
            payload.insert("phonetic".into(), serde_json::Value::String(phonetic));
            payload.insert(
                "examples".into(),
                serde_json::Value::Array(
                    examples
                        .into_iter()
                        .map(serde_json::Value::String)
                        .collect(),
                ),
            );
            if let Some(code_language) = code_language {
                payload.insert(
                    "code_language".into(),
                    serde_json::Value::String(code_language),
                );
            }
            object.insert("structured".into(), serde_json::Value::Object(payload));
        }
        serde_json::Value::Object(object).to_string()
    }

    type StructuredParts = (String, Vec<String>, Option<String>);
    type NoteParts = (String, Option<StructuredParts>);

    fn note_parts() -> impl Strategy<Value = NoteParts> {
        let structured = (
            any::<String>(),
            prop::collection::vec(any::<String>(), 0..3),
            prop::option::of(any::<String>()),
        );
        (any::<String>(), prop::option::of(structured))
    }

    fn classify_payloads() -> impl Strategy<Value = String> {
        let named = prop::collection::vec((0..CLASSIFY_CATEGORY_NAMES.len(), -99_i64..=99), 0..=4);
        let noise = prop::option::of((any::<String>(), any::<i64>()));
        (named, noise, any::<bool>()).prop_map(|(named, noise, spaced)| {
            let mut parts = Vec::new();
            for (index, weight) in named {
                let name = CLASSIFY_CATEGORY_NAMES[index];
                parts.push(format!("\"{name}\":{weight}"));
            }
            if let Some((key, weight)) = noise {
                let key = key.replace(['"', '\\'], "");
                if !key.is_empty() {
                    parts.push(format!("\"{key}\":{weight}"));
                }
            }
            let body = format!("{{\"probabilities\":{{{}}}}}", parts.join(","));
            if spaced {
                format!("\n  {body}  ")
            } else {
                body
            }
        })
    }

    fn legacy_kind_payloads() -> impl Strategy<Value = String> {
        (0..CLASSIFY_CATEGORY_NAMES.len(), any::<bool>()).prop_map(|(index, spaced)| {
            let body = format!("{{\"kind\":\"{}\"}}", CLASSIFY_CATEGORY_NAMES[index]);
            if spaced {
                format!("\n  {body}  ")
            } else {
                body
            }
        })
    }

    fn replies() -> impl Strategy<Value = String> {
        prop_oneof![
            3 => note_parts().prop_map(|(note, structured)| note_object(note, structured)),
            1 => note_parts().prop_map(|(note, structured)| {
                format!("```json\n{}\n```", note_object(note, structured))
            }),
            2 => (note_parts(), any::<usize>()).prop_map(|((note, structured), cut)| {
                let body = note_object(note, structured);
                let at = cut % (body.chars().count() + 1);
                body.chars().take(at).collect()
            }),
            2 => classify_payloads(),
            1 => legacy_kind_payloads(),
            3 => any::<String>(),
        ]
    }

    proptest! {
        #[test]
        fn parsers_never_panic_on_arbitrary_strings(raw in replies()) {
            for kind in [
                TaskKind::TranslateWord,
                TaskKind::TranslateSentence,
                TaskKind::ExplainCode,
                TaskKind::ImageExplain,
                TaskKind::General,
            ] {
                let verdict = validate_task(kind, &raw);
                prop_assert!(
                    matches!(
                        verdict,
                        Ok(_) | Err(Violation::EmptyReply)
                            | Err(Violation::NotJson)
                            | Err(Violation::MissingNote)
                    ),
                    "the verdict must stay inside the violation set"
                );
            }
            let verdict = validate_classify(&raw);
            prop_assert!(
                matches!(
                    verdict,
                    Ok(_) | Err(Violation::EmptyReply)
                        | Err(Violation::NotJson)
                        | Err(Violation::MissingProbabilities)
                ),
                "the verdict must stay inside the violation set"
            );
            prop_assert_eq!(
                format_detail(Violation::EmptyReply, &raw),
                None,
                "the empty-reply violation never carries a detail"
            );
            prop_assert_eq!(
                format_detail(Violation::KindNotAllowed, &raw),
                None,
                "the retired kind violation never carries a detail"
            );
            prop_assert_eq!(
                format_detail(Violation::MissingProbabilities, &raw),
                None,
                "the probabilities violation never carries a detail"
            );
            let not_json = format_detail(Violation::NotJson, &raw);
            prop_assert!(
                matches!(
                    not_json,
                    None | Some(FormatDetail::Fenced)
                        | Some(FormatDetail::NotAnObject)
                        | Some(FormatDetail::Truncated)
                ),
                "the not-json violation must detail only fence, shape or truncation: {not_json:?}"
            );
            let missing_note = format_detail(Violation::MissingNote, &raw);
            prop_assert!(
                matches!(
                    missing_note,
                    None | Some(FormatDetail::NoteKeyMissing)
                        | Some(FormatDetail::NoteNotString)
                ),
                "the missing-note violation must detail only key or note shape: {missing_note:?}"
            );
        }

        #[test]
        fn task_ok_note_is_nonblank_and_structured_shape_matches_the_kind(raw in replies()) {
            for kind in [
                TaskKind::TranslateWord,
                TaskKind::ExplainCode,
                TaskKind::TranslateSentence,
                TaskKind::ImageExplain,
                TaskKind::General,
            ] {
                if let Ok((note, structured)) = validate_task(kind, &raw) {
                    prop_assert!(!note.trim().is_empty(), "an accepted note must be non-blank");
                    let shape_matches = matches!(
                        (&kind, &structured),
                        (TaskKind::TranslateWord, OutcomeStructured::WordCard { .. })
                            | (TaskKind::ExplainCode, OutcomeStructured::Code { .. })
                            | (
                                TaskKind::TranslateSentence
                                    | TaskKind::ImageExplain
                                    | TaskKind::General,
                                OutcomeStructured::Plain { .. }
                            )
                    );
                    prop_assert!(shape_matches, "{kind:?} must land on its contract variant");
                    let trimmed = raw.trim();
                    if let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) {
                        prop_assert_eq!(
                            Some(note.as_str()),
                            value.get("note").and_then(|v| v.as_str()),
                            "the accepted note is the reply's note field verbatim"
                        );
                    } else {
                        return Err(TestCaseError::fail(
                            "an accepted task reply must parse back as JSON",
                        ));
                    }
                }
            }
        }

        #[test]
        fn classify_ok_choice_is_normalized_and_argmax_decides(raw in replies()) {
            if let Ok(choice) = validate_classify(&raw) {
                let entries = &choice.probabilities.entries;
                prop_assert!(!entries.is_empty(), "an accepted table keeps the named entries");
                let mut sum = 0.0;
                let mut previous = 0usize;
                for (name, value) in entries.iter() {
                    let index = CLASSIFY_CATEGORY_NAMES
                        .iter()
                        .position(|key| key == name)
                        .expect("an accepted entry names a template category");
                    prop_assert!(
                        index >= previous,
                        "entries keep the template order: {name} after position {previous}"
                    );
                    previous = index;
                    prop_assert!(
                        value.is_finite() && (0.0..=1.0).contains(value),
                        "every normalized entry is a finite value in the unit range: {value}"
                    );
                    sum += value;
                }
                prop_assert!(
                    (sum - 1.0).abs() < 1e-9,
                    "the distribution sums to one within the last-digit error: {sum}"
                );
                let Some((name, top)) = choice.probabilities.argmax() else {
                    return Err(TestCaseError::fail(
                        "a non-empty distribution always has an argmax",
                    ));
                };
                let Some(kind) = super::classify_kind(name) else {
                    return Err(TestCaseError::fail(
                        "an accepted argmax category must map onto a task kind",
                    ));
                };
                prop_assert_eq!(choice.kind, kind, "the argmax category decides the kind");
                prop_assert_eq!(
                    choice.probabilities.confidence(choice.kind),
                    Some(top),
                    "the decided category's confidence is the argmax value"
                );
            }
        }
    }
}
