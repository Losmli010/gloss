# 裁决_mod 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 测试行为速览（BDD）

已统一迁往 docs/tests/gloss-plumb.md（以测试代码为唯一事实源）；本文件只留缘由与形态。

## 验收意图（工作包 1.3，2026-12-13）

- `solve_routes_triage_fallback_and_schedule_end_to_end`：一条审计走完分流、兜底
  让开与调度三段——具体规则的修正落地、兜底候选让开、压在硬避让区域上的候选
  弃，产物三路各就各位的组装契约。
- `solve_is_reproducible_on_identical_audits`：同一审计两次裁决逐位相等——可复
  现性质的组装面（含跨度上限降级路径）。
- `solve_error_is_typed_and_readable`：装配不变量错误类型化且消息可读（携带两条
  越界跨度）——崩溃家族不进生产路径的返回值出口。
- `candidate_order_puts_weight_first_and_replacement_last`：候选全序的四级判据
  ——权重降序、同权重按序键、同键 twins 相等、同键异替换按替换字节定向——
  可复现与确定性在此钉住。
