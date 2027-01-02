//! 取材（系统（Linux））：取词主路、注入前中段与兜底的宿主目录。
//!
//! 组合读取器住本目录并接线共享组合通道；主路是无障碍总线（AT-SPI）的焦
//! 点元素读选区（atspi），注入前中段是主选区（PRIMARY）直读（primary），
//! 兜底是注入式模拟复制（clipboard）：哨兵占归属、快照、注入复制快捷键
//! （XTest）、写入确认与还原。模块面与另两个平台的同名目录互为镜像。
//!
//! 端口契约定义在核心层（gloss-core）的端口模块，实现方与调用方共用同一
//! 契约（读取须在平台事件线程上调用）。

pub mod atspi;
pub mod clipboard;
pub mod composite;
pub mod primary;
