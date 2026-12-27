//! 组合读取器的系统（Linux）绑定：取材链路如实降级为平台未支持。
//!
//! 组合判定、让渡调度与读等待预算住平台中立共享层（common）；本模块绑定
//! 两个如实降级的提供方——无障碍总线主路与注入式模拟复制兜底的读取入口
//! 都交回平台未支持（见 atspi 与 clipboard），组合通道对“读不到”先落兜
//! 底再原样上抛，取材链路不出假实现。系统（Linux）没有激活闸门，让渡耗
//! 尽与“读不到”直接落兜底；提供方接线后本模块的组合接线形状不变。取材
//! 轮次闩锁句柄随兜底读取器交入。
//!
//! 端口契约定义在核心层（gloss-core）的端口模块，实现方与调用方共用同一
//! 契约（读取须在平台事件线程上调用）。

use gloss_core::ports::{TextAcquirer, TextRead, TextSettle};

use crate::clipboard::WatchRoundFlag;
use crate::common::composite::acquire;
use crate::selection::atspi::AtspiReader;
use crate::selection::clipboard::ClipboardFallbackReader;

pub struct CompositeReader {
    atspi: AtspiReader,
    clipboard: ClipboardFallbackReader,
}

impl CompositeReader {
    pub fn new(round: WatchRoundFlag) -> Self {
        Self {
            atspi: AtspiReader::new(),
            clipboard: ClipboardFallbackReader::new(round),
        }
    }
}

impl TextAcquirer for CompositeReader {
    fn read(&mut self) -> TextRead {
        let CompositeReader { atspi, clipboard } = self;
        acquire(
            || atspi.read(),
            false,
            None,
            || {
                let (outcome, settle) = clipboard.read();
                (outcome, TextSettle::deferred(move || settle.finish()))
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, atomic::AtomicBool};

    use gloss_core::model::GlossError;
    use gloss_core::ports::TextAcquirer;

    use super::CompositeReader;
    use crate::clipboard::ClipboardWatchSource;

    #[test]
    fn read_reports_platform_unsupported_and_settles_idle() {
        let watch = ClipboardWatchSource::new(Arc::new(AtomicBool::new(false)));
        let mut reader = CompositeReader::new(watch.round_flag());
        let (outcome, settle) = reader.read().into_parts();
        assert_eq!(outcome, Err(GlossError::PlatformUnsupported));
        settle.finish();
    }
}
