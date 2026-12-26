//! 系统（Windows）托盘菜单的同名镜像别名：实现随托盘族上提（与系统
//! （Linux）恰好同形），本模块只留一行别名维持同名镜像的模块面，装配
//! 契约经本模块路径取用托盘族实现。

pub use crate::tray::menu::SystemMenuController;
