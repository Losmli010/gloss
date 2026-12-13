# plumb_context 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md 的注释纪律节），测试的验收意图与辅助契约记录在此。

## 验收意图（工作包 2.2，2026-12-13）

- `sheet_parse_covers_the_glyph_names_and_rejects_unknown`：八类名字全收、表外名按未知
  拒——封闭集的可观察面就是这张名字表，解析是唯一入口。
- `sheet_predicates_judge_one_neighbor_and_stay_vacuous_at_edges`：邻字判定的逐位行为加
  文首文尾的空缺语义（接受不满足、拒绝放行）——空缺语义是文首命中成立的前提，钉死在
  谓词评价里。
- `pattern_predicates_anchor_forward_from_and_backward_to_the_boundary`：向前锚从边界起
  匹配、向后锚恰好止于边界，两个方向各配正反例——锚定语义的四个角都压住。
- `backward_anchors_reject_unbounded_and_overlong_sub_patterns`：窗口界只在向后侧生效，
  无上界与超窗各自交回可读的类别化错误；向前锚不设界。
- `compile_gate_rejects_lookaround_and_backreferences_with_typed_causes`：类别由结构化判
  别给出，谓词子模式与模式体走同一扇门。
- `anchored_max_length_reads_back_from_the_parsed_pattern`：最大匹配长度按解析读回，字
  面、可选量词与字符类三类形态各一——窗口界的依据可复核。

## 辅助契约

- 测试夹具自带字节偏移前缀表，与匹配层运行入口的构造逐位同构；夹具事实表取最小样例，
  与结构层测试同一口径。
