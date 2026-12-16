# flow_task 决策记录

> 按符号锚定（不写行号，防漂移）。改到相关代码时同步更新本文件。
> 本文件随仓库跟踪（docs/comments/ 入库），改名与合并用 git mv 保留历史；文件内不留指向本文件的指针。

## drain_events：线格式解码的单一收发点（轻量形式化方法 P1，2026-12-03）

- **为什么解码收在这里**：`drain_events` 是通道④的单一消费点，壳内所有 `accept_*` 调用都从这里出发。P1 类型化代数后，事件载荷的 `generation: u64`（线格式）在消费路径上经 `Generation::from_wire` / `ProbeId::from_wire` 还原成类型值，生产代码不再有别的解码点——`drain_events` 本体只做批处理与显形，逐事件的解码与分派在它的私有助手 `accept_event` 里（与宿主同边界、无第二调用方），放行表只登记 `accept_event` 这一个解码函数（`drain_events` 本体已无解码调用），搬家必须连动改表。
- **`TaskFailed` 的线值天然两义**：推理路径的失败载会话代数，探测期（取材）失败载探测编号——同一个 `u64`，类型层分辨不了。处理：解码点同时给出两种解释（`ProbeId::from_wire` 与 `Generation::from_wire` 各一次），`accept_failed(probe, generation, error)` 先按探测编号配对（命中走 `fail_probe`），否则按会话代数走机器的 `accept_failed`。与 P1 之前的数值等价：探测编号在途时恒大于可见会话代数（编号提交时才升格为代数），两路解释不可能同时对上，探测先行的路由次序保持原语义。
- **陈旧路由的对照面**：`accept_input` 只收 `ProbeId`（`InputReady` 只来自取材侧，恒探测编号）；chunk/classified/repairing/done 只收 `Generation`（只来自推理侧）。通道④的七类事件（`LanguageRepairing` 随 4.4 入列，同走 `Generation`）在解码点各自落进唯一的类型解释，混用不再可表达。
- **日志与线格式**：状态机值进日志与通道③载荷前经 `.wire()` 编码回 `u64`——日志字段、`session`（锚点与任务 span，线格式空间）与会话内比较的口径全部不变。
