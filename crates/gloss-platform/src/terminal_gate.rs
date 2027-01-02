//! 终类前台闸门族：系统（Linux）与系统（Windows）恰好同形的注入选区复制
//! 前闸门，编译目标门只写在包入口（lib），名单与前台进程名探针留各平台模
//! 块，骨架随本族单源。系统（macOS）豁免不设门：它的注入选区复制键序是命
//! 令键加复制文本键，在终类应用里同为复制键序，控制键序的中断信号风险不
//! 存在——设门只会拦掉本来能用的兜底。
//!
//! 前台进程名命中平台名单即先行拒绝注入选区复制（平台未支持，不占归属、
//! 不触键盘）：注入选区复制把控制键加复制文本键的键序送进焦点窗口，终类
//! 应用把它当中断信号（SIGINT）而非复制，误注入会打断前台正在跑的命令并
//! 在命令行留下中断回显（^C）。名单是常见终类进程名的保守集合，匹配不区
//! 分拉丁字母大小写；名单外与解析不出（无进程号、进程退场）照常注入，读
//! 不到事实不升级成拦截。

use gloss_core::log::{info, thread};
use gloss_core::model::GlossError;

pub(crate) fn front_declines(front: Option<&str>, terminals: &[&str]) -> Result<(), GlossError> {
    let Some(name) = front else {
        return Ok(());
    };
    if terminals.contains(&name.to_ascii_lowercase().as_str()) {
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
