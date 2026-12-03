# model_conformance.rs（gloss-app/tests）测试记录

> 按符号锚定（不写行号，防漂移）。改到相关代码时同步更新本文件。
> 本文件随仓库跟踪（docs/comments/ 入库），改名与合并用 git mv 保留历史；文件内不留指向本文件的指针。

## 定位与层级

- 第一层（L1）集成测试：进程内纯逻辑，动作词汇经驱动器翻译成对 `TaskStateMachine` 的真实调用，不写第二份状态机（轻量形式化方法方案 §4 T2 的关键设计——第二份实现会把缺陷写两遍）。
- 层标签随文件头承载；与 `docs/tests/gloss-app.md` 集成测试章的登记同源。

## 驱动器与判据的动机

- 动作词汇 14 个（`Probe`/`Commit`/`CommitFailed`/`Confirm`/`Chunk`/`Classified`/`Repairing`/`Done`/`Failed`/`CachedSettle`/`Hide`/`Retry`/`FailTransport`/`ConfirmAgain`）是测试动作不是公共入口的一一映射；入口的合并与拆分在驱动器里做——`Confirm` 与 `ConfirmAgain` 同落 `confirm_pending`（后者专探幂等拒绝），`CommitFailed` 的错误面取三个家族（静默丢弃、落卡不可重试、可重试），`Failed` 取可重试与不可重试两家族。
- 陈旧施加：代数默认取实现当前值，探索陈旧代时显式施加 −1 与 +1 扰动——+1 有独立的抓错价值（若守卫被写成 `<` 而非 `!=`，只有 +1 能当场变红）；探测编号同理（当前在途编号与上一个已领编号）。`CommitFailed` 的陈旧变体只取静默与可重试两个家族（落卡家族的陈旧调用被探测守卫挡住，增量信息为零）。
- 状态键含全部计数器：已领编号数、代数、在途探测编号——计数器不进键则两条不同路径被错误合并、搜索漏解（方案 §4 T2）；在途探测的取材来源也进键（同编号不同来源对提交的模态配对行为不同）。请求持有以可观察代理进键（`Failed{Retry}` 或降级产物卡），令牌以“未取消且未终结的在途令牌数”进键——终态清空或已取消的令牌对后续行为无影响，不进键以免空间碎片化。
- 判据只读公共观察面（状态、浮层视图、代数、`retry()` 出口、令牌取消旗标、驱动器自公开返回值记下的簿记），不读实现内部字段。INV-2 的“投影完全不变”由“陈旧调用必须自环”承载：投影若变则状态键变，落点必然不是原状态，自环断言等价于键级投影等价，且不受路径合并影响。
- INV-4 在目录三条存在性条款之外另断言 `retry()` 重发的输入与失败卡/产物卡一致（方案 §2.1 点名的“重试错绑”）。已核实全部可达序列上绑定成立：失败卡的请求副本恒等于最后一次下发的输入，降级产物卡的请求恒等于卡面原文。已知残余盲区：若某条路径只在被合并的状态上破坏绑定而代表路径成立，合并会遮住该破坏——存在性条款不受此限（其输入全部在状态键内）。
- INV-5 的读法裁决：目录陈述“离开 Translating 的每条路径都清空或取消令牌”——`accept_done`/`accept_failed`/`fail_transport` 按现状清空不取消，令牌随终态终结，此后不可能再成为在途。判据按此读法落两条：在途（未取消且未终结）令牌至多一个；经 `hide` 或提交让位离开 `Translating` 时在途令牌必被取消。按方案 §5.4 的分流记录：这不是弱化——把“清空”判为违约会与现状实现及既有用例（`a_degraded_done_keeps_the_request_and_retry_redispatches_it` 的清空断言）冲突。
- INV-3 的读法裁决：目录列举的是 `chunk`/`classified`/`repairing`，但注入清单第 3 条（`accept_done` 放宽为接受任意视图）只有把“终态吸收”读成“同代终态落定后一切回传不再被采纳”才能当场抓到——判据按此读法，同代第二次 `done`/`failed` 一并覆盖。按方案 §5.4 的分流记录：这是从陈述意图的收紧，不是弱化。

## 门禁豁免的缘由

- 本文件的非测试辅助函数不在 `#[test]` 内，静态检查的测试豁免探测不到——断言与打印面按函数显式豁免（`clippy::panic`/`clippy::print_stdout`），沿用“失败即 panic”的测试断言语义；回放前缀切片（`&sequence[..at]`）与节点下标由调用界保证不越界（`at` 恒小于序列长、下标恒为已登记节点），显式豁免 `clippy::indexing_slicing`。

## 注入元验证（方案 §4.6，2026-12-04 本地实施，注入不随本 PR 提交）

九条注入逐条实施：注入 → 对应判据变红 → 打印可回放序列。捕获归属按方案：INV-1…INV-6 归本文件判据，INV-7 归既有集成测试，INV-8/INV-9 归 P2 性质测试。九条全部检出（9/9）。

| 注入 | 归属 | 变红判据 | 打印的可回放序列 |
| --- | --- | --- | --- |
| `commit_probe` 不提升代数（删 `self.generation = id.promote()`） | INV-1 | `every_action_sequence_keeps_the_generation_monotonic` | `Probe(Selection)` → `Commit{stale:false}` |
| 删 `update_streaming` 的代数判断 | INV-2 | `stale_calls_leave_every_observable_untouched` | `Probe(Selection)` → `Commit` → `Confirm` → `Chunk{Before}` |
| `accept_done` 放宽为接受任意视图（`Some(_)` 落空经位） | INV-3 | `a_settled_generation_absorbs_every_further_product`（INV-4 判据连带变红） | `Probe(Selection)` → `CommitFailed{error:Card}` → `Done{Current, degraded:false}` |
| `land_error` 无条件保留请求（删 else 清空臂） | INV-4 | `retry_pairs_exactly_with_the_surviving_request` | `Probe(Selection)` → `Commit` → `Confirm` → `Failed{Current, retryable:false}` |
| `hide_overlay` 不取消令牌（直接置 `None`） | INV-5 | `any_sequence_keeps_at_most_one_inflight_token_alive` | `Probe(Selection)` → `Commit` → `Confirm` → `Hide` |
| 陈旧 `Chunk` 把视图回落 `Idle`（陈旧臂置空视图） | INV-6 | `show_and_error_cards_never_fall_back_to_idle_without_hide`（隔离判据与固定种子游走连带变红） | `Failed{After}` → `Probe(PasteboardImage)` → `CachedSettle{degraded:false}` → `Repairing{After}` → `Repairing{Current}` → `Chunk{After}` → `Probe(PasteboardImage)` → `CommitFailed{Retryable}` → `Confirm` → `CommitFailed{Silent, stale}` → `Retry` → `Classified{After}` |
| 缓存写入放宽 degraded 过滤（删 `note` 非空条件） | INV-7 | `tests/pipeline.rs` 的 `violating_replies_repair_then_degrade_without_cache` | 引擎调用数判罚：重跑不再触达引擎（5 对 11） |
| SSE 上限 +1 字节放行（阈值改 `MAX_LINE_BYTES + 1`） | INV-8 | `gloss-llm` 的 `openai::sse::prop::a_line_beyond_the_limit_fails_under_any_split` | 洪泛样例 `extra=1` 即红 |
| 卡号判定删一位加权（首位翻倍删除） | INV-9 | `gloss-core` 的 `domain::guard::prop::luhn_valid_card_numbers_are_blocked` | Luhn 合成卡号漏判样例 |

## 墙钟实测（开发期与评审期口径，不进测试断言）

- 深度 8 全枚举：1,398 状态 / 33,140 条转移；测试体墙钟 0.34 s（`cargo test` 完成行），`time just model` 端到端稳态 1.0 s（含构建检查）——远低于 60 s 预算，停损（10⁶ 状态或 3 min）未触发。
- 状态空间对实现变化敏感：注入 1 后坍缩到 586 状态、注入 3 后扩张到 1,522 状态、注入 5 后 1,529 状态——枚举规模是实现行为的函数，不是固定常数。
