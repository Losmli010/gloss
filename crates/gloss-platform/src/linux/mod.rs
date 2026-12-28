//! 系统（Linux）实现：适配器层的系统（Linux）能力宿主目录。
//!
//! 与系统（macOS）、系统（Windows）的目录互为同名镜像：模块名与公开项
//! 一致，同名模块路径是装配契约取用各端口实现的唯一面。核心链路（划词）
//! 按会话档分两步落地，已落端口：配置与密钥存储组合落为文件加密钥服务
//! （Secret Service），桌面入口落为用户应用目录的桌面项幂等重建，场景探
//! 针落为活动窗口进程查询，剪贴板图片哨兵与取材落为选区传输绑定：归属
//! 通知累计数作变更计数，目标清单有图判定，图片目标（image/png）直取；
//! 应用菜单落为托盘菜单，与系统（Windows）恰好同形，实现住托盘族
//! （tray），本目录同名模块只留别名；单实例认领落为会话总线独占总线名。
//! 全部系统访
//! 问经纯本语言（Rust）协议库（X11/D-Bus），本目录零手写外部函数接口、
//! 零不安全块；协议底座（x11）只懂协议（连接、原子名、超时与尺寸上限），
//! 协议底座（dbus）只懂协议（会话总线连接、无障碍状态接口与桌面通知的
//! 方法时限），其余模块只做绑定。会话分档（X11/Wayland）的判定与提供方
//! 选择不出本目录，档位判定住会话模块（session）。

mod dbus;
mod session;
mod x11;

pub mod appearance;
pub mod clipboard;
pub mod events;
pub mod instance;
pub mod locale;
pub mod memory;
pub mod menu;
pub mod permissions;
pub mod scene;
pub mod selection;
pub mod shortcut;
pub mod storage;
