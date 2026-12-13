# structure 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md 的注释纪律节），测试的验收意图与辅助契约记录在此。

## 验收意图（工作包 2.2，2026-12-13）

- `range_body_filters_tokens_by_kind_and_separator`：混有数值范围与年份形态的文本上，声
  明内的记号逐个交出、年份形态（一字线分隔）让位——种类接受表与分隔号集合两道过滤各
  自可观察。
- `percent_ranges_pass_only_when_declared`：带尾随百分号的记号在声明不放行时空、放行且
  种类在册时逐个交出——百分号形态归专门规则的口径由声明承载。
- `range_body_rejects_empty_faces_and_duplicate_separators`：空种类表、空分隔号表与重复
  分隔号各自报错——让非法声明无法进入匹配。
- `pairs_body_yields_family_pairs_and_skips_external_spans`：配平文本逐对交出并携带家族
  名，落进外部区域的检出字符不成对——家族复用与跳过约定两头都压住。
- `pairs_body_rejects_empty_names_and_blind_families`：空家族名与盲家族拒收——没有检出
  字符的家族只会产出空命中集，报出来让数据修自己。
