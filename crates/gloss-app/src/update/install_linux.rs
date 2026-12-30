//! 整包原位替换（系统（Linux）实现）：恢复可执行位并重启拉起新可执行文件。
//!
//! 平铺载荷的解压与安装编排住两平台共用模块（install_flat）——系统（Windows）与系统
//! （Linux）同形；换名腾位、回滚与错误契约住共享核心（install_shared）。本文件承载平台
//! 差异：换装就位后先恢复新可执行文件的可执行位，再直接拉起新进程，当前进程随后退出——
//! 可执行文件能在改名后的原路径上存活，正是腾位策略的前提。

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

pub use super::install_shared::InstallError;

pub fn install(zip: &Path) -> Result<(), InstallError> {
    super::install_flat::install(zip, relaunch)
}

fn relaunch(exe: &Path) -> Result<(), InstallError> {
    restore_exec_bit(exe)?;
    spawn(exe)
}

fn restore_exec_bit(exe: &Path) -> Result<(), InstallError> {
    let mut permissions = std::fs::metadata(exe)
        .map_err(|err| InstallError::Replace(format!("stat new exe: {err}")))?
        .permissions();
    permissions.set_mode(permissions.mode() | 0o111);
    std::fs::set_permissions(exe, permissions)
        .map_err(|err| InstallError::Replace(format!("restore exec bit: {err}")))
}

fn spawn(exe: &Path) -> Result<(), InstallError> {
    Command::new(exe)
        .spawn()
        .map(|_| ())
        .map_err(|err| InstallError::Relaunch(format!("spawn new exe: {err}")))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "gloss-install-linux-test-{tag}-{}",
            std::process::id()
        ));
        drop(std::fs::remove_dir_all(&dir));
        std::fs::create_dir_all(&dir).expect("work dir");
        dir
    }

    fn write_with_mode(dir: &Path, name: &str, mode: u32) -> PathBuf {
        let exe = dir.join(name);
        std::fs::write(&exe, b"new-exe").expect("exe file");
        let mut permissions = std::fs::metadata(&exe).expect("meta").permissions();
        permissions.set_mode(mode);
        std::fs::set_permissions(&exe, permissions).expect("chmod");
        exe
    }

    #[test]
    fn restore_exec_bit_on_a_non_executable_file_grants_all_classes() {
        let dir = temp_dir("restore");
        let exe = write_with_mode(&dir, "gloss", 0o644);

        restore_exec_bit(&exe).expect("restore must succeed");
        let mode = std::fs::metadata(&exe).expect("meta").permissions().mode();
        assert_eq!(
            mode & 0o111,
            0o111,
            "the executable bit must be restored for owner, group and other"
        );
    }

    #[test]
    fn restore_exec_bit_keeps_the_rest_of_the_mode() {
        let dir = temp_dir("keep-mode");
        let exe = write_with_mode(&dir, "gloss", 0o600);

        restore_exec_bit(&exe).expect("restore must succeed");
        let mode = std::fs::metadata(&exe).expect("meta").permissions().mode();
        assert_eq!(mode & 0o777, 0o711, "only the executable bits may flip");
    }
}
