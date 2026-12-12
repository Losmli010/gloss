# apply 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 测试行为速览（BDD）

已统一迁往 docs/tests/gloss-plumb.md（以测试代码为唯一事实源）；本文件只留缘由与形态。

## 验收意图（工作包 1.4，2026-12-13）

- `net_change_constructor_derives_before_from_the_original`：净变更的替换前
  文本由原文切片给出——报告契约“原文切片等于替换前文本”的构造面。
- `net_change_constructor_rejects_spans_beyond_the_original`：越界交回携带跨
  度与原文长度的类型化错误且消息可读——不静默截断不崩溃。
- `net_changes_are_ascending_and_carry_the_original_slices`：乱序提交的候选
  产升序净变更，逐条携带原文切片——报告契约的有序面。
- `replay_restores_the_expected_final_text`：替换加删除加靠后替换的已知例
  上，倒序回放与应用落稿同字——人工可验的回放例。
- `replay_is_independent_of_the_given_order`：净变更任意次序提交，回放产物
  不变——回放自排序、契约不依赖提交次序。
- `replay_rejects_spans_beyond_the_original`：回放入口同样核边界——两条装配
  路径同一错误面。
- `replay_rejects_overlapping_net_changes`：散拼出的两条严格重叠净变更被回
  放显式拒收（错误携带两跨度且消息可读），首尾相接的两条照常回放落稿——
  相交代数同口径，散拼输入的定义性收口。
- `apply_lands_edits_and_maps_origins_together`：一次应用落稿并建映射，替换
  块坍缩到跨度起点、尾部回原位——映射语义的锚点例。
- `apply_of_an_empty_edit_set_is_the_identity`：空判定集是恒等应用，三样产
  物各就各位，拆解访问器可用。
- `reverse_replay_restores_the_applied_text`（性质·回放）：任意文本与任意已
  证不相交候选集，倒序回放净变更还原终稿——正向与倒序两条装配路径的一致
  性全称量化。
- `net_changes_slice_the_original_exactly_and_stay_ordered`（性质·切片）：每
  条净变更的替换前文本等于原文对应区间，且升序不共跨度——输出契约的逐条
  量化。
- `applications_are_identical_on_identical_runs`（性质·可复现的应用面）：同
  输入两次应用产物逐位相同加调试格式逐字节相同——可复现契约在应用层落
  地，报告层的同性质住 report。

## 辅助契约

- 性质样例的候选由游标行走构造：间隙加长度加替换长三段折出互不相交的跨
  度，越出文本长度即截停——非法输入不进性质面，越界路径由单元测试单独
  守。
