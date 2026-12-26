//! 会话画像：进程内唯一的登录会话档判定结果。
//!
//! 档位三值：X11 档、Wayland 档与不支持。判定只读两个环境变量——会话类型
//! 标记（XDG_SESSION_TYPE）与显示服务在场标记（DISPLAY），在首次使用时经
//! 一次初始化锁（OnceLock）计算并缓存：会话类型取 X11 或未设置而显示服务
//! 在场，判 X11 档；会话类型取 Wayland 且显示服务在场，判 Wayland 档；其余
//! 判不支持。首次计算记一行信息日志便于诊断；Wayland 会话而显示服务缺席时
//! 改记带指引的错误日志，不静默。档位是系统（Linux）目录的内部能力，不出
//! 本目录。

#![allow(dead_code)]

use std::env;
use std::sync::OnceLock;

use gloss_core::log::{error, info};

const SESSION_TYPE_ENV: &str = "XDG_SESSION_TYPE";
const DISPLAY_ENV: &str = "DISPLAY";

#[derive(Debug, Clone, Copy)]
pub(crate) enum SessionProfile {
    X11,
    Wayland,
    Unsupported,
}

pub(crate) fn profile() -> &'static SessionProfile {
    static PROFILE: OnceLock<SessionProfile> = OnceLock::new();
    PROFILE.get_or_init(|| {
        let session_type = env::var(SESSION_TYPE_ENV).ok();
        let display_present = env::var_os(DISPLAY_ENV).is_some_and(|value| !value.is_empty());
        let profile = detect(session_type.as_deref(), display_present);
        match (session_type.as_deref(), display_present, profile) {
            (Some("wayland"), false, SessionProfile::Unsupported) => error!(
                "wayland session without XWayland (DISPLAY unset): overlay windows cannot be \
                 created; install XWayland or log in to an Xorg session, then start Gloss again"
            ),
            _ => info!(profile = ?profile, "session profile resolved"),
        }
        profile
    })
}

fn detect(session_type: Option<&str>, display_present: bool) -> SessionProfile {
    match session_type {
        Some("x11") => SessionProfile::X11,
        None if display_present => SessionProfile::X11,
        Some("wayland") if display_present => SessionProfile::Wayland,
        _ => SessionProfile::Unsupported,
    }
}

#[cfg(test)]
mod tests {
    use super::{SessionProfile, detect};

    #[test]
    fn an_x11_session_type_maps_to_the_x11_tier() {
        assert!(matches!(detect(Some("x11"), true), SessionProfile::X11));
        assert!(matches!(detect(Some("x11"), false), SessionProfile::X11));
    }

    #[test]
    fn an_unset_session_type_with_a_display_maps_to_the_x11_tier() {
        assert!(matches!(detect(None, true), SessionProfile::X11));
    }

    #[test]
    fn a_wayland_session_type_with_a_display_maps_to_the_wayland_tier() {
        assert!(matches!(
            detect(Some("wayland"), true),
            SessionProfile::Wayland
        ));
    }

    #[test]
    fn a_wayland_session_type_without_a_display_is_unsupported() {
        assert!(matches!(
            detect(Some("wayland"), false),
            SessionProfile::Unsupported
        ));
    }

    #[test]
    fn unrecognized_session_kinds_fall_to_unsupported() {
        assert!(matches!(detect(None, false), SessionProfile::Unsupported));
        assert!(matches!(
            detect(Some("tty"), true),
            SessionProfile::Unsupported
        ));
        assert!(matches!(
            detect(Some(""), true),
            SessionProfile::Unsupported
        ));
    }
}
