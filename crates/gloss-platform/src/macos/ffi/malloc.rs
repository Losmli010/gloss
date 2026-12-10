//! 库系统分配器（libmalloc）的压力释放接口，来自系统库（libSystem）的内存分配子库。
//!
//! 压力释放只归还分配器已释放而保留的页（可复用与空闲段），不触碰活对象；
//! 空区（zone）传空指针扫描全部分配区，目标字节传零表示尽力最大释放。
//! 返回值是本次实际释放的字节数，仅供诊断。

use std::ffi::c_void;

unsafe extern "C" {
    fn malloc_zone_pressure_relief(zone: *mut c_void, goal: usize) -> usize;
}

pub(crate) fn pressure_relief() -> usize {
    // SAFETY: a null zone asks every registered zone for maximal relief; the
    // call only releases memory the allocator already freed, so no live
    // object is disturbed and no pointer escapes.
    unsafe { malloc_zone_pressure_relief(std::ptr::null_mut(), 0) }
}
