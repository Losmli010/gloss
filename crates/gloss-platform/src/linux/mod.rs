//! 系统（Linux）实现：适配器层的系统（Linux）能力宿主目录。
//!
//! 与系统（macOS）、系统（Windows）的目录互为同名镜像：模块名与公开项三平台
//! 一致，同名模块路径是装配契约取用各端口实现的唯一面。全部系统访问经纯本
//! 语言（Rust）协议库（X11/D-Bus），本目录零手写外部函数接口、零不安全块；
//! 会话分档（X11/Wayland）的判定与提供方选择不出本目录，档位判定住会话
//! 模块（session），其余模块按画像选提供方。

mod session;

pub mod appearance;
pub mod events;
pub mod memory;
pub mod permissions;
