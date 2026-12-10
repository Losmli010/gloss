# macos_memory 决策记录

> 按符号锚定（不写行号，防漂移）。改到相关代码时同步更新本文件。
> 本文件随仓库跟踪（docs/comments/ 入库），改名与合并用 git mv 保留历史；文件内不留指向本文件的指针。

## SystemMemoryRelief（内存减压端口的系统（macOS）实现，2026-12-10）

- 经库系统分配器（libmalloc）压力释放接口（`malloc_zone_pressure_relief`）归还
  已释放而保留的页：空区传空指针扫全部区、目标字节传零尽力最大释放——两个
  参数都是“最大口径”常量，端口无参数可带。动机与触发点见 ports 记录的
  `MemoryRelief` 小节。
- 释放量留调试痕（字节量与零释放都留）：内存趋势排查按时间线对齐
  “收起浮层 → 释放”事件；字节量是分配器计数，不携带用户内容。
- 释放面限定：根包全局分配器是 mimalloc（自管段自带去提交），本端口只
  覆盖系统框架（CoreFoundation 等）侧的 libmalloc 分配——真机泄漏画像里
  的驻留块（MALLOC_LARGE_REUSABLE）正在该侧。
