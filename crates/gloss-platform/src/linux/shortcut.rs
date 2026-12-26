//! 桌面入口装配（Linux）：保证用户应用目录的桌面项指向当前可执行文件。
//!
//! 便携压缩包即安装形态，可执行文件落到哪里，桌面入口就应在哪里：每次
//! 启动幂等重建一份桌面项文件，目标与图标都取当前可执行文件——应用原位
//! 更新后路径不变，入口自然保持有效；可执行文件被挪动或更新换位后，重建
//! 让入口始终跟随实际位置，省去旧入口的读回比对——内容相同则不落盘，
//! 原子换名写入（临时文件加改名）。目标行按桌面项引用规则整体双引号包裹，
//! 双引号内转义四个可转义字符——反斜杠、双引号、美元符与反引号；含保留
//! 字符的路径（撇号、与号、括号等）随整体引用一并安全。窗口类标识
//! （StartupWMClass）与界面窗口的类名一致，启动器据此把运行中的窗口归到
//! 本入口；类名常量经模块面公开导出，浮层批次显式设窗口类名时消费这一份
//! 单源。图标指向与可执行文件同目录的位图（PNG），文件缺席时退回主题
//! 图标名，交给桌面主题解析。入口名取打包名（Gloss），失败只向调用方
//! 报错（降级路径），不阻断启动。

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use gloss_core::model::GlossError;
use gloss_core::ports::DesktopShortcut;

const ENTRY_FILE_NAME: &str = "gloss.desktop";
const APP_DIR_NAME: &str = "applications";
const ENTRY_NAME: &str = "Gloss";
pub const WM_CLASS: &str = "gloss";
const ICON_FILE_NAME: &str = "gloss.png";
const THEME_ICON_NAME: &str = "gloss";

pub struct SystemDesktopShortcut;

impl DesktopShortcut for SystemDesktopShortcut {
    fn ensure(&self) -> Result<(), GlossError> {
        let exe = env::current_exe()
            .map_err(|err| GlossError::Config(format!("locate running executable: {err}")))?;
        let apps_dir = applications_dir()?;
        let icon = exe.parent().map_or_else(
            || PathBuf::from(ICON_FILE_NAME),
            |parent| parent.join(ICON_FILE_NAME),
        );
        let entry = entry_text(&exe.to_string_lossy(), &icon_value(&icon));
        write_entry(&apps_dir.join(ENTRY_FILE_NAME), &entry)
    }
}

fn applications_dir() -> Result<PathBuf, GlossError> {
    let dirs = directories::BaseDirs::new()
        .ok_or_else(|| GlossError::Config("cannot determine the user data directory".into()))?;
    Ok(dirs.data_dir().join(APP_DIR_NAME))
}

fn entry_text(exe: &str, icon: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName={ENTRY_NAME}\nExec={}\nIcon={icon}\n\
         StartupWMClass={WM_CLASS}\n",
        quoted(exe)
    )
}

fn quoted(path: &str) -> String {
    let escaped = path
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('$', "\\$")
        .replace('`', "\\`");
    format!("\"{escaped}\"")
}

fn icon_value(png: &Path) -> String {
    if png.is_file() {
        png.to_string_lossy().into_owned()
    } else {
        THEME_ICON_NAME.to_owned()
    }
}

fn write_entry(file: &Path, entry: &str) -> Result<(), GlossError> {
    if fs::read_to_string(file).is_ok_and(|text| text == entry) {
        return Ok(());
    }
    let parent = file.parent().ok_or_else(|| {
        GlossError::Config(format!("entry path {} has no parent", file.display()))
    })?;
    fs::create_dir_all(parent)
        .map_err(|err| GlossError::Config(format!("create {}: {err}", parent.display())))?;
    let tmp = parent.join(format!("{}.{}.tmp", ENTRY_FILE_NAME, std::process::id()));
    fs::write(&tmp, entry)
        .map_err(|err| GlossError::Config(format!("write {}: {err}", tmp.display())))?;
    if let Err(err) = fs::rename(&tmp, file) {
        #[allow(clippy::let_underscore_must_use)]
        let _ = fs::remove_file(&tmp);
        return Err(GlossError::Config(format!(
            "rename {} -> {}: {err}",
            tmp.display(),
            file.display()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_text_carries_type_name_exec_icon_and_wm_class() {
        let text = entry_text("/opt/gloss/gloss", "/opt/gloss/gloss.png");

        assert!(text.starts_with("[Desktop Entry]\n"), "got: {text:?}");
        assert!(text.contains("Type=Application\n"));
        assert!(text.contains("Name=Gloss\n"));
        assert!(
            text.contains("Exec=\"/opt/gloss/gloss\"\n"),
            "got: {text:?}"
        );
        assert!(text.contains("Icon=/opt/gloss/gloss.png\n"));
        assert!(text.ends_with("StartupWMClass=gloss\n"));
    }

    #[test]
    fn exec_paths_are_quoted_whole_and_escape_the_four_escapable_characters() {
        assert_eq!(quoted("/opt/gloss/gloss"), "\"/opt/gloss/gloss\"");
        assert_eq!(quoted("/opt/my apps/gloss"), "\"/opt/my apps/gloss\"");
        assert_eq!(
            quoted("/home/o'brien/apps/gloss"),
            "\"/home/o'brien/apps/gloss\""
        );
        assert_eq!(quoted("/opt/a&b/gloss"), "\"/opt/a&b/gloss\"");
        assert_eq!(quoted("/opt/app(2)/gloss"), "\"/opt/app(2)/gloss\"");
        assert_eq!(quoted("/opt/a\"b/gloss"), "\"/opt/a\\\"b/gloss\"");
        assert_eq!(quoted("/opt/a\\b/gloss"), "\"/opt/a\\\\b/gloss\"");
        assert_eq!(quoted("/opt/a$b/gloss"), "\"/opt/a\\$b/gloss\"");
        assert_eq!(quoted("/opt/a`b/gloss"), "\"/opt/a\\`b/gloss\"");
    }

    #[test]
    fn icon_value_falls_back_to_the_theme_name_when_the_png_is_missing() {
        let dir = tempfile::tempdir().expect("tempdir should create");
        let png = dir.path().join("gloss.png");
        assert_eq!(icon_value(&png), THEME_ICON_NAME);

        std::fs::write(&png, b"png").expect("write should succeed");
        assert_eq!(icon_value(&png), png.to_string_lossy());
    }

    #[test]
    fn write_entry_creates_the_file_then_stays_quiet_and_follows_moves() {
        let dir = tempfile::tempdir().expect("tempdir should create");
        let file = dir.path().join("applications").join(ENTRY_FILE_NAME);

        write_entry(&file, "first").expect("first write should succeed");
        assert_eq!(
            std::fs::read_to_string(&file).expect("read should succeed"),
            "first"
        );

        write_entry(&file, "first").expect("identical rewrite should stay quiet");
        assert_eq!(
            std::fs::read_to_string(&file).expect("read should succeed"),
            "first"
        );

        write_entry(&file, "moved").expect("rewrite should succeed");
        assert_eq!(
            std::fs::read_to_string(&file).expect("read should succeed"),
            "moved"
        );
        let leftovers: Vec<_> = std::fs::read_dir(dir.path().join("applications"))
            .expect("read_dir should succeed")
            .collect();
        assert_eq!(
            leftovers.len(),
            1,
            "no temp files may remain: {leftovers:?}"
        );
    }
}
