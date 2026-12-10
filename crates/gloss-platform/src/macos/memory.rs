//! 内存减压：分配器压力释放端口的系统（macOS）实现。
//!
//! 长驻进程的大块释放（粘贴板图像载荷、解码缓冲）由库系统分配器
//! （libmalloc）保留为可复用页以加速复用，脏页因此驻留不还——活动监视器
//! 里表现为内存只涨不跌。浮层收起是一次明确的低频空闲点：此刻弹层已隐藏、
//! 用户不在等待，正是向分配器请求压力释放的时机。释放只涉及分配器已
//! 释放的页，活对象不受影响；实现把释放字节数留调试痕，字节量忽略不计
//! 的调用同样留痕，供内存趋势排查对齐时间线。
//!
//! 根包的全局分配器是米玛分配器（mimalloc），自管段自带去提交策略，本
//! 端口的释放面
//! 只覆盖系统框架（CoreFoundation 等）侧的库系统分配器（libmalloc）分配。

use gloss_core::log::{debug, thread};
use gloss_core::ports::MemoryRelief;

use crate::ffi::malloc;

pub struct SystemMemoryRelief;

impl MemoryRelief for SystemMemoryRelief {
    fn relieve(&self) {
        let released = malloc::pressure_relief();
        debug!(
            thread = thread::UI,
            bytes = released,
            "allocator pressure relief returned bytes to the system"
        );
    }
}
