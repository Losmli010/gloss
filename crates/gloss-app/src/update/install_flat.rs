//! 平铺载荷原位替换（系统（Windows）与系统（Linux）共用）：压缩包（zip）解压与平铺安装编排。
//!
//! 载荷锚点为当前可执行文件——解包现场里与锚点同名的文件所在目录为载荷根，其下每个直接
//! 子项一条目。提取统一走进程内压缩包（zip）库；换名腾位与回滚的执行、可写性门禁与错误
//! 契约住共享核心（install_shared），任一步失败全量回滚。平台差异只住各实现文件——重启
//! 命令与系统（Linux）的恢复可执行位；分派在更新模块的声明处，本文件零平台条件编译。

use std::path::Path;

use super::install_shared::{InstallError, PayloadSpec, replace};

pub fn install(
    zip: &Path,
    relaunch: impl Fn(&Path) -> Result<(), InstallError>,
) -> Result<(), InstallError> {
    let exe = std::env::current_exe().map_err(|_| InstallError::NotABundle)?;
    let spec = PayloadSpec {
        exe_name: exe.file_name().map(|name| name.to_os_string()),
    };
    replace(zip, &exe, &spec, extract_zip)?;
    relaunch(&exe)
}

fn extract_zip(zip: &Path, unpack: &Path) -> Result<(), InstallError> {
    let file =
        std::fs::File::open(zip).map_err(|err| InstallError::Unzip(format!("open zip: {err}")))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|err| InstallError::Unzip(format!("read zip: {err}")))?;
    archive
        .extract(unpack)
        .map_err(|err| InstallError::Unzip(format!("extract zip: {err}")))
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::path::PathBuf;

    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "gloss-install-flat-test-{tag}-{}",
            std::process::id()
        ));
        drop(std::fs::remove_dir_all(&dir));
        std::fs::create_dir_all(&dir).expect("work dir");
        dir
    }

    fn fixture_zip(tag: &str, entries: &[(&str, &[u8])]) -> PathBuf {
        let dir = temp_dir(tag);
        let zip_path = dir.join("gloss-fixture.zip");
        let file = std::fs::File::create(&zip_path).expect("zip file");
        let mut writer = zip::ZipWriter::new(file);
        for (name, body) in entries {
            writer
                .start_file(*name, zip::write::SimpleFileOptions::default())
                .expect("zip entry");
            writer.write_all(body).expect("zip body");
        }
        writer.finish().expect("zip finish");
        zip_path
    }

    fn spec_of(exe: &Path) -> PayloadSpec {
        PayloadSpec {
            exe_name: exe.file_name().map(|name| name.to_os_string()),
        }
    }

    #[test]
    fn flat_replace_swaps_the_executable_and_side_files() {
        let zip = fixture_zip(
            "swap-src",
            &[
                ("gloss.exe", b"new-exe".as_slice()),
                ("gloss.dll", b"new-dll"),
            ],
        );
        let dir = temp_dir("swap");
        let exe = dir.join("gloss.exe");
        std::fs::write(&exe, b"old-exe").expect("old exe");

        replace(&zip, &exe, &spec_of(&exe), extract_zip).expect("replace must succeed");
        assert_eq!(
            std::fs::read(&exe).expect("new exe"),
            b"new-exe",
            "the new exe must sit at the original path"
        );
        assert_eq!(
            std::fs::read(dir.join("gloss.dll")).expect("side dll"),
            b"new-dll"
        );
        assert!(!dir.join("gloss.exe.old").exists());
        assert!(
            std::fs::read_dir(&dir).expect("dir").all(|entry| !entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .starts_with(".gloss-update")),
            "unpack dir must be cleaned up"
        );
    }

    #[test]
    fn flat_replace_rejects_a_zip_without_the_executable() {
        let zip = fixture_zip("reject-src", &[("readme.txt", b"junk".as_slice())]);
        let dir = temp_dir("reject");
        let exe = dir.join("gloss.exe");
        std::fs::write(&exe, b"old-exe").expect("old exe");

        let error = replace(&zip, &exe, &spec_of(&exe), extract_zip)
            .expect_err("zip without the exe must be rejected");
        assert_eq!(error, InstallError::InvalidStructure);
        assert_eq!(
            std::fs::read(&exe).expect("old exe"),
            b"old-exe",
            "a failed structure check must not touch the installed exe"
        );
        assert!(
            std::fs::read_dir(&dir).expect("dir").all(|entry| !entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .starts_with(".gloss-update")),
            "a rejected structure must not leave the unpack dir behind"
        );
    }
}
