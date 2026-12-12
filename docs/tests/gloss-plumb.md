# 测试行为清单（`gloss-plumb`）

本文件登记规范分包（`gloss-plumb`）的测试行为；总纲、人工测试与发版人工步骤见 `bdd.md`。分包按层骨架先行、内容随后续批次落位，本章随落位逐源文件登记。

## 单元测试

### `crates/gloss-plumb/src/core/edit.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| edit_requires_a_non_empty_span | 候选的非空性由构造保证 | 给定空区间的候选构造，当 `Edit::new`，则交回 `EmptySpan`——空区间只用于定位，不作候选 | 2026-12-13 |
| edit_keeps_span_and_replacement | 候选两端与替换逐位读回 | 给定合法候选（全角标点替换、空替换、多字符替换），当读两端与替换，则与构造入参逐位一致；空替换即删除 | 2026-12-13 |
| overlap_check_delegates_to_interval_algebra | 相交判断与区间代数同口径 | 给定严格重叠、首尾相接与自身三对候选，当 `Edit::overlaps`，则只有严格重叠与自身为真，相邻不算相交 | 2026-12-13 |
| proven_disjoint_accepts_touching_empty_and_unsorted_sets | 已证不相交的合法构造面 | 给定乱序非相交集、空集与相邻对，当 `DisjointEdits::try_new`，则都通过且条数与输入一致 | 2026-12-13 |
| proven_disjoint_rejects_overlapping_pairs_wherever_they_sit | 已证不相交拒绝任何相交对 | 给定中段与乱序提交的相交候选集，当 `try_new`，则交回携带两条越界跨度的 `Overlap`，错误消息可读 | 2026-12-13 |
| proven_disjoint_preserves_input_order_for_replay | 校验不改动输入次序 | 给定乱序但非相交的候选集，当构造后读次序，则与调用方给定次序一致——应用侧倒序回放的次序前提在此登记 | 2026-12-13 |

### `crates/gloss-plumb/src/core/ids.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| rule_id_accepts_canonical_forms | 规则号文法的正样本 | 给定六个迁移组加自有组（`CUS`）的代表性规则号，当 `RuleId::parse`，则逐字通过并原样读回——迁移来源的规则号零换算 | 2026-12-13 |
| rule_id_rejects_groups_outside_the_closed_set | 组号封闭集 | 给定未知组、小写组与越号组的规则号，当解析，则拒收；头段无连字符按未知组拒 | 2026-12-13 |
| rule_id_requires_three_digits_after_the_group | 序号三位数字 | 给定一位、四位、非数字与混合序号，当解析，则全部拒收 | 2026-12-13 |
| rule_id_requires_three_dot_segments | 段数校验 | 给定两段、四段与空串，当解析，则分别按段数与空串交回类型化错误 | 2026-12-13 |
| rule_id_word_segments_must_start_and_end_alphanumeric | 组词与短名的小段文法 | 给定连字首尾、双连字、大写、空段的负样本与带数字的正样本（迁移语料实有形态），当解析，则负样本全拒、正样本全收 | 2026-12-13 |
| rule_ids_order_lexicographically | 规则号全序 | 给定跨组乱序的规则号集合，当排序，则按规范串字典序——组号语义序不参与 | 2026-12-13 |
| profile_id_accepts_the_sample_forms | 档案号文法的正样本 | 给定出厂档案样本形态（弹窗、仓库档、单字母），当 `ProfileId::parse`，则逐字通过并原样读回 | 2026-12-13 |
| profile_id_rejects_malformed_shapes | 档案号的拒收面 | 给定空串、大写与下划线起头、连字符、非英文字符的档案号，当解析，则按类交回类型化错误；字母起头后接数字合法 | 2026-12-13 |

### `crates/gloss-plumb/src/core/span.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| validated_constructor_accepts_half_open_and_empty_spans | 校验构造器的合法面 | 给定半开与空区间，当 `Span::new`，则两端读回、长度与空态一致——空区间合法（只用于定位） | 2026-12-13 |
| validated_constructor_rejects_reversed_ends | 校验构造器的拒收面 | 给定起点在终点之后的区间，当 `Span::new`，则交回携带两端的 `Reversed`，消息可读 | 2026-12-13 |
| containment_requires_full_coverage_including_endpoints | 包含代数含端点 | 给定区域与自身、内部、贴边、空区间与越一端的候选，当 `contains_span`，则前四类在内、越端不在——完全落在区域内且含端点 | 2026-12-13 |
| position_membership_is_half_open | 单点归属半开 | 给定区间端点与中位、越界单点，当 `contains`，则左闭右开——终点边界不在内，空区间不覆盖任何位置 | 2026-12-13 |
| intersection_requires_strict_overlap | 相交代数严格重叠 | 给定严格重叠、包含、首尾相接与相离的区间对，当 `intersects`，则只有严格重叠与包含为真——首尾相接不算相交 | 2026-12-13 |
| empty_interval_intersects_nothing | 空区间不相交 | 给定空区间对任意区间（含自身），当 `intersects`，则恒为假 | 2026-12-13 |
| order_sorts_by_start_then_end | 全序次序 | 给定乱序区间集合，当排序，则按起点再终点升序；极大坐标下长度不溢出 | 2026-12-13 |
| intersection_is_symmetric | 性质·相交对称 | 给定任意区间对（有界标量折出，覆盖相离、相接、包含、重叠与双空形态），当两个方向各判一次相交，则结果对称 | 2026-12-13 |

### `crates/gloss-plumb/src/core/text.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| view_is_a_char_vector_of_the_input | 视图即字符向量 | 给定多字节与空输入，当构造文本视图并读字符，则与输入逐位一致，空输入空态 | 2026-12-13 |
| slice_equals_the_original_interval | 切片等于原区间 | 给定多字节文本与贴边、内部、空、全域四类区间，当 `slice`，则取出的字符段与该区间内的原文字符逐位相同 | 2026-12-13 |
| slice_beyond_length_returns_none | 越界切片不截断 | 给定越出长度的区间，当 `slice`，则交回空——不截断不猜测 | 2026-12-13 |
| byte_offset_covers_every_boundary_position | 字符下标到字节偏移 | 给定多字节文本的每个边界位置（含总长端点），当 `byte_offset`，则偏移逐位对上，越界交回空 | 2026-12-13 |
| char_index_requires_a_char_boundary | 字节到字符只认边界 | 给定字符边界与非边界的字节偏移，当 `char_index`，则边界换回字符下标、中位字节交回空 | 2026-12-13 |
| ascii_and_empty_inputs_map_one_to_one | 平凡输入的换算 | 给定全英文字母与空输入，当双向换算，则一一对应 | 2026-12-13 |
| coordinates_round_trip | 性质·坐标往返 | 给定偏置混合文本（字母、汉字、任意字符）的视图，当字符下标到字节再折返、字节沿字符走一遍再折返，则两个方向互逆，末位落在总长 | 2026-12-13 |

### `crates/gloss-plumb/src/core/weight.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| severity_and_authority_point_tables_match_the_spec | 档位计分表 | 给定严重度三档与依据等级五档，当取计分，则逐档与规范数字一致 | 2026-12-13 |
| weight_formula_reproduces_the_reference_example | 权重公式对参考例 | 给定一百、九十八、九十与零偏置的组合，当 `Weight::compute`，则得八千八百二十——与规范口径逐位一致 | 2026-12-13 |
| weight_floor_is_five_hundred | 权重下限五千 | 给定极小组合与置信度为零加极小因子的组合，当计算，则都回到五千下限 | 2026-12-13 |
| bias_shifts_the_weight_in_basis_points | 偏置按万分比生效 | 给定零、减五百、加一千三档偏置的满额组合，当计算，则权重按万分制偏置因子逐档移动 | 2026-12-13 |
| confidence_is_a_percentage_range | 置信度百分数界 | 给定零、九十七、一百与一百零一，当 `Confidence::new`，则前三者合法读回、末者交回类型化错误且消息可读 | 2026-12-13 |
| bias_must_keep_the_basis_point_factor_positive | 偏置的因子正性 | 给定合法偏置（含三十二位上限）与负一万、三十二位下限，当 `Bias::new`，则合法者读回、因子归零者拒 | 2026-12-13 |
| sort_key_orders_weight_desc_then_position_then_ids | 排序键全序 | 给定权重、跨度、规则号、方案号各异的五键集合，当排序，则权重降序、起点终点升序、规则号字典序、方案号升序逐位成立，下限键沉底 | 2026-12-13 |
