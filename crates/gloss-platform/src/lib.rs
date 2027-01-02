//! 适配器层：实现核心层（gloss-core）的端口，把平台差异收在这一层。
//!
//! 平台实现按编译目标分目录，三个平台目录互为同名镜像：模块名与公开项一致，
//! 装配契约（bootstrap）经同名模块路径取用各端口的平台实现，只写一份。平台
//! 无关的事件线程骨架（event_thread）不随目标变化，由三个平台目录共用；平台
//! 中立共享层（common）承载三平台零差异的业务逻辑（配置存储等），同样不随
//! 目标变化，零目标条件编译，平台差异只经注入闭包与类型参数进入，平台目录
//! 只留平台原语并把密钥半边绑定到共享形状上。系统（Linux）零手写外部函数
//! 接口、零不安全块，全部系统访问经纯本语言（Rust）协议库；系统（macOS）与
//! 系统（Windows）的全部系统接口声明与所有权守卫集中在各自的外部函数接口
//! （FFI）模块，业务模块不直接声明外部符号。本入口按目标声明平台目录，再把
//! 子模块重新导出为平台无关路径——消费方的引用面不随编译目标变化，平台专属
//! 依赖也只在对应目标编译；恰好两平台同形的托盘菜单住族目录（tray），目标
//! 门同样落在本入口，两个平台目录的同名菜单模块各留一行别名；注入选区复
//! 制的终类前台闸门骨架同理住族模块（terminal_gate），名单与探针留各平台。
//! 装配面收敛在
//! 装配契约模块（bootstrap）：入口与
//! 应用层只经平台句柄（Platform）取平台能力，不引用平台具体类型。端口实现
//! 在平台事件线程上被调用，线程约束见各平台模块头；要求主线程的调用（如图标
//! 安装）由实现自行判定并降级。

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub mod bootstrap;
#[cfg(target_os = "linux")]
pub mod bootstrap;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub mod common;
#[cfg(target_os = "linux")]
pub mod common;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) mod event_thread;
#[cfg(target_os = "linux")]
pub(crate) mod event_thread;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(target_os = "windows", target_os = "linux"))]
pub(crate) mod terminal_gate;
#[cfg(any(target_os = "windows", target_os = "linux"))]
pub(crate) mod tray;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "macos")]
pub(crate) use macos::ffi;
#[cfg(target_os = "macos")]
pub use macos::{
    appearance, clipboard, events, instance, locale, memory, menu, permissions, scene, selection,
    shortcut, storage,
};

#[cfg(target_os = "windows")]
pub(crate) use windows::ffi;

#[cfg(target_os = "windows")]
pub use windows::{
    appearance, clipboard, events, instance, locale, memory, menu, permissions, scene, selection,
    shortcut, storage,
};

#[cfg(target_os = "linux")]
pub use linux::{
    appearance, clipboard, events, instance, locale, memory, menu, permissions, scene, selection,
    shortcut, storage,
};

#[cfg(all(test, target_os = "macos"))]
pub(crate) mod live_test_support {
    pub fn require_accessibility(test_name: &str) {
        assert!(
            crate::ffi::ax::is_process_trusted(),
            "[{test_name}] 运行测试的进程缺少辅助功能授权。修复：系统设置 → 隐私与安全性 → 辅助功能 → 打开运行测试的终端 App（Terminal/iTerm/VS Code）的开关，然后重跑。" // i18n:allow 测试专用的授权指引，仅终端输出不进界面文案表
        );
    }
}
