//! 内存减压：分配器压力释放端口的系统（Windows）实现。
//!
//! 系统内存堆（NT 堆）对大块分配直接走虚拟内存页，释放即归还系统，没有
//! 系统（macOS）库系统分配器（libmalloc）保留可复用脏页的驻留问题；
//! 中小块的低碎片堆（LFH）保留量级远小于弹层周期内的大块瞬时峰值，减压
//! 请求因此落为无操作。端口仍装配本实现保持两侧装配形状同形，行为差异
//! 收在本模块头，不在调用方分支。

use gloss_core::ports::MemoryRelief;

pub struct SystemMemoryRelief;

impl MemoryRelief for SystemMemoryRelief {
    fn relieve(&self) {}
}
