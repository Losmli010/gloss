//! 剪贴板兜底读取（模拟复制）：系统（Linux）绑定，如实降级骨架。
//!
//! 注入式模拟复制兜底的绑定面——基线计数（归属通知累计数）、快照与还原、
//! 写入确认监视与注入复制快捷键（扩展（XTest）注入）——随移植批次接线；
//! 在此之前兜底轮如实交回平台未支持与空结清，不触用户剪贴板，组合通道对
//! 兜底失败照常上抛。取材轮次闩锁句柄收下不消费：写盘轮次归因属兜底通道，
//! 随提供方接线一并落位，先收参数保组合读取器的构造单一形状。读取须在平
//! 台事件线程上调用，收尾同线程。

use gloss_core::model::GlossError;
use gloss_core::ports::TextSettle;

use crate::clipboard::WatchRoundFlag;

#[derive(Debug, Default)]
pub struct ClipboardFallbackReader;

impl ClipboardFallbackReader {
    pub fn new(_round: WatchRoundFlag) -> Self {
        Self
    }

    pub(crate) fn read(&mut self) -> (Result<String, GlossError>, TextSettle) {
        (Err(GlossError::PlatformUnsupported), TextSettle::idle())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, atomic::AtomicBool};

    use gloss_core::model::GlossError;

    use super::ClipboardFallbackReader;
    use crate::clipboard::ClipboardWatchSource;

    #[test]
    fn read_declines_the_round_with_platform_unsupported_and_an_idle_settle() {
        let watch = ClipboardWatchSource::new(Arc::new(AtomicBool::new(false)));
        let mut reader = ClipboardFallbackReader::new(watch.round_flag());
        let (outcome, settle) = reader.read();
        assert_eq!(
            outcome,
            Err(GlossError::PlatformUnsupported),
            "an unwired fallback must not touch the user's clipboard"
        );
        settle.finish();
    }
}
