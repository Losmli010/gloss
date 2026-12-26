//! 系统（Linux）实现：适配器层的系统（Linux）能力宿主目录。
//!
//! 与系统（macOS）、系统（Windows）的目录互为同名镜像：模块名与公开项
//! 一致，同名模块路径是装配契约取用各端口实现的唯一面。核心链路（划词）
//! 按会话档分两步落地，当前批次只落不依赖取材链路的端口：配置与密钥存储
//! 组合落为文件加密钥服务（Secret Service），桌面入口落为用户应用目录的
//! 桌面项幂等重建，场景探针落为活动窗口进程查询。全部系统访问经纯本语言
//! （Rust）协议库（X11/D-Bus），本目录零手写外部函数接口、零不安全块；
//! 协议底座（x11）只懂协议（连接、原子名与属性读），其余模块只做绑定。
//! 会话分档（X11/Wayland）的判定与提供方选择不出本目录，档位判定住会话
//! 模块（session）。

mod session;
mod x11;

pub mod appearance;
pub mod events;
pub mod locale;
pub mod memory;
pub mod permissions;
pub mod scene;
pub mod shortcut;
pub mod storage;
