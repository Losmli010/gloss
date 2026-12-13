# 结构_mod 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 测试行为速览（BDD）

已统一迁往 docs/tests/gloss-plumb.md（以测试代码为唯一事实源）；本文件只留缘由与形态。

## 验收意图（工作包 2.1，2026-12-13）

- `region_map_validates_per_kind_order_and_disjointness`：乱序与重叠拒收（错误点名种类与两条越界跨度）、首尾相接合法、空表是表。
- `region_map_reads_back_tables_by_kind`：按种类读回一致、缺席种类回空表、种类清单与构造次序一致。
- `structure_merges_scanned_and_external_regions_by_kind`：同一段混排文本上词、联合面、范围、网址各自进各自种类，外部区域缺席为空表——装配是并表不是改判。
- `structure_carries_external_regions_and_rejects_bad_ones`：外部区域原样进表；越出原文与互相重叠的外部区域各类型化拒绝。
- `quote_and_bracket_pairs_enter_their_kinds_merged_outermost_first`：嵌套引号并段（内层并入外层覆盖）、括号对独立成类——覆盖并集的装配语义逐例可核。
- `structure_reads_range_tokens_alongside_the_region_table`：范围记号清单与区域表内的范围种类同源同跨度，清单携带分类。
- `structure_errors_are_typed_and_readable`：三类错误消息可读、可携带关键证据。

## 性质（mod prop）

- `regions_are_well_formed_for_every_kind_on_arbitrary_text`（性质“区域良构”扩到全部区域种类）：任意偏置混合文本加任意良构外部区域上，结构装配恒成功，且每一种类的表升序互不相交不越界、两次装配逐位相同（可复现）。生成器是词元级偏置混合（字母数字汉字、全半角标点、四类引号括号、连接号、冒号、百分号、空白、网址前缀、单位与标准号词元），覆盖全部扫描判据的触发面；外部区域由有界游走折出并做良构预处理——良构是外部区域的入口契约，越界与重叠由单元测试的拒收面另钉。样例数走统一变量（缺省 256，夜间扩样）。

## 对照实验（本地注入，未入库，2026-12-13）

- 判据：覆盖并集装配（`coverage`）不并段、只升序直出后，区域良构性质当场变红——嵌套与交叉引号的成对跨度在同种类内重叠，装配拒绝（`region table for QuotePair overlaps: [47, 61) and [54, 62)`），缺省样例数下数样即中。恢复并段后复绿（一百二十二条全过）。证明该性质真在守着覆盖并集这条装配语义，不是恒真断言。

## 评审一轮补钉（2026-12-13）

- `region_map_rejects_duplicate_kinds_instead_of_silently_keeping_one`：同一种类两条各自有序也能过校验，而读侧只认首条——公开构造器可静默吞掉后一条目的跨度；改为构造期拒绝（`Duplicate`），内部装配路径恒单条目不受影响。
- `bracket_pairs_enter_regions_with_english_adjacency_off`：装配入口此前对引号与括号家族都硬编码英文邻接开，与两份决策记录（引号开、括号关）矛盾——英文邻接的全角括号对（前括号两侧皆字母）被跳栈静默丢失；改为括号路径传关，装配层测试钉住缺省（对照注入旧缺省即红：同一文本零配对）。
