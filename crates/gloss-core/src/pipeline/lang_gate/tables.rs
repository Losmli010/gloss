//! 判定常量表：任务策略与档案映射——任务的标记语言（markdown）能力与容
//! 器开关，任务加目标语言到规范包档案的映射，音标字段专用档案号。字符事
//! 实全部归规范包（括号对、弯引号定界、句末标点面经契约结构件取用，判定
//! 规则随档案走），本模块只按任务组合策略，无字符事实。

use crate::model::Lang;
use crate::task::TaskKind;

pub(crate) struct TaskPolicy {
    pub(crate) markdown_allowed: bool,
    pub(crate) quote_container: bool,
}

pub(crate) fn task_policy(kind: TaskKind) -> TaskPolicy {
    match kind {
        TaskKind::ExplainCode => TaskPolicy {
            markdown_allowed: true,
            quote_container: false,
        },
        TaskKind::General => TaskPolicy {
            markdown_allowed: true,
            quote_container: true,
        },
        TaskKind::TranslateWord | TaskKind::TranslateSentence | TaskKind::ImageExplain => {
            TaskPolicy {
                markdown_allowed: false,
                quote_container: true,
            }
        }
    }
}

pub(crate) fn profile_id(kind: TaskKind, target: &Lang) -> &'static str {
    let markup = matches!(kind, TaskKind::ExplainCode | TaskKind::General);
    match (target, markup) {
        (Lang::Zh, true) => "popup_zh_markup",
        (Lang::Zh, false) => "popup_zh_plain",
        (Lang::En, true) => "popup_en_markup",
        (Lang::En, false) => "popup_en_plain",
    }
}

pub(crate) const PHONETIC_PROFILE: &str = "popup_phonetic";
