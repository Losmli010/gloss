# origin 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 测试行为速览（BDD）

已统一迁往 docs/tests/gloss-plumb.md（以测试代码为唯一事实源）；本文件只留缘由与形态。

## 验收意图（工作包 1.4，2026-12-13）

- `without_edits_every_position_maps_to_itself`：无编辑是恒等映射，长度与终
  稿一致——映射是终稿的逐位全函数。
- `replacement_characters_collapse_onto_the_span_start`：替换块坍缩到跨度起
  点，尾部幸存字符各回原位——锚点语义的人工可验例。
- `deletions_shift_the_tail_back_to_its_origin`：删除让幸存字符各回原位——
  坐标左移时映射仍指来源位。
- `lookup_past_the_final_length_returns_none`：越界查寻交回空，替换锚点与保
  持位各得其位——全函数面与拒答面同测。
- `positions_read_back_in_final_order`：逐位读回与终稿同序——读回面契约。
- `origins_match_the_walk_spec_ascend_and_stay_in_bounds`（性质）：任意文本
  与任意已证不相交候选集上，映射与规格行走逐位一致（未动位回自身、替换块
  坍缩到跨度起点、尾部回原位）、单调不减且界内——映射语义的全称量化。

## 辅助契约

- 性质以规格行走为参照（同趟装配的判据重述），不是镜像实现：行走只定义期
  望下标序列，不复制装配的文本落稿。
