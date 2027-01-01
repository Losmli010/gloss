//! 剪贴板图片的触发哨兵与取材读取（系统（Linux）绑定）：触发哨兵加内容读
//! 取器。
//!
//! 双栈分工对齐系统（macOS）实现：哨兵只读变更计数与目标清单（TARGETS）
//! 元数据——X11 侧的变更计数是修复扩展（XFixes）归属通知的累计数，有图
//! 判定是一次选区往返，两者都是纯元数据查询，不取内容字节——回答“要不
//! 要触发”；内容读取直取图片目标（image/png）的字节，交平台中立共享层
//! 的归一化管线，回答“是什么图”。1 观察与 2 取材之间剪贴板可能被覆盖：哨兵在通道 1 发送时
//! 记下累计数，读取器比对现值——不一致即竞态，静默丢弃；属主拒绝、目标
//! 缺席与等待超时同判交付不出，共享层留警告痕。哨兵与取材读取器必须看到
//! 同一条连接上的同一份累计数，双方共用协议底座（x11 选区传输模块）的进
//! 程级共享宿主；两侧同在平台事件线程上运行，同线程顺序消费，见事件线程
//! 模块文档。
//!
//! 连接缺席（无显示服务）按“无事实”降级：计数读数返回空，哨兵静默并在
//! 下一次取用重连；真机人工测试（写真实剪贴板观察哨兵与取材读取器）留在
//! 平台侧。
//!
//! 日志红线：图像只记字节数与像素尺寸，内容与字节永不落日志、不落盘、
//! 不进错误消息。

mod image;
mod watch;

pub use image::SystemImageReader;
pub use watch::{
    ClipboardWatchSource, PasteboardImageObserved, PasteboardObserver, RoundWrites, WatchRoundFlag,
};

use crate::linux::x11::selection;

pub(crate) fn clipboard_change_count() -> Option<u64> {
    selection::shared_ownership_count()
}

pub(crate) fn clipboard_last_change_ms() -> Option<u32> {
    selection::shared_last_change_ms()
}

pub(crate) fn clipboard_has_image() -> bool {
    selection::shared_has_image()
}
