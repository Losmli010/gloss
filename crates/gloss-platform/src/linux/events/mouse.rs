//! 全局鼠标监听（系统（Linux）绑定）：触发源按会话档选提供方。X11 档与
//! 系统（macOS）、系统（Windows）同一种触发（拖选释放），输入提供方是输
//! 入底座（x11/input）的原始按钮事件监听闭包，经共享层的监听装配入口
//! （spawn_listening）接线，手势判定状态机零改动复用；Wayland 档的选区停
//! 顿提供方住选区模块（selection）；档位之外如实交回“缺席”并置位降级标
//! 志——应用侧的既有降级缝据此提示划词不可用，取材链路不出假实现。两档
//! 的取材链路都以无障碍树为前提，装配入口在分派前幂等触发一次无障碍开关
//! 的打开与一次性告知（dbus/a11y），档位之外不动系统状态。会话档判定住
//! 会话模块（session），档位是装配期的一次取值，不随运行期变化。监听线
//! 程名、订阅面与手势判定的三平台共用形状在平台中立共享层（common），本
//! 模块不新增订阅面。

use std::sync::{Arc, atomic::AtomicBool};

use crate::linux::dbus::a11y;
use crate::linux::events::selection;
use crate::linux::session::{SessionProfile, profile};
use crate::linux::x11::input;

pub use crate::common::gesture::MouseSource;

impl MouseSource {
    pub fn spawn() -> (Option<Self>, Arc<AtomicBool>) {
        let profile = profile();
        a11y::enable_at_assembly(profile);
        spawn_for(profile)
    }
}

fn spawn_for(profile: &SessionProfile) -> (Option<MouseSource>, Arc<AtomicBool>) {
    match profile {
        SessionProfile::X11 => MouseSource::spawn_listening(input::create, input::run),
        SessionProfile::Wayland => selection::spawn(),
        SessionProfile::Unsupported => (None, Arc::new(AtomicBool::new(true))),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::*;

    #[test]
    fn an_unsupported_profile_hands_back_an_absent_source_with_the_degraded_flag_set() {
        let (source, degraded) = spawn_for(&SessionProfile::Unsupported);
        assert!(
            source.is_none(),
            "the platform must not hand back a fabricated gesture source"
        );
        assert!(
            degraded.load(Ordering::Relaxed),
            "an absent trigger source must surface as the degraded flag"
        );
    }

    #[test]
    fn the_wayland_profile_delegates_to_the_pause_provider_slot() {
        let (source, degraded) = spawn_for(&SessionProfile::Wayland);
        assert!(
            source.is_none(),
            "the pause provider must not hand back a fabricated gesture source"
        );
        assert!(
            degraded.load(Ordering::Relaxed),
            "an unwired pause provider must surface as the degraded flag"
        );
    }
}
