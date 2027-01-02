//! 触发前场景探针，即场景探针端口的系统（Linux）实现：前台应用加安全输入态，
//! 按会话档分派（分派住会话模块的档位判定，档位是装配期的一次取值）。
//!
//! X11 档：前台应用取自活动窗口的进程号（协议底座的扩展窗口管理提示查询），
//! 再读进程表（/proc）下该进程的可执行文件路径：套标识字段（bundle_id）填
//! 可执行文件名（含扩展名），名称字段（name）填映像名去扩展名的进程名——
//! 与系统（Windows）的进程名语义一致、与系统（macOS）的套标识语义不同
//! （移植方案写明的语义漂移，进程名表合并前敏感应用名单两平台各持一份，
//! 匹配对象见防护模块）。应用自己的浮层也是 X11 窗口，“前台是自己”照常
//! 成立。
//!
//! Wayland 档：前台应用取最近一次选区事件的来源应用（移植方案 5.7；先行
//! 实测 S3（d）：活动窗口属性对原生 Wayland 窗口不可靠，X11 查询在此档不
//! 作前台事实的来源）。来源应用由选区停顿触发源的监听线程在选区事件到达
//! 时经记录入口（record_source_app）写进共享槽——监听线程持有唯一的写路
//! 径，探针只读：总线对端进程号由监听线程按连接名解析（缓存后复用），进
//! 程名按进程表（/proc）的可执行文件路径读出，是否自身按进程号相等判定。
//! 槽里只留最近一次事件的来源：解析不出（连接退场、对端进程号查不到、进
//! 程已退出）按无来源覆盖，不沿用上一次的应用名冒充本次来源。
//!
//! 安全输入态恒为关：两个会话档都没有可查询的安全输入开关，密码框防护由
//! 敏感应用名单承担。前台事实缺席——X11 档的活动窗口或进程号读不到，
//! Wayland 档尚无选区事件或来源解析不出——返回空事实，闸门按“无事实”放
//! 行（探针读不到不该升级成拦截）。两档都是纯查询：不索取权限、不改状态、
//! 读不到选区内容。

use std::path::PathBuf;
use std::process;
use std::sync::{Mutex, PoisonError};

use gloss_core::guard::{FrontApp, SceneFacts};
use gloss_core::ports::SceneProbe;

use super::session::{SessionProfile, profile};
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
    front_app_for(profile())
}

fn front_app_for(session: &SessionProfile) -> Option<FrontApp> {
    match session {
        SessionProfile::X11 => x11_front_app(),
        SessionProfile::Wayland => wayland_front_app(),
        SessionProfile::Unsupported => None,
    }
}

fn x11_front_app() -> Option<FrontApp> {
    let connection = x11::connect().ok()?;
    let pid = x11::active_window_process_id(&connection).ok()??;
    let image = process_image(pid)?;
    let image_path = image.to_string_lossy();
    let (file, stem) = image_name(&image_path)?;
    Some(FrontApp {
        bundle_id: Some(file.to_owned()),
        name: Some(stem.to_owned()),
        is_self: pid == process::id(),
    })
}

fn wayland_front_app() -> Option<FrontApp> {
    front_app_from(SOURCE_SLOT.latest())
}

static SOURCE_SLOT: SourceSlot = SourceSlot(Mutex::new(None));

pub(crate) fn record_source_app(pid: Option<u32>, is_self: bool) {
    SOURCE_SLOT.record(source_process(pid), is_self);
}

fn source_process(pid: Option<u32>) -> Option<String> {
    pid.and_then(process_image)
        .and_then(|image| image_name(&image.to_string_lossy()).map(|(file, _)| file.to_owned()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SourceApp {
    process: String,
    is_self: bool,
}

#[derive(Debug, Default)]
struct SourceSlot(Mutex<Option<SourceApp>>);

impl SourceSlot {
    fn record(&self, process: Option<String>, is_self: bool) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) =
            process.map(|process| SourceApp { process, is_self });
    }

    fn latest(&self) -> Option<SourceApp> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

fn front_app_from(source: Option<SourceApp>) -> Option<FrontApp> {
    let source = source?;
    let (file, stem) = image_name(&source.process)?;
    Some(FrontApp {
        bundle_id: Some(file.to_owned()),
        name: Some(stem.to_owned()),
        is_self: source.is_self,
    })
}

pub(crate) fn process_image(pid: u32) -> Option<PathBuf> {
    std::fs::read_link(PathBuf::from(format!("/proc/{pid}/exe"))).ok()
}

pub(crate) fn image_name(path: &str) -> Option<(&str, &str)> {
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

    #[test]
    fn unsupported_sessions_report_no_front_app() {
        assert!(
            front_app_for(&SessionProfile::Unsupported).is_none(),
            "outside both tiers the probe honestly has no facts"
        );
    }

    #[test]
    fn wayland_front_app_follows_the_recorded_source() {
        assert!(
            front_app_for(&SessionProfile::Wayland).is_none(),
            "before the first selection event the slot is empty: no facts, the gate \
             lets the trigger pass"
        );
        record_source_app(Some(process::id()), true);
        let app = front_app_for(&SessionProfile::Wayland)
            .expect("the recorded own process becomes the front app");
        assert!(app.is_self, "the self flag travels through the shared slot");
        assert!(
            app.bundle_id.is_some_and(|name| !name.is_empty()),
            "the recorded process name resolves from the /proc image path"
        );
        record_source_app(None, false);
        assert!(
            front_app_for(&SessionProfile::Wayland).is_none(),
            "a source that cannot be resolved clears the slot instead of leaving \
             the previous app pretending to be the current one"
        );
    }

    #[test]
    fn the_recorded_process_maps_to_both_identities_and_self_flag() {
        let app = front_app_from(Some(SourceApp {
            process: "app.bin".to_owned(),
            is_self: true,
        }))
        .expect("a recorded process name yields a front app");
        assert_eq!(app.bundle_id.as_deref(), Some("app.bin"));
        assert_eq!(app.name.as_deref(), Some("app"));
        assert!(
            app.is_self,
            "the self flag travels with the recorded source verbatim"
        );
    }

    #[test]
    fn a_cleared_slot_reports_no_front_app() {
        assert!(
            front_app_from(None).is_none(),
            "no recorded source means no facts, never a fabricated app"
        );
    }

    #[test]
    fn the_slot_keeps_only_the_latest_source() {
        let slot = SourceSlot::default();
        assert!(slot.latest().is_none(), "a fresh slot has no source");
        slot.record(Some("first".to_owned()), false);
        assert_eq!(
            slot.latest(),
            Some(SourceApp {
                process: "first".to_owned(),
                is_self: false
            })
        );
        slot.record(Some("second".to_owned()), true);
        assert_eq!(
            slot.latest(),
            Some(SourceApp {
                process: "second".to_owned(),
                is_self: true
            }),
            "a later event replaces the earlier source app wholesale"
        );
    }

    #[test]
    fn an_unresolvable_source_clears_the_slot() {
        let slot = SourceSlot::default();
        slot.record(Some("keepassxc".to_owned()), false);
        slot.record(None, false);
        assert!(
            slot.latest().is_none(),
            "a source that cannot be resolved must not leave the previous app \
             pretending to be the current one"
        );
    }

    #[test]
    fn the_own_process_image_resolves_by_pid() {
        let process = source_process(Some(process::id()));
        assert!(
            process.is_some_and(|name| !name.is_empty()),
            "the running test process has a readable exe image"
        );
        assert_eq!(source_process(None), None);
        assert!(
            source_process(Some(u32::MAX)).is_none(),
            "a pid without a /proc entry yields no process name"
        );
    }
}
