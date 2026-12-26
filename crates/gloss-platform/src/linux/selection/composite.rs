//! 组合读取器（系统（Linux））：取材链路如实降级为平台未支持。
//!
//! 取词主路与兜底的提供方随移植批次接线（无障碍总线读选区、注入式模拟复
//! 制，方案 5.4 与 5.5）；在此之前读取入口交回平台未支持的失败卡，装配契
//! 约取用本模块保证三平台单一形状，取材链路不出假实现。取材轮次闩锁句柄
//! 的消费属于兜底通道，随提供方批次一并接线。
//!
//! 端口契约定义在核心层（gloss-core）的端口模块，实现方与调用方共用同一
//! 契约（读取须在平台事件线程上调用）。

use gloss_core::domain::model::GlossError;
use gloss_core::ports::{TextAcquirer, TextRead, TextSettle};

use crate::clipboard::WatchRoundFlag;

#[derive(Debug)]
pub struct CompositeReader;

impl CompositeReader {
    pub fn new(_round: WatchRoundFlag) -> Self {
        Self
    }
}

impl TextAcquirer for CompositeReader {
    fn read(&mut self) -> TextRead {
        TextRead::new(Err(GlossError::PlatformUnsupported), TextSettle::idle())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, atomic::AtomicBool};

    use gloss_core::domain::model::GlossError;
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
