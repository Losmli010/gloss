//! 内存减压：分配器压力释放端口的系统（Linux）实现。
//!
//! 进程全局分配器是根包装配的替代分配器（mimalloc），自管段自带去提交，
//! 减压由分配器自身承担；系统库分配器（glibc malloc）的大块分配直接走
//! 内存映射页，释放即归还系统。减压请求因此落为无操作。端口仍装配本实现
//! 保持三侧装配形状同形，行为差异收在本模块头，不在调用方分支。

use gloss_core::ports::MemoryRelief;

pub struct SystemMemoryRelief;

impl MemoryRelief for SystemMemoryRelief {
    fn relieve(&self) {}
}
