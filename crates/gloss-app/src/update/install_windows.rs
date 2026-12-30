//! 整包原位替换（系统（Windows）实现）：重启拉起新可执行文件。
//!
//! 平铺载荷的解压与安装编排住两平台共用模块（install_flat）——系统（Windows）与系统
//! （Linux）同形；换名腾位、回滚与错误契约住共享核心（install_shared）。本文件只承载平台
//! 差异：重启经直接拉起新可执行文件完成，当前进程随后退出——可执行文件能在改名后的原路径
//! 上存活，正是腾位策略的前提。

use std::path::Path;
use std::process::Command;

pub use super::install_shared::InstallError;

pub fn install(zip: &Path) -> Result<(), InstallError> {
    super::install_flat::install(zip, relaunch)
}

fn relaunch(exe: &Path) -> Result<(), InstallError> {
    Command::new(exe)
        .spawn()
        .map(|_| ())
        .map_err(|err| InstallError::Relaunch(format!("spawn new exe: {err}")))
}
