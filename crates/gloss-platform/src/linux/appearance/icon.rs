//! 应用图标适配器（Linux）：端口实现为无操作。
//!
//! 系统（Linux）没有程序坞（Dock）式的运行时图标装配面：浮层窗口图标随
//! 窗口建立设定，桌面入口（desktop entry）的图标由条目内容承担，运行期
//! 没有要补装的东西。端口实现保持恒成功的无操作，调用方的启动序不因平台
//! 差异走失败分支。

use gloss_core::model::GlossError;
use gloss_core::ports::AppIcon;

#[derive(Debug, Default, Clone, Copy)]
pub struct SystemAppIcon;

impl SystemAppIcon {
    pub fn new() -> Self {
        Self
    }
}

impl AppIcon for SystemAppIcon {
    fn install(&self, _png: &[u8]) -> Result<(), GlossError> {
        Ok(())
    }
}
