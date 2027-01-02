//! 主选区（PRIMARY）直读器：系统（Linux）兜底链的注入前中段。
//!
//! 无障碍总线读不到选区时、注入式模拟复制之前，先直读主选区：终类应用的
//! 划词把选区写在主选区上，主路在多数终类读不到而注入又被终类闸门拒绝
//! （复制键序在终类是中断信号而非复制），直读是无副作用的中段——只发起一
//! 次选区转换请求，不占剪贴板归属、不触用户键盘。只认统一码文本目标
//! （UTF8_STRING）的单次直传应答，其余形态按交付不出处理（选区传输模块的
//! 直读边界）；应答
//! 缺席或为空按空选区上抛，链路继续落注入兜底。
//!
//! 新鲜度覆盖门：主选区的归属变更时刻（选区传输模块的主选区账本）与手势
//! 按压时刻（共享手势槽）同钟可比，共享谓词判定“变更不早于按压再让过一
//! 个双击间隔”——只采纳本次手势期间（含双击扩展的前半击）变更过的主选
//! 区；更早的陈旧选区（非文本宿主上的误划）按空选区处理，链路照常落注入
//! 兜底。按压槽缺席或变更时刻读不到不设门（读不到事实不设门）。
//!
//! 连接缺席与协议失败如实上抛读取不可用，组合通道据此落注入兜底；读取在
//! 平台事件线程上调用。与另两个平台的主路读取器形状对齐：构造加读取两个
//! 公开项。
//!
//! 第一层测试不需要真机：覆盖门用共享手势槽的测试装置压出，直读面由选区
//! 传输模块的内存流假显示服务预置。

use gloss_core::log::{debug, thread};
use gloss_core::model::GlossError;

use crate::common::gesture;
use crate::linux::x11;

#[derive(Debug, Default, Clone)]
pub struct PrimaryReader;

impl PrimaryReader {
    pub fn new() -> Self {
        Self
    }

    pub fn read(&mut self) -> Result<String, GlossError> {
        let text = shape(x11::selection::shared_read_primary_text())?;
        let Some(text) = text else {
            debug!(thread = thread::EVENT, "primary selection delivers no text");
            return Err(GlossError::SelectionEmpty);
        };
        if !gesture::primary_selection_covers_last_drag(
            x11::selection::shared_primary_last_change_ms(),
        ) {
            debug!(
                thread = thread::EVENT,
                "primary selection predates the last gesture, stale text declined"
            );
            return Err(GlossError::SelectionEmpty);
        }
        debug!(
            thread = thread::EVENT,
            chars = text.chars().count(),
            "primary selection adopted"
        );
        Ok(text)
    }
}

fn shape(outcome: Result<Option<String>, GlossError>) -> Result<Option<String>, GlossError> {
    outcome.map_err(|err| {
        debug!(
            thread = thread::EVENT,
            error = %err,
            "primary selection read failed"
        );
        GlossError::SelectionUnavailable
    })
}

#[cfg(test)]
mod tests {
    use gloss_core::model::GlossError;

    use super::PrimaryReader;
    use crate::common::gesture::{SLOT_LOCK, set_last_drag_press_ms_for_test};
    use crate::linux::x11::selection::tests_harness::install_connected_host;

    const WORDS: &str = "terminal words";

    #[test]
    fn a_fresh_primary_selection_is_adopted() {
        let _guard = SLOT_LOCK.lock().unwrap();
        set_last_drag_press_ms_for_test(400);
        let installed = install_connected_host();
        installed.server.stage_primary_text(WORDS.as_bytes());
        installed.server.claim_primary_at(0x2222, 500);
        let mut reader = PrimaryReader::new();
        assert_eq!(
            reader.read(),
            Ok(WORDS.to_owned()),
            "a selection claimed after the press is this gesture's text"
        );
        set_last_drag_press_ms_for_test(0);
    }

    #[test]
    fn a_primary_selection_older_than_the_gesture_declines_as_empty() {
        let _guard = SLOT_LOCK.lock().unwrap();
        set_last_drag_press_ms_for_test(2000);
        let installed = install_connected_host();
        installed.server.stage_primary_text(WORDS.as_bytes());
        installed.server.claim_primary_at(0x2222, 500);
        let mut reader = PrimaryReader::new();
        assert_eq!(
            reader.read(),
            Err(GlossError::SelectionEmpty),
            "text claimed long before the press is a stale selection, the chain \
             moves on to the injection fallback"
        );
        set_last_drag_press_ms_for_test(0);
    }

    #[test]
    fn without_a_press_record_or_a_change_clock_the_gate_stays_open() {
        let _guard = SLOT_LOCK.lock().unwrap();
        set_last_drag_press_ms_for_test(0);
        let installed = install_connected_host();
        installed.server.stage_primary_text(WORDS.as_bytes());
        installed.server.claim_primary_at(0x2222, 500);
        let mut reader = PrimaryReader::new();
        assert_eq!(
            reader.read(),
            Ok(WORDS.to_owned()),
            "no drag record means no gate"
        );

        set_last_drag_press_ms_for_test(2000);
        drop(installed);
        let installed = install_connected_host();
        installed.server.stage_primary_text(WORDS.as_bytes());
        let mut reader = PrimaryReader::new();
        assert_eq!(
            reader.read(),
            Ok(WORDS.to_owned()),
            "a missing change clock opens the gate, the read is never declined \
             for a missing fact"
        );
        set_last_drag_press_ms_for_test(0);
    }

    #[test]
    fn an_absent_or_unreadable_answer_maps_to_the_chain_semantics() {
        let installed = install_connected_host();
        let mut reader = PrimaryReader::new();
        assert_eq!(
            reader.read(),
            Err(GlossError::SelectionEmpty),
            "no owner and no reply read as an empty selection, not a failure"
        );
        drop(installed);

        let installed = install_connected_host();
        installed.server.drop_connection();
        let mut reader = PrimaryReader::new();
        assert_eq!(
            reader.read(),
            Err(GlossError::SelectionUnavailable),
            "a broken connection surfaces as unavailable, the composite channel \
             falls to the injection fallback"
        );
        drop(installed);
    }
}
