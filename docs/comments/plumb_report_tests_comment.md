# plumb_report 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 测试行为速览（BDD）

已统一迁往 docs/tests/gloss-plumb.md（以测试代码为唯一事实源）；本文件只留缘由与形态。

## 验收意图（工作包 1.4，2026-12-13）

- `assemble_carries_the_six_report_parts`：装配产齐六件——终止态、终稿、净
  变更、诊断、放弃清单、轮数逐一读回，报告契约的完备面。
- `assemble_propagates_diagnostics_and_relinquished_from_the_verdict`：裁决
  的降级诊断与放弃清单逐件平移，空判定集保原文——报告如实携带发生了什
  么，不代行取舍。
- `termination_states_are_carved_three_ways`：收敛、停滞、耗尽三态各自可
  载，轮数随手携带——终止态枚举的封闭面。
- `assemble_rejects_verdicts_that_escape_the_original`：越界判定装配不出报
  告，交回应用层的同款类型化错误——装配层不替上游掩盖越界缺陷。
- `reports_are_byte_identical_on_identical_runs`（性质·可复现）：同输入两次
  装配产物逐位相同加调试格式逐字节相同——设计 5.6 “同输入两次运行字节相
  同”的逐条量化。
- `report_final_text_replays_from_its_net_changes`（性质·报告回放闭环）：报
  告携带的终稿可由携带的净变更倒序回放还原——报告自足可核，评测差分与缓
  存消费的前题。

## 辅助契约

- 性质的裁决由行走构造的已证不相交候选装配，诊断与放弃清单为空——可复现
  与回放两条性质不依赖分流细节，分流自身的行为由裁决层的既有测试守。
