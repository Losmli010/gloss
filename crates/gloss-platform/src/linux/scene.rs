//! 触发前场景探针，即场景探针端口的系统（Linux）实现：前台应用加安全输入态。
//!
//! 前台应用取自活动窗口的进程号（协议底座的扩展窗口管理提示查询），再读
//! 进程表（/proc）下该进程的可执行文件路径：套标识字段（bundle_id）填可
//! 执行文件名（含扩展名），名称字段（name）填映像名去扩展名的进程名——
//! 与系统（Windows）的进程名语义一致、与系统（macOS）的套标识语义不同
//! （移植方案写明的语义漂移，进程名表合并前敏感应用名单两平台各持一份，
//! 匹配对象见防护模块）。安全输入态恒为关：两个会话档都没有可查询的安全
//! 输入开关，密码框防护由敏感应用名单承担。活动窗口缺席——无窗口管理器，
//! 或 Wayland 会话下原生窗口持有焦点而活动窗口属性指向不到它们——或进程
//! 号读不到时返回空事实，闸门按“无事实”放行（探针读不到不该升级成拦截）。
//! 两者都是纯查询：不索取权限、不改状态、读不到选区内容。

use std::path::PathBuf;
use std::process;

use gloss_core::guard::{FrontApp, SceneFacts};
use gloss_core::ports::SceneProbe;

use super::x11;

#[derive(Debug, Default)]
pub struct SystemSceneProbe;

impl SceneProbe for SystemSceneProbe {
    fn facts(&self) -> SceneFacts {
        SceneFacts {
            secure_input: false,
            front_app: frontmost_app(),
        }
    }
}

fn frontmost_app() -> Option<FrontApp> {
    let connection = x11::connect().ok()?;
    let pid = x11::active_window_process_id(&connection).ok()??;
    let image = process_image(pid)?;
    let image_path = image.to_string_lossy();
    let (file, stem) = image_name(&image_path)?;
    let identity = FrontApp {
        bundle_id: Some(file.to_owned()),
        name: Some(stem.to_owned()),
        is_self: pid == process::id(),
    };
    Some(identity)
}

fn process_image(pid: u32) -> Option<PathBuf> {
    std::fs::read_link(PathBuf::from(format!("/proc/{pid}/exe"))).ok()
}

fn image_name(path: &str) -> Option<(&str, &str)> {
    let file = path.rsplit('/').next()?;
    if file.is_empty() {
        return None;
    }
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    Some((file, stem))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proc_image_name_survives_full_path_extraction() {
        assert_eq!(image_name("/usr/bin/code"), Some(("code", "code")));
        assert_eq!(
            image_name("/opt/apps/1password/1password"),
            Some(("1password", "1password"))
        );
        assert_eq!(image_name("bare"), Some(("bare", "bare")));
        assert_eq!(
            image_name("/opt/dir/multi.dot.name.bin"),
            Some(("multi.dot.name.bin", "multi.dot.name"))
        );
        assert_eq!(
            image_name("/usr/bin/"),
            None,
            "a bare directory path names no app"
        );
    }

    #[test]
    fn scene_probe_facts_have_secure_input_off_and_optional_front_app() {
        let facts = SystemSceneProbe.facts();
        assert!(
            !facts.secure_input,
            "the secure-input flag has no Linux query and stays off"
        );
        if let Some(app) = facts.front_app {
            assert!(
                app.bundle_id
                    .as_deref()
                    .is_some_and(|value| !value.is_empty())
                    || app.name.as_deref().is_some_and(|value| !value.is_empty()),
                "a reported front app must carry at least one usable identity"
            );
        }
    }
}
