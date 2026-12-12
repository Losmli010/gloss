# edit 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 测试行为速览（BDD）

已统一迁往 docs/tests/gloss-plumb.md（以测试代码为唯一事实源）；本文件只留缘由与形态。

## 验收意图（工作包 1.2，2026-12-13）

- `edit_requires_a_non_empty_span`：空跨度候选被构造器拒绝——“候选都是非空区间”由构造保证的宣言要用测试兑现。
- `edit_keeps_span_and_replacement`：两端与替换逐位读回；空替换是删除，多字符替换逐字符保留。
- `overlap_check_delegates_to_interval_algebra`：相交判断与区间代数同口径——严格重叠算、首尾相接不算、自身相交。
- `proven_disjoint_accepts_touching_empty_and_unsorted_sets`：乱序集、空集与相邻对都通过校验——相邻合法与“校验不排序输入”一并钉住。
- `proven_disjoint_rejects_overlapping_pairs_wherever_they_sit`：相交对无论坐在集合哪个位置都被拒，错误携带两条跨度且消息可读；乱序提交不藏住相交。
- `proven_disjoint_preserves_input_order_for_replay`：校验后的集合保持调用方给定的次序——应用侧倒序回放的次序前提在此登记。
