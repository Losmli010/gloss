# plumb_guard 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 测试行为速览（BDD）

已统一迁往 docs/tests/gloss-plumb.md（以测试代码为唯一事实源）；本文件只留缘由与形态。

## 验收意图（工作包 1.3，2026-12-13）

- `hard_avoidance_yields_on_any_shared_position`：外部区域按相交判——共享一个
  字符位即让开，相接不共享即放行；硬避让不靠规则声明的求解层强制在此钉住。
- `declared_avoid_drops_fully_contained_candidates`：规则声明的避让按完全落入判
  ——压线穿过不弃，与硬避让的相交判刻意不同口径。
- `jurisdiction_bounds_the_rule_to_its_declared_regions`：辖区内的命中放行、辖区
  外弃、声明而辖区为空则全弃——判空看声明，防“空表全文动手”的回归钉。
- `protected_zones_and_span_caps_demote_instead_of_dropping`：保护区命中与跨度
  超限降级为只报的诊断（各带缘由），贴上限与以内照常落地——发现与改法分离。
- `whitelist_yields_and_the_check_order_sticks`：白名单区内让开；同时候避让与
  白名单的候选以避让缘由弃——判据次序可观察。
- `fallback_rules_yield_to_other_rules_claims`：兜底候选让开其他规则的字符位、
  未被声明的位置照常保留、非兜底规则同位不相让——兜底只在标记者身上生效。
- `fallback_yields_to_reports_and_demoted_diagnostics`：只报规则的既报出也算
  声索——兜底让开的参照面不止修正候选。
- `fallback_diagnostics_yield_like_candidates`：兜底规则的降级诊断同样让开，
  非兜底规则的降级诊断照常保留——两路都让、只让标记者。
- `hard_avoidance_keeps_landed_fixes_off_external_regions`（性质·硬避让）：任意
  候选与外部区域表下，落地修正与外部区域零字符位共享。
- `declared_avoid_keeps_outputs_off_the_avoid_regions`（性质·避让成立）：声明了
  避让的规则，其产出（落地修正与降级诊断）不落入自己的避让区域。
- `fallback_outputs_never_share_positions_with_other_rules_claims`（性质·兜底
  让开）：兜底规则的产出不与任何其他规则（落地、降级、既报出）的字符位共享。
