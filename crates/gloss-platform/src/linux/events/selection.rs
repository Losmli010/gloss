//! 选区停顿触发源：系统（Linux）Wayland 档的触发提供方骨架。
//!
//! 无障碍总线的选区变更事件订阅与停顿合并的触发提供方随移植批次接线；
//! 在此之前装配入口如实交回缺席与置真的降级标志，消费方走既有降级缝，
//! 取材链路不出假实现。监听线程名与手势判定的共用形状在平台中立共享层
//! （common），本模块不新增订阅面。

use std::sync::{Arc, atomic::AtomicBool};

use crate::common::gesture::MouseSource;

pub(super) fn spawn() -> (Option<MouseSource>, Arc<AtomicBool>) {
    (None, Arc::new(AtomicBool::new(true)))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::spawn;

    #[test]
    fn spawn_hands_back_an_absent_source_with_the_degraded_flag_set() {
        let (source, degraded) = spawn();
        assert!(
            source.is_none(),
            "the pause trigger must not hand back a fabricated gesture source"
        );
        assert!(
            degraded.load(Ordering::Relaxed),
            "an absent trigger provider must surface as the degraded flag"
        );
    }
}
