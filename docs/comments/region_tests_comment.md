# region 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 测试行为速览（BDD）

已统一迁往 docs/tests/gloss-plumb.md（以测试代码为唯一事实源）；本文件只留缘由与形态。

## 验收意图（工作包 1.3，2026-12-13）

- `validated_constructor_accepts_sorted_disjoint_and_touching_tables`：有序、相接、
  单成员、空表与含定位空跨度的表都通过构造——表合法性只拒乱序与重叠，相接合法。
- `validated_constructor_rejects_unordered_and_overlapping_tables`：乱序交回
  `Unordered`、重叠交回 `Overlap`，重复跨度同判重叠；错误消息可读且点名失败类别。
- `covers_requires_full_containment_of_one_member`：完全落入判据含自身、内部、
  定位点三类命中，越端、缝隙与出界不命中——避让、限定、白名单、保护区共用
  这把尺子，压线穿过不算。
- `intersects_any_requires_one_shared_character_position`：任一字符重叠判据对
  压边、贴头与成员内部命中为真，相接、出界与空跨度为假——硬避让专用口径，
  与完全落入判据的差别在此钉住。
- `reads_return_the_construction_spans_in_order`：读回次序即构造次序——表的
  有序性在读侧可复核，性质测试以公开读口为断言面。
- `tables_stay_ordered_and_pairwise_disjoint`（性质·区域良构）：任意构造成功的
  表，逐成员复核有序且互不相交——表合法性的不变量以性质锁定，后续批次扩
  区域种类时复用同一断言面。
