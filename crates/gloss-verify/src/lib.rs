//! 选择性证明（Kani）的证明骨架（harness）入口：六个证明骨架（harness）只证
//! 无输入输出、无外部函数接口、无锁、无浮点、无异步的生产函数本身，不接受
//! 镜像实现。本包整体受证明配置门控，正常构建为空壳；证明作业经证明配方
//! （just kani）运行，不进完整质量门禁，工具链钉版与安装见夜间工作流的证明
//! 作业。
#![cfg(kani)]

mod apply_replay_harness;
mod cache_key_harness;
mod cap_slice_harness;
mod predicate_harness;
mod schedule_harness;
mod sse_harness;
