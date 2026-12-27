//! 全局鼠标监听（系统（Linux）绑定）：触发源按会话档选提供方，提供方接
//! 线前划词手势整体降级。
//!
//! X11 档的输入提供方（输入扩展的原始按钮事件）随移植批次接线，Wayland
//! 档的选区停顿提供方住选区模块（selection）；在此之前各档的装配入口都
//! 如实交回“缺席”并置位降级标志——应用侧的既有降级缝据此提示划词不可
//! 用，取材链路不出假实现。会话档判定住会话模块（session），档位是装配
//! 期的一次取值，不随运行期变化。监听线程名、订阅面与手势判定的三平台
//! 共用形状在平台中立共享层（common），本模块不新增订阅面。

use std::sync::{Arc, atomic::AtomicBool};

use crate::linux::events::selection;
use crate::linux::session::{SessionProfile, profile};

pub use crate::common::gesture::MouseSource;

impl MouseSource {
    pub fn spawn() -> (Option<Self>, Arc<AtomicBool>) {
        match profile() {
            SessionProfile::Wayland => selection::spawn(),
            SessionProfile::X11 | SessionProfile::Unsupported => {
                (None, Arc::new(AtomicBool::new(true)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::*;

    #[test]
    fn spawn_hands_back_an_absent_source_with_the_degraded_flag_set() {
        let (source, degraded) = MouseSource::spawn();
        assert!(
            source.is_none(),
            "the platform must not hand back a fabricated gesture source"
        );
        assert!(
            degraded.load(Ordering::Relaxed),
            "an absent trigger source must surface as the degraded flag"
        );
    }
}
