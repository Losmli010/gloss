//! 判定器测试夹具：适配器与旧判定器两个测试模块共用的最小构造器——判定
//! 结果到类别集合的折算、三类结构化产物的构造与在场断言。仅在测试编译
//! （声明点开关测试编译）可见，生产构建不含本件；测试的验收意图随两测试模
//! 块的记录文件。

use gloss_plumb::core::ids::RuleId;

use crate::task::{OutcomeStructured, TaskInput, TaskOutcome};

pub(crate) fn outcome(
    kind: crate::task::TaskKind,
    note: &str,
    structured: OutcomeStructured,
) -> TaskOutcome {
    TaskOutcome {
        kind,
        note: note.to_owned(),
        structured,
        degraded: false,
        lang_violations: Vec::new(),
    }
}

pub(crate) fn text_input(text: &str) -> TaskInput {
    TaskInput::Text {
        text: text.to_owned(),
    }
}

pub(crate) fn plain(examples: &[&str]) -> OutcomeStructured {
    OutcomeStructured::Plain {
        examples: examples.iter().map(|s| (*s).to_owned()).collect(),
    }
}

pub(crate) fn word_card(phonetic: Option<&str>, examples: &[&str]) -> OutcomeStructured {
    OutcomeStructured::WordCard {
        phonetic: phonetic.map(str::to_owned),
        examples: examples.iter().map(|s| (*s).to_owned()).collect(),
    }
}

pub(crate) fn code(examples: &[&str]) -> OutcomeStructured {
    OutcomeStructured::Code {
        examples: examples.iter().map(|s| (*s).to_owned()).collect(),
        code_language: None,
    }
}

pub(crate) fn has(violations: &[super::LangCategory], category: super::LangCategory) -> bool {
    violations.contains(&category)
}

pub(crate) fn rule_id(raw: &str) -> RuleId {
    RuleId::parse(raw).unwrap_or_else(|error| panic!("fixture rule id must parse: {error}"))
}
