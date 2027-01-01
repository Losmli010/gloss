//! 剪贴板兜底读取（模拟复制）：系统（Linux）绑定。
//!
//! 无障碍总线读不到选区时的兜底通道的绑定面：装配骨架与共享流程（平台中立
//! 共享层）只经绑定束触板，本模块提供系统（Linux）的原语——写盘归因基线取
//! 归属通知的累计数；快照保文本，板上无文本时保图片目标（image/png）的字
//! 节，板上无人占归属（空板）按空板保全、恢复轮清板（与另两个平台同界，
//! 空板不再是兜底的放弃理由），其余取不到或超限放弃兜底（只保两种内容，
//! 富文本在兜底后丢失，记为行为差异）；还原经跨平台兜底库（arboard）写回
//! 文本或图像，写盘数按单次写回恰一次占归属自报；写入确认监视以归属通知
//! 累计数承载代数——注入前由本应用占住剪贴板归属并放入哨兵（选区宿主应
//! 答哨兵取用，本应用自身的占归属不进累计数），归属离开自己（他人占归
//! 属）即确认，读回等于哨兵占位串的轮次按未复制处理（桌面剪贴板管理器一
//! 类外部组件会在注入窗口内对哨兵占归属即时抢注）；注入复制快捷键走测试
//! 扩展（XTest）注入（x11 目录的注入底座），键码按当前键表跨组解析，解析
//! 不出返回平台未支持——解析先于占归属与注入，未支持的布局不触用户剪贴
//! 板与键盘。注入前置一步会话档闸门，Wayland 档取材链路适配的注入限制落
//! 此（方案 5.5 与实测记录 S3）：X11 档所有窗口都是 X11 窗口，直通不付活
//! 动窗口查询；Wayland 档先读活动窗口（x11 目录的窗口管理提示查询），活动
//! 窗口缺席即焦点在原生 Wayland 窗口（属性取零，实测记录 S3（d）），注入
//! 本就到不了目标，不注入直接返回平台未支持、不占归属、不触用户键盘——这
//! 类应用既然能触发，主路多半读得到；档位外的会话不注入。会话档闸门之后
//! 还有一道前台闸门（X11 档照付活动窗口与进程表查询，档位闸门本身不再免
//! 查询）：注入把复制键序送进焦点窗口，终类应用把它当中断
//! 信号（SIGINT）而非复制，误注入会打断前台正在跑的命令并在命令行留下
//! 中断回显（^C）；焦点窗口的进程名（活动窗口进程号读进程表）命中终类名单即先行
//! 拒绝（平台未支持，不占归属、不触键盘），名单外与解析不出（无进程号、
//! 进程退场）照常注入——读不到事实不升级成拦截。名单是常见终类进程名的
//! 保守集合，匹配不区分拉丁字母大小写，终类之外的应用不受影响。失败轮的收尾
//! 有一处例外于共享流程的“一律不恢复”：注入未确认时归属仍在自己的哨兵，
//! 板上的哨兵是本轮副产物，收尾照常按快照恢复（空板即清板）——否则用户
//! 的剪贴板被哨兵顶替且永不还原，残留的哨兵还会让下一轮快照读取去等自家
//! 不在位的应答（跨平台兜底库逐格式超时，一次读取可拖到二十余秒）。读取
//! 在平台事件线程上调用，收尾同线程。
//!
//! 第一层测试不需要真机：快照与还原的保全与放弃判定用纯函数断言，快照的图
//! 像半边经协议底座的内存流假显示服务预置；注入键序与确认监视的账目语义随
//! 各自底座与共享流程的用例锁定；一轮完整的注入选取（快照、注入、确认、读
//! 回与还原）需要真实显示服务与前台的划词目标，落真机人工测试。

use arboard::Clipboard;
use arboard::ImageData;
use std::io::Cursor;

use gloss_core::log::{debug, error, info, thread};
use gloss_core::model::GlossError;
use x11rb::rust_connection::RustConnection;

use crate::clipboard::{WatchRoundFlag, clipboard_change_count};
use crate::common::fallback::{
    FallbackBindings, FallbackSettle, RESTORE_ATTEMPTS, RESTORE_RETRY_DELAY, RestoreOutcome,
    read_with_fallback, restore_with_retry,
};
use crate::common::image::MAX_PIXELS;
use crate::linux::scene;
use crate::linux::session::{SessionProfile, profile};
use crate::linux::x11;

const SENTINEL_TEXT: &str = "gloss-clipboard-sentinel";

#[derive(Debug, Default, Clone)]
pub struct ClipboardFallbackReader {
    round: WatchRoundFlag,
}

impl ClipboardFallbackReader {
    pub fn new(round: WatchRoundFlag) -> Self {
        Self { round }
    }

    pub(crate) fn read(&mut self) -> (Result<String, GlossError>, FallbackSettle<SavedContent>) {
        let (outcome, settle) = read_with_fallback(
            self.round.clone(),
            FallbackBindings {
                pre_count: || clipboard_change_count().unwrap_or(0),
                snapshot: snapshot_decision,
                restore: restore_and_log,
                monitor: clipboard_change_count,
                inject: inject_copy_key,
                board_claimed: || x11::selection::shared_clipboard_held(),
            },
        );
        (decline_sentinel_readback(outcome), settle)
    }
}

fn decline_sentinel_readback(outcome: Result<String, GlossError>) -> Result<String, GlossError> {
    match outcome {
        Ok(text) if text == SENTINEL_TEXT => {
            debug!(
                thread = thread::EVENT,
                "sentinel text read back: an external owner re-claimed during the \
                 injection window, fallback declined"
            );
            Err(GlossError::SelectionUnavailable)
        }
        outcome => outcome,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SavedContent {
    Empty,
    Text(String),
    Image(Vec<u8>),
}

fn snapshot_decision(read_text: Result<String, arboard::Error>) -> Option<SavedContent> {
    match read_text {
        Ok(text) => Some(SavedContent::Text(text)),
        Err(arboard::Error::ContentNotAvailable) => preserved_image(),
        Err(_) => {
            debug!(
                thread = thread::EVENT,
                "clipboard text read failed, fallback declined"
            );
            None
        }
    }
}

fn preserved_image() -> Option<SavedContent> {
    preserved_decision(x11::selection::shared_read_png(), || {
        x11::selection::shared_clipboard_owner_present()
    })
}

fn preserved_decision(
    png: Result<Option<Vec<u8>>, GlossError>,
    owner_present: impl FnOnce() -> Option<bool>,
) -> Option<SavedContent> {
    match png {
        Ok(Some(bytes)) => Some(SavedContent::Image(bytes)),
        Ok(None) => match owner_present() {
            Some(false) => Some(SavedContent::Empty),
            Some(true) => {
                debug!(
                    thread = thread::EVENT,
                    "non-text board content cannot be preserved, fallback declined"
                );
                None
            }
            None => {
                debug!(
                    thread = thread::EVENT,
                    "clipboard owner unknown, fallback declined"
                );
                None
            }
        },
        Err(err) => {
            debug!(
                thread = thread::EVENT,
                error = %err,
                "clipboard image read failed, fallback declined"
            );
            None
        }
    }
}

fn inject_copy_key() -> Result<(), GlossError> {
    let claim = || x11::selection::shared_claim_with_sentinel(SENTINEL_TEXT);
    match x11::test::inject_copy(injection_gate, claim) {
        Ok(()) => Ok(()),
        Err(err @ GlossError::PlatformUnsupported) => {
            debug!(
                thread = thread::EVENT,
                "fallback injection unsupported: focus outside X11, a terminal \
                 front app, or copy keysym missing on the current keymap"
            );
            Err(err)
        }
        Err(err) => {
            debug!(
                thread = thread::EVENT,
                error = %err,
                "copy key injection failed"
            );
            Err(GlossError::SelectionUnavailable)
        }
    }
}

fn injection_gate(connection: &RustConnection) -> Result<(), GlossError> {
    let window = x11::active_window(connection);
    let front = match &window {
        Ok(Some(window)) => front_process(connection, *window),
        _ => None,
    };
    gate_for(profile(), window, front.as_deref())
}

fn gate_for(
    session: &SessionProfile,
    active_window: Result<Option<u32>, GlossError>,
    front: Option<&str>,
) -> Result<(), GlossError> {
    session_gate(session, active_window)?;
    terminal_gate(front)
}

fn session_gate(
    session: &SessionProfile,
    active_window: Result<Option<u32>, GlossError>,
) -> Result<(), GlossError> {
    match session {
        SessionProfile::X11 => Ok(()),
        SessionProfile::Wayland => match active_window {
            Ok(Some(_)) => Ok(()),
            Ok(None) => Err(GlossError::PlatformUnsupported),
            Err(err) => Err(err),
        },
        SessionProfile::Unsupported => Err(GlossError::PlatformUnsupported),
    }
}

fn terminal_gate(front: Option<&str>) -> Result<(), GlossError> {
    let Some(name) = front else {
        return Ok(());
    };
    if TERMINAL_PROCESSES.contains(&name.to_ascii_lowercase().as_str()) {
        info!(
            thread = thread::EVENT,
            front = name,
            "copy injection skipped: the front app is a terminal, Ctrl+C would \
             signal it instead of copying"
        );
        return Err(GlossError::PlatformUnsupported);
    }
    Ok(())
}

const TERMINAL_PROCESSES: [&str; 19] = [
    "alacritty",
    "foot",
    "gnome-terminal",
    "gnome-terminal-server",
    "kgx",
    "kitty",
    "konsole",
    "lxterminal",
    "mate-terminal",
    "ptyxis",
    "qterminal",
    "st",
    "terminator",
    "tilix",
    "urxvt",
    "wezterm-gui",
    "xfce4-terminal",
    "xterm",
    "yakuake",
];

fn front_process(connection: &RustConnection, window: u32) -> Option<String> {
    let pid = x11::window_process_id(connection, window).ok()??;
    let image = scene::process_image(pid)?;
    let image_path = image.to_string_lossy();
    let (_, stem) = scene::image_name(&image_path)?;
    Some(stem.to_owned())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum RestoreStage {
    #[default]
    Clipboard,
    Clear,
    Set,
    Write,
}

fn restore_and_log(saved: &SavedContent) -> u64 {
    let outcome = restore_with_retry(RESTORE_ATTEMPTS, RESTORE_RETRY_DELAY, || {
        restore_once(saved)
    });
    if !outcome.ok {
        error!(
            thread = thread::EVENT,
            stage = ?outcome.stage,
            writes = outcome.writes,
            "failed to restore clipboard"
        );
    }
    outcome.writes
}

fn restore_once(saved: &SavedContent) -> RestoreOutcome<RestoreStage> {
    let settled = RestoreOutcome {
        ok: true,
        writes: 1,
        stage: RestoreStage::Clipboard,
        status: 0,
    };
    let failure = match saved {
        SavedContent::Empty => Clipboard::new()
            .map_err(|_| RestoreStage::Clipboard)
            .and_then(|mut board| board.clear().map_err(|_| RestoreStage::Clear))
            .err(),
        SavedContent::Text(text) => Clipboard::new()
            .and_then(|mut board| board.set_text(text.to_owned()))
            .err()
            .map(|_| RestoreStage::Set),
        SavedContent::Image(png) => restore_image(png).err().map(|_| RestoreStage::Write),
    };
    match failure {
        Some(stage) => {
            debug!(thread = thread::EVENT, ?stage, "restore attempt failed");
            RestoreOutcome {
                ok: false,
                writes: 0,
                stage,
                status: 0,
            }
        }
        None => settled,
    }
}

fn restore_image(png: &[u8]) -> Result<(), GlossError> {
    let (width, height) = png_dimensions(png)?;
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        debug!(
            thread = thread::EVENT,
            width, height, "snapshot image exceeds the pixel budget, restore declined"
        );
        return Err(GlossError::ImageTooLarge);
    }
    let rgba = image::load_from_memory(png)
        .map_err(|_| GlossError::ImageUnavailable)?
        .into_rgba8();
    let dims = |axis: u32| usize::try_from(axis).map_err(|_| GlossError::ImageUnavailable);
    let mut board = Clipboard::new().map_err(|_| GlossError::ImageUnavailable)?;
    board
        .set_image(ImageData {
            width: dims(width)?,
            height: dims(height)?,
            bytes: rgba.into_raw().into(),
        })
        .map_err(|_| GlossError::ImageUnavailable)?;
    Ok(())
}

fn png_dimensions(png: &[u8]) -> Result<(u32, u32), GlossError> {
    image::ImageReader::with_format(Cursor::new(png), image::ImageFormat::Png)
        .into_dimensions()
        .map_err(|_| GlossError::ImageUnavailable)
}

#[cfg(test)]
mod tests {
    use gloss_core::model::GlossError;

    use super::decline_sentinel_readback;
    use super::gate_for;
    use super::{SENTINEL_TEXT, SavedContent, preserved_decision, snapshot_decision};
    use crate::common::image::MAX_SELECTION_BYTES;
    use crate::linux::session::SessionProfile;
    use crate::linux::x11::selection::tests_harness::{encoded_png_2x2, install_connected_host};

    #[test]
    fn a_sentinel_readback_declines_the_round() {
        assert_eq!(
            decline_sentinel_readback(Ok(SENTINEL_TEXT.to_owned())),
            Err(GlossError::SelectionUnavailable),
            "a clipboard manager re-claiming mid-round surfaces as the sentinel, \
             not as a selection"
        );
        assert_eq!(
            decline_sentinel_readback(Ok("real selection".to_owned())),
            Ok("real selection".to_owned()),
            "a genuine readback passes through untouched"
        );
        assert_eq!(
            decline_sentinel_readback(Err(GlossError::SelectionUnavailable)),
            Err(GlossError::SelectionUnavailable),
            "failed rounds pass through untouched"
        );
    }

    #[test]
    fn snapshot_keeps_readable_text_verbatim() {
        assert_eq!(
            snapshot_decision(Ok("preset".to_owned())),
            Some(SavedContent::Text("preset".to_owned()))
        );
    }

    #[test]
    fn a_textless_board_is_preserved_as_png_bytes() {
        let installed = install_connected_host();
        let png = encoded_png_2x2();
        installed.server.stage_png(&png);
        assert_eq!(
            snapshot_decision(Err(arboard::Error::ContentNotAvailable)),
            Some(SavedContent::Image(png.clone())),
            "an image board is preserved raw so the injected copy stays affordable"
        );
    }

    #[test]
    fn an_empty_board_is_preserved_as_empty() {
        let installed = install_connected_host();
        assert_eq!(
            snapshot_decision(Err(arboard::Error::ContentNotAvailable)),
            Some(SavedContent::Empty),
            "a board nobody owns is faithfully restorable by clearing, so the \
             fallback proceeds instead of declining"
        );
        drop(installed);
    }

    #[test]
    fn a_board_with_nothing_preservable_declines_the_round() {
        let installed = install_connected_host();
        installed.server.claim(0x0777);
        installed.server.stage_targets(&[0x0777]);
        assert_eq!(
            snapshot_decision(Err(arboard::Error::ContentNotAvailable)),
            None,
            "a textless board with an owner but without an image cannot be \
             faithfully restored"
        );
    }

    #[test]
    fn an_unqueryable_owner_is_not_assumed_empty() {
        assert_eq!(
            preserved_decision(Ok(None), || None),
            None,
            "when the owner cannot be queried the board is not presumed empty: \
             restoring would clear content that was never preserved"
        );
        assert_eq!(
            preserved_decision(Ok(None), || Some(true)),
            None,
            "an owner without text or image is not preservable"
        );
        assert_eq!(
            preserved_decision(Ok(Some(vec![7, 7])), || None),
            Some(SavedContent::Image(vec![7, 7])),
            "a readable image is preserved without consulting the owner"
        );
    }

    #[test]
    fn a_failed_image_read_declines_without_consulting_the_owner() {
        assert_eq!(
            preserved_decision(Err(GlossError::ImageUnavailable), || {
                panic!("the owner query must not run after a failed image read")
            }),
            None,
            "an oversize or incremental image declines the round as before"
        );
    }

    #[test]
    fn a_failed_text_read_declines_the_round() {
        assert_eq!(
            snapshot_decision(Err(arboard::Error::Unknown {
                description: "x".into()
            })),
            None,
            "a text read failure other than content-not-available declines the round"
        );
    }

    #[test]
    fn an_oversize_or_unavailable_image_declines_the_round() {
        let installed = install_connected_host();
        installed
            .server
            .stage_oversize_png(&[0xff; 16], MAX_SELECTION_BYTES as u32);
        assert_eq!(
            snapshot_decision(Err(arboard::Error::ContentNotAvailable)),
            None,
            "an image beyond the single-reply transfer shape cannot be preserved"
        );
    }

    #[test]
    fn an_undecodable_snapshot_declines_the_restore() {
        let err = super::restore_image(b"not a png".as_ref())
            .expect_err("an undecodable snapshot cannot be restored");
        assert_eq!(err, GlossError::ImageUnavailable);
    }

    #[test]
    fn the_x11_tier_gate_never_consults_the_active_window_answer() {
        assert_eq!(
            gate_for(&SessionProfile::X11, Ok(Some(0x2a)), None),
            Ok(()),
            "an active X11 window injects as before"
        );
        assert_eq!(
            gate_for(&SessionProfile::X11, Ok(None), None),
            Ok(()),
            "every window in the X11 tier is an X11 window, so an absent \
             active-window answer needs no gate"
        );
        assert_eq!(
            gate_for(
                &SessionProfile::X11,
                Err(GlossError::Config("x11: down".into())),
                None
            ),
            Ok(()),
            "the tier never consults the query, so a failed query cannot block it"
        );
    }

    #[test]
    fn the_wayland_tier_injects_only_over_an_active_x11_window() {
        assert_eq!(
            gate_for(&SessionProfile::Wayland, Ok(Some(0x2a)), None),
            Ok(()),
            "focus on an X11 (XWayland) window keeps the fallback injectable"
        );
        assert_eq!(
            gate_for(&SessionProfile::Wayland, Ok(None), None),
            Err(GlossError::PlatformUnsupported),
            "a native wayland window holding focus zeroes the active window \
             (S3(d)): injection never reaches it, decline without injecting"
        );
    }

    #[test]
    fn an_unresolvable_active_window_surfaces_the_query_failure() {
        let err = GlossError::Config("x11: down".into());
        assert_eq!(
            gate_for(&SessionProfile::Wayland, Err(err.clone()), None),
            Err(err),
            "an undecidable focus propagates the query failure instead of \
             pretending the window is native"
        );
    }

    #[test]
    fn the_unsupported_tier_declines_the_injection() {
        assert_eq!(
            gate_for(&SessionProfile::Unsupported, Ok(Some(0x2a)), None),
            Err(GlossError::PlatformUnsupported),
            "outside both tiers there is no injection to gate"
        );
    }

    #[test]
    fn a_terminal_front_app_declines_the_injection_before_any_keyboard() {
        assert_eq!(
            gate_for(
                &SessionProfile::X11,
                Ok(Some(0x2a)),
                Some("gnome-terminal-server")
            ),
            Err(GlossError::PlatformUnsupported),
            "Ctrl+C in a terminal signals the foreground command instead of \
             copying, so the injection declines"
        );
        assert_eq!(
            gate_for(&SessionProfile::X11, Ok(Some(0x2a)), Some("XTERM")),
            Err(GlossError::PlatformUnsupported),
            "the terminal list matches ASCII case-insensitively"
        );
        assert_eq!(
            gate_for(&SessionProfile::Wayland, Ok(Some(0x2a)), Some("konsole")),
            Err(GlossError::PlatformUnsupported),
            "the terminal gate rides on top of the session gate for both tiers"
        );
    }

    #[test]
    fn a_non_terminal_front_app_keeps_the_injection() {
        assert_eq!(
            gate_for(&SessionProfile::X11, Ok(Some(0x2a)), Some("firefox")),
            Ok(()),
            "apps that treat Ctrl+C as copy keep the fallback"
        );
        assert_eq!(
            gate_for(
                &SessionProfile::X11,
                Ok(Some(0x2a)),
                Some("terminal-emulator")
            ),
            Ok(()),
            "a name outside the conservative list is not presumed a terminal"
        );
    }

    #[test]
    fn an_unresolvable_front_app_does_not_block_the_injection() {
        assert_eq!(
            gate_for(&SessionProfile::X11, Ok(Some(0x2a)), None),
            Ok(()),
            "a missing process name is not upgraded into a block"
        );
    }
}
