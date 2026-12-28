//! 组合读取器的系统（Linux）绑定：无障碍总线主路接上共享组合通道，兜底
//! 读取器保持如实降级（注入式模拟复制随移植批次接线）。
//!
//! 组合判定、让渡调度与读等待预算住平台中立共享层（common）；本模块绑定
//! 取材两端——主路是无障碍总线的焦点元素读选区（selection/atspi），兜底
//! 在接线前交回平台未支持（selection/clipboard），组合通道对“读不到”先
//! 落兜底再原样上抛。系统（Linux）没有激活闸门，唤醒应答取假，让渡耗尽
//! 与“读不到”直接落兜底；兜底接线后本模块的组合接线形状不变。取材轮次
//! 闩锁句柄随兜底读取器交入。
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
