//! 判定器测试夹具：判定器各内联测试模块共用的最小构造器——判定结果到类别
//! 集合的折算、两类结构化产物的构造、在场断言与任务契约字符事实的替身。
//! 仅在测试编译（声明点开关测试编译）可见，生产构建不含本件；测试的验收
//! 意图随测试模块的记录文件。

use crate::task::{OutcomeStructured, TaskInput, TaskOutcome};

use super::contract;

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

pub(crate) fn contract_facts() -> contract::Facts {
    contract::Facts {
        curly: ('“', '”'), // i18n:allow 字符事实替身数据，非界面文案——镜像事实表的测试夹具
        brackets: &[('（', '）'), ('(', ')')], // i18n:allow 字符事实替身数据，非界面文案——镜像事实表的测试夹具
        finals: &['。', '！', '？', '.', '!', '?'], // i18n:allow 字符事实替身数据，非界面文案——镜像事实表的测试夹具
        han: &[(0x3400, 0x4DBF), (0x4E00, 0x9FFF), (0xF900, 0xFAFF)],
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

pub(crate) fn has(violations: &[super::LangCategory], category: super::LangCategory) -> bool {
    violations.contains(&category)
}
