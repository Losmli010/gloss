//! 全局鼠标监听（系统（Linux））：触发源如实缺席，划词手势整体降级。
//!
//! 全局输入订阅的提供方随移植批次落地（X11 档为输入扩展的原始按钮事件，
//! 后续批次接线）；在此之前触发源交回“缺席”，并置位降级标志——应用侧的
//! 既有降级缝据此提示划词不可用，取材链路不出假实现。监听线程名、订阅面
//! 与手势判定的三平台共用形状在平台中立共享层（common），本模块不新增
//! 订阅面。

use std::sync::{Arc, atomic::AtomicBool};

pub use crate::common::gesture::MouseSource;

impl MouseSource {
    pub fn spawn() -> (Option<Self>, Arc<AtomicBool>) {
        (None, Arc::new(AtomicBool::new(true)))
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
