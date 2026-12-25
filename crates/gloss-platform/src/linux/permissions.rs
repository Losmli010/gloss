//! 事件权限的预检与授权引导（Linux）：无系统级授权门的恒放行实现。
//!
//! 两个会话档都不索取任何系统授权：预检恒放行、引导为无操作、授权监视恒
//! 不触发，与系统（Windows）同形；无障碍开关翻转的一次性告知由桌面通知
//! 承担，不经本端口。

use gloss_core::ports::PermissionProbe;

pub struct SystemPermissionProbe;

impl PermissionProbe for SystemPermissionProbe {
    fn preflight(&self) -> bool {
        true
    }

    fn request(&self) -> bool {
        true
    }

    fn watch(&self, _grant_pending: bool) -> Box<dyn FnMut() -> bool + Send> {
        Box::new(|| false)
    }
}
