//! 无障碍总线读选区（系统（Linux）绑定）：取词主路的如实降级骨架。
//!
//! 无障碍总线的读选区提供方随移植批次接线：定位焦点元素、取选区起止偏移
//! 与按偏移取文本，全部经总线调用且单次调用设超时、总时长落在共享组合通
//! 道的读等待预算内，取词长度不超过共享层的选区字节上限；在此之前读取入
//! 口如实交回平台未支持，组合通道据此落兜底，取材链路不出假实现。构造零
//! 系统调用：读取器不持总线连接与元素状态，提供方接线后构造形状不变。
//! 系统（Linux）没有激活闸门的对应物，权限拒绝语义不存在，读不到即落兜
//! 底。读取须在平台事件线程上调用。
//!
//! 端口契约定义在核心层（gloss-core）的端口模块，实现方与调用方共用同一
//! 契约。

use gloss_core::model::GlossError;

#[derive(Debug, Default, Clone, Copy)]
pub struct AtspiReader;

impl AtspiReader {
    pub fn new() -> Self {
        Self
    }

    pub fn read(&mut self) -> Result<String, GlossError> {
        Err(GlossError::PlatformUnsupported)
    }
}

#[cfg(test)]
mod tests {
    use gloss_core::model::GlossError;

    use super::AtspiReader;

    #[test]
    fn read_reports_platform_unsupported_while_the_provider_is_unwired() {
        let mut reader = AtspiReader::new();
        assert_eq!(
            reader.read(),
            Err(GlossError::PlatformUnsupported),
            "an unwired main path must not fabricate selection text"
        );
    }
}
