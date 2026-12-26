//! 单实例认领：实例守卫端口的系统（Windows）实现。
//!
//! 恒为主实例：首版暂不做真实单实例（移植方案的显式非目标），认领恒返
//! 回主实例；激活回调登记与主实例现身请求都无从发生，落为无操作。真实
//! 单实例随后续批次再立，行为差异收在本模块头，不在调用方分支。

use gloss_core::model::GlossError;
use gloss_core::ports::{InstanceGuard, InstanceRole};

pub struct SystemInstanceGuard;

pub fn system_instance_guard() -> SystemInstanceGuard {
    SystemInstanceGuard
}

impl InstanceGuard for SystemInstanceGuard {
    fn claim(&self) -> Result<InstanceRole, GlossError> {
        Ok(InstanceRole::Primary)
    }

    fn on_activate(&self, _handler: Box<dyn Fn() + Send>) {}

    fn activate_primary(&self) -> Result<(), GlossError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claim_reports_primary_and_skips_activation_path() {
        let guard = SystemInstanceGuard;
        assert_eq!(guard.claim(), Ok(InstanceRole::Primary));
        guard.on_activate(Box::new(|| {}));
        assert_eq!(guard.activate_primary(), Ok(()));
    }
}
