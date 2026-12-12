# schedule 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 测试行为速览（BDD）

已统一迁往 docs/tests/gloss-plumb.md（以测试代码为唯一事实源）；本文件只留缘由与形态。

## 验收意图（工作包 1.3，2026-12-13）

- `duplicates_collapse_onto_the_higher_ranked_candidate`：同跨度同替换的重复候选
  只留排序键最高者，被并的以“重复”缘由记下并者的规则号——去重不是静默丢。
- `mutex_groups_keep_one_per_group_per_span`：同组同跨度只留一条、同组不同跨度
  各自保留——桶键带跨度这一 plumb 教训的回归钉。
- `forbids_resolve_pairwise_in_either_declaration_direction`：两个声明方向各消解
  一对，胜负都由排序键定——声明只激活关系；未声明的旁观者不受牵连。
- `scheduling_picks_the_exact_optimum_on_a_known_case`：同权重下两条半幅胜过一条
  全幅——调度取总权重最大而非条数最多或单条最重，人工可验的最优例。
- `adjudication_is_deterministic_regardless_of_input_order`：同一输入两种提交次序
  得同一选中集与同一放弃清单——全序加替换消歧的可复现契约。
- `selection_returns_original_indices_of_the_optimum`：选择函数对已知最优例返回
  原输入下标升序，空输入返回空——证明骨架与生产调用共用的公开面契约。
- `scheduling_is_optimal_against_every_disjoint_subset`（性质·调度最优）：八条以内
  任意区间与权重，穷举全部子集对拍——选中集自身互不相交，总权重恰等于最大
  不相交子集。对照实验见决策记录（先到先得注入即红）。
