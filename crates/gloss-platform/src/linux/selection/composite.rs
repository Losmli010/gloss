//! 组合读取器的系统（Linux）绑定：无障碍总线主路与主选区直读中段接上共
//! 享组合通道，兜底读取器接注入式模拟复制。
//!
//! 组合判定、让渡调度与读等待预算住平台中立共享层（common）；本模块绑定
//! 取材两端——中段折叠进主路闭包：主路（无障碍总线的焦点元素读选区）报
//! 空选区时先试主选区直读（无副作用的注入前中段），主路读不到（非空选区
//! 的失败）不改道，照旧落兜底；兜
//! 底是注入式模拟复制（selection/clipboard），组合通道对“读不到”先落兜
//! 底再原样上抛。空选区的让渡调度同时覆盖主路与中段——主选区晚落的写盘
//! 也让得出。系统（Linux）没有激活闸门，唤醒应答取假，让渡耗尽与“读不
//! 到”直接落兜底。取材轮次闩锁句柄随兜底读取器交入。
//!
//! 端口契约定义在核心层（gloss-core）的端口模块，实现方与调用方共用同一
//! 契约（读取须在平台事件线程上调用）。

use gloss_core::model::GlossError;
use gloss_core::ports::{TextAcquirer, TextRead, TextSettle};

use crate::clipboard::WatchRoundFlag;
use crate::common::composite::acquire;
use crate::selection::atspi::AtspiReader;
use crate::selection::clipboard::ClipboardFallbackReader;
use crate::selection::primary::PrimaryReader;

pub struct CompositeReader {
    atspi: AtspiReader,
    primary: PrimaryReader,
    clipboard: ClipboardFallbackReader,
}

impl CompositeReader {
    pub fn new(round: WatchRoundFlag) -> Self {
        Self {
            atspi: AtspiReader::new(),
            primary: PrimaryReader::new(),
            clipboard: ClipboardFallbackReader::new(round),
        }
    }
}

impl TextAcquirer for CompositeReader {
    fn read(&mut self) -> TextRead {
        let CompositeReader {
            atspi,
            primary,
            clipboard,
        } = self;
        acquire(
            || {
                atspi.read().or_else(|err| match err {
                    GlossError::SelectionEmpty => primary.read(),
                    err => Err(err),
                })
            },
            false,
            None,
            || {
                let (outcome, settle) = clipboard.read();
                (outcome, TextSettle::deferred(move || settle.finish()))
            },
        )
    }
}
