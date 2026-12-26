//! 系统（Linux）托盘菜单的同名镜像别名：托盘菜单与系统（Windows）恰好
//! 同形，实现住托盘族（tray），本模块只留一行别名维持同名镜像的模块面，
//! 装配契约经本模块路径取用托盘族实现。

pub use crate::tray::menu::SystemMenuController;
