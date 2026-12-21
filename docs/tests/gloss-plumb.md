# 测试行为清单（`gloss-plumb`）

本文件登记规范分包（`gloss-plumb`）的测试行为；总纲、人工测试与发版人工步骤见 `bdd.md`。分包按层骨架先行、内容随后续批次落位，本章随落位逐源文件登记。

## 单元测试

### `crates/gloss-plumb/src/context.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| sheet_parse_covers_the_glyph_names_and_rejects_unknown | 字符面封闭集的解析面 | 给定八类判定出口的名字与表外名字，当 `CharSheet::parse`，则在册者全收、表外交回点名未知名的类型化错误且消息可读 | 2026-12-13 |
| sheet_predicates_judge_one_neighbor_and_stay_vacuous_at_edges | 字符面谓词判一个邻字 | 给定标点前后各类邻字的文本，当接受与拒绝谓词逐位判定，则命中与放行按字面归类逐位成立；文首文尾邻字缺位时接受谓词不满足、拒绝谓词放行——与后顾断言在文首为真的语义一致 | 2026-12-13 |
| pattern_predicates_anchor_forward_from_and_backward_to_the_boundary | 锚定模式的双向贴界 | 给定数字与字母交错的文本，当向前锚与向后锚谓词判定候选边界，则向前锚要求子模式从边界起匹配、向后锚要求匹配恰好止于边界，正反两向逐位成立 | 2026-12-13 |
| backward_anchors_reject_unbounded_and_overlong_sub_patterns | 向后锚的窗口界 | 给定无上界与超窗的向后锚子模式，当构造谓词，则分别交回无上界与超窗的类型化错误且消息点名窗口上限；两字符子模式与向前锚照常通过——窗口界只约束向后锚 | 2026-12-13 |
| compile_gate_rejects_lookaround_and_backreferences_with_typed_causes | 线性编译门的类型化拒绝 | 给定环视、反向引用与普通语法错误的模式，当 `compile_pattern`，则前两者交回点名列别缘由的拒绝、末者交回语法拒绝——类别由解析器结构化判出，不做字符串匹配 | 2026-12-13 |
| anchored_max_length_reads_back_from_the_parsed_pattern | 锚定子模式的最大匹配长度 | 给定字面、可选量词与字符类子模式，当 `Anchored::compile`，则最大匹配长度按解析结果逐位读回——向后锚的窗口界以此为据 | 2026-12-13 |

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

### `crates/gloss-plumb/src/engine/apply.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| net_change_constructor_derives_before_from_the_original | 净变更的替换前文本由原文切片给出 | 给定合法净变更构造，当读三件，则跨度、替换前文本与替换逐位读回——报告契约的构造面 | 2026-12-13 |
| net_change_constructor_rejects_spans_beyond_the_original | 越界净变更拒收 | 给定越出原文长度的跨度，当构造，则交回携带跨度与原文长度的类型化错误且消息点名越界——不静默截断不崩溃 | 2026-12-13 |
| net_changes_are_ascending_and_carry_the_original_slices | 净变更升序并携带原文切片 | 给定乱序提交的两条候选，当装配净变更，则按原文区间升序排列且逐条携带替换前文本 | 2026-12-13 |
| replay_restores_the_expected_final_text | 倒序回放还原终稿 | 给定替换、删除与靠后替换三条候选的已知例，当回放净变更，则与应用落稿同字——人工可验的回放例 | 2026-12-13 |
| replay_is_independent_of_the_given_order | 回放与提交次序无关 | 给定同一净变更集的倒序提交，当回放，则与应用落稿逐位一致——回放自排序，契约不依赖次序 | 2026-12-13 |
| replay_rejects_spans_beyond_the_original | 回放入口核边界 | 给定跨度越出原文的净变更集，当回放，则交回与装配同款的类型化错误 | 2026-12-13 |
| replay_rejects_overlapping_net_changes | 回放拒收重叠净变更 | 给定散拼出的两条严格重叠净变更，当回放，则交回携带两跨度的重叠类型化错误；首尾相接的两条照常回放落稿 | 2026-12-13 |
| apply_lands_edits_and_maps_origins_together | 应用一次落稿并建映射 | 给定一条替换候选，当应用，则终稿逐位正确且替换块坍缩到跨度起点、尾部回原位 | 2026-12-13 |
| apply_of_an_empty_edit_set_is_the_identity | 空判定集是恒等应用 | 给定空候选集，当应用，则终稿即原文、净变更空、映射恒等，拆解访问器可用 | 2026-12-13 |
| reverse_replay_restores_the_applied_text | 性质·回放 | 给定任意文本与任意已证不相交候选集，当倒序回放净变更，则与应用落稿逐位一致——正序倒序两条装配路径全称一致 | 2026-12-13 |
| net_changes_slice_the_original_exactly_and_stay_ordered | 性质·切片 | 给定任意文本与任意已证不相交候选集，当装配净变更，则每条替换前文本等于原文对应区间且升序不共跨度 | 2026-12-13 |
| applications_are_identical_on_identical_runs | 性质·可复现的应用面 | 给定同一输入的两次应用，当比较，则产物逐位相同且调试格式逐字节相同 | 2026-12-13 |

### `crates/gloss-plumb/src/engine/document.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| document_audit_runs_inline_rules_over_the_whole_text | 整篇审计跑行内规则 | 给定带字符规则与启用面的引擎和整篇输入，当整篇审计，则行内命中照常折成发现，坐标落在整篇文本上 | 2026-12-20 |
| document_audit_rejects_unvalidated_regions_with_a_document_error | 整篇审计的输入面拒绝 | 给定带越界外部区域的字段（旁路校验的扩展面构造），当整篇审计，则交回点名的文档扫描错误且消息可读，不静默截断 | 2026-12-20 |
| structured_input_validates_heading_marks_and_plain_carries_none | 整篇输入面的标记校验 | 给定倒序、零级、越界、乱序、重叠五组标记与合法一组，当构造整篇输入，则前五组各交回点名的版式错误、合法组原样读回，无标记输入空态 | 2026-12-20 |
| document_audit_judges_sequence_rules_over_the_element_tables | 整篇审计判要素序列规则 | 给定启用标题重号规则的引擎与含重复标题的整篇输入，当整篇审计，则后现同值标题在其行区间上放报且发现为只报、行内发现合并排序 | 2026-12-20 |
| document_audit_judges_tally_rules_by_whole_document_vote | 整篇审计判全文计票规则 | 给定启用列举标记计票规则的引擎与两派并存的列举序列，当整篇审计，则少数派各要素按文档序放报、区间即要素行区间 | 2026-12-20 |
| document_audit_judges_mismatch_rules_across_the_tables | 整篇审计判对不上规则 | 给定启用引注对不上规则的引擎与缺席题注、有题注两份整篇输入，当整篇审计，则缺席者放报、已对上者与整篇静默 | 2026-12-20 |

### `crates/gloss-plumb/src/engine/field.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| plain_fields_carry_the_chars_and_no_regions | 无区域字段的平凡形态 | 给定混合正文，当构造字段视图，则字符向量逐位一致、外部区域为空 | 2026-12-14 |
| opaque_regions_read_back_half_open | 外部区域半开读回 | 给定乱序但合法的两段外部区域，当构造并读回，则两端逐位一致——构造不重排，排序是区域表的判罚面 | 2026-12-14 |
| empty_opaque_regions_are_legal_position_marks | 空区域只用于定位 | 给定单点空区间，当构造，则照常收下且不覆盖任何字符位 | 2026-12-14 |
| reversed_opaque_regions_are_rejected_with_both_ends | 倒置区域拒收 | 给定起点在终点之后的区域，当构造，则交回点名两端的类型化错误 | 2026-12-14 |
| opaque_regions_beyond_the_field_are_rejected_with_the_length | 越界区域拒收带长度 | 给定终点越出字段长度的区域，当构造，则交回带字段长度的类型化错误 | 2026-12-14 |

### `crates/gloss-plumb/src/engine/fold.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| regions_after_a_shrinking_edit_move_left | 缩短修正之后区域左移 | 给定一条缩短修正与其后的区域，当前移，则区域按长度差左移 | 2026-12-14 |
| regions_before_an_edit_stay_put | 修正之前的区域不动 | 给定一条修正与其前的区域，当前移，则区域原位不动 | 2026-12-14 |
| regions_covered_by_an_expanding_edit_stretch_with_it | 被覆盖区域随修正伸缩 | 给定被修正完整覆盖的区域与加长替换，当前移，则区域端点按长度差伸缩 | 2026-12-14 |
| regions_partially_overlapping_an_edit_are_dropped | 部分重叠的区域丢弃 | 给定与修正部分重叠的区域，当前移，则区域被丢弃——宁可少保护区，不可错位保护区 | 2026-12-14 |
| regions_survive_several_edits_with_cumulative_shifts | 多条修正累计平移 | 给定两条缩短修正与其后的区域，当前移，则按累计长度差平移 | 2026-12-14 |

### `crates/gloss-plumb/src/engine/compose.rs`

净变更合成（闭环逐轮净变更向原文坐标系的折算账本，工作包 9.1）的单元测试
（`L1`）。逐轮裁决只证当轮候选互不相交，轮与轮之间的同位重写由分段账本收
拾：修正段的原文区间没有逐位映射，起点或终点落进修正段就把该段整段并入，
段内前缀后缀跟随本轮替换文、署名让位末位规则；保留段从切点分裂，未覆盖的
部分各留原位。同轮编辑共享同一底座坐标系，账本按跨度降序逐条落账，低坐标
不受高位拼接移位影响。

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| one_round_yields_the_rounds_own_net_changes | 单轮账本即当轮净变更 | 给定两条修正及其署名规则的单轮裁决，当吸收并结算，则两条净变更按原文区间升序携带署名、改前取原文切片 | 2026-12-21 |
| a_later_round_biting_an_earlier_fix_rides_under_one_new_owner | 后轮咬住前轮修正并成一段 | 给定两轮同位重写的裁决（后轮覆盖前轮产物），当逐轮吸收并结算，则并成一条原文区间上的净变更、署名末位规则、回放到达终稿 | 2026-12-21 |
| a_round_editing_part_of_an_earlier_fix_keeps_the_fix_whole_under_the_new_owner | 部分咬住的修正段整段易主 | 给定后轮只咬住前轮修正段一部分的裁决，当吸收并结算，则修正段带段内前缀后缀整段易主末位规则、回放到达终稿——修正段原文区间无逐位映射，不分裂 | 2026-12-21 |
| a_round_biting_part_of_an_earlier_fix_swallows_that_fix_whole | 加长替换被部分咬住同样整段易主 | 给定前轮加长替换与后轮咬住其一段的裁决，当逐轮吸收并结算，则被咬段整段易主、前缀后缀随行、回放到达终稿 | 2026-12-21 |
| kept_frames_around_fixes_stay_untouched_in_the_book | 保留段不浮成净变更 | 给定两条修正夹保留帧的裁决，当吸收并结算，则账本只有两条修正、保留帧的原文区间不入账 | 2026-12-21 |
| an_empty_verdict_leaves_the_book_empty | 空裁决账本为空 | 给定无候选的裁决，当吸收并结算，则账本为空 | 2026-12-21 |
| identical_absorptions_land_on_identical_books | 同轮账本逐位相同 | 给定同两轮裁决的两本账，当各自吸收并结算，则净变更逐位相同——判定确定 | 2026-12-21 |
| composed_changes_of_one_round_replay_to_the_applied_text | 性质·单轮账本回放 | 给定任意文本与互不相交候选集（署名随条），当吸收并按账回放，则到达应用层落出的同一终稿 | 2026-12-21 |
| two_composed_rounds_replay_from_the_original_to_the_final_text | 性质·两轮账本回放 | 给定首轮互不相交候选集与落在其现文坐标系里的第二轮候选集，当逐轮吸收并按账回放，则从原文直达两轮级联的终稿 | 2026-12-21 |
| composed_books_ascend_without_sharing_original_coordinates | 性质·账本升序不共坐标 | 给定任意单轮账本，当逐条比较，则净变更按原文区间升序且两两不交 | 2026-12-21 |
| repeated_absorption_of_identical_rounds_stays_identical | 性质·吸收可复现 | 给定同一裁决的两次吸收，当各自结算，则账本逐位相同 | 2026-12-21 |

### `crates/gloss-plumb/src/engine/origin.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| without_edits_every_position_maps_to_itself | 无编辑是恒等映射 | 给定无候选的应用，当逐位查寻，则每位回到自身下标，映射与终稿等长 | 2026-12-13 |
| replacement_characters_collapse_onto_the_span_start | 替换块坍缩到跨度起点 | 给定一条替换候选，当读映射，则替换块各锚到被替换起点、尾部幸存字符回原位 | 2026-12-13 |
| deletions_shift_the_tail_back_to_its_origin | 删除后尾部回原位 | 给定一条删除候选，当读映射，则幸存字符各回自己的原文下标 | 2026-12-13 |
| lookup_past_the_final_length_returns_none | 越界查寻交回空 | 给定终稿长度之外的下标，当查寻，则交回空；替换锚点与保持位各得其位 | 2026-12-13 |
| positions_read_back_in_final_order | 读回与终稿同序 | 给定一条替换候选，当整表读回，则下标序列与终稿逐位对齐 | 2026-12-13 |
| origins_match_the_walk_spec_ascend_and_stay_in_bounds | 性质·原点映射 | 给定任意文本与任意已证不相交候选集，当逐位复核映射，则与规格行走一致（未动位回自身、替换块坍缩起点、尾部回原位）、单调不减且界内 | 2026-12-13 |

### `crates/gloss-plumb/src/engine/report.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| assemble_carries_the_six_report_parts | 装配产齐报告六件 | 给定一条候选的裁决，当装配报告，则终止态、终稿、净变更、诊断、放弃清单、轮数逐一读回 | 2026-12-13 |
| assemble_propagates_diagnostics_and_relinquished_from_the_verdict | 裁决产物逐件平移 | 给定带降级诊断与放弃清单的空判定裁决，当装配，则两清单逐件平移、终稿保原文——报告不代行取舍 | 2026-12-13 |
| termination_states_are_carved_three_ways | 终止态三态封闭 | 给定收敛、停滞、耗尽三态各自装配，当读终止态，则三态各自可载、轮数随手携带 | 2026-12-13 |
| assemble_rejects_verdicts_that_escape_the_original | 越界裁决装配不出报告 | 给定跨度越出原文的裁决，当装配，则交回应用层同款的类型化错误 | 2026-12-13 |
| reports_are_byte_identical_on_identical_runs | 性质·可复现 | 给定同一输入的两次报告装配，当比较，则产物逐位相同且调试格式逐字节相同 | 2026-12-13 |
| report_final_text_replays_from_its_net_changes | 性质·报告回放闭环 | 给定任意装配出的报告，当用其净变更倒序回放，则还原报告携带的终稿——报告自足可核 | 2026-12-13 |

### `crates/gloss-plumb/src/engine/run.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| audit_folds_fixable_hits_into_findings_on_input_coordinates | 审计把可修命中折成发现 | 给定字符表规则与含命中字段的文本，当单轮审计，则发现带规则号、跨度落在输入坐标系、非只报、引导措辞随行 | 2026-12-14 |
| audit_marks_advised_hits_as_advisory | 只报点名命中降为只报 | 给定档案只报点名的规则命中，当审计，则发现带只报标记、不产候选且按既报出登记索赔——兜底规则对同一字符位让开，不重复报 | 2026-12-15 |
| advised_identity_pairs_stay_silent | 只报恒等候选静默 | 给定只报点名的引号条与方向正确的弯引号对，当审计，则零发现（恒等改法无候选，诊断按候选跨度逐个转出） | 2026-12-16 |
| advised_straight_pairs_report_per_candidate | 只报直引号对逐候选报出 | 给定只报点名的引号条与平衡直引号对，当审计，则逐候选出建议性发现（设计 5.7 的只报语义字面落位） | 2026-12-16 |
| audit_skips_hits_inside_external_regions | 外部区域里的命中整条跳过 | 给定命中完全落在外部区域内的字段，当审计，则发现为空——诊断不在外部区域里报 | 2026-12-14 |
| normalize_converges_through_several_rounds_and_delivers_the_final_text | 闭环多轮收敛交付终稿 | 给定句号连用文本与缺省轮数预算，当闭环，则逐轮删重至收敛、终稿为删净文本、发现为空 | 2026-12-14 |
| converged_normalization_carries_net_changes_that_replay_to_the_final_text | 收敛闭环携带可回放的净变更 | 给定多轮收敛的闭环，当读净变更，则逐条带署名规则与原文坐标、改前取原文切片，账本回放到达交付的终稿（工作包 9.1） | 2026-12-21 |
| normalize_reverts_to_the_original_and_reaudits_when_the_budget_exhausts | 耗尽作废退回原文重审 | 给定轮数不足以走完收敛的文本，当闭环，则终止态为耗尽、文本退回原文、发现对原文重出且坐标对齐 | 2026-12-14 |
| normalize_silences_the_identity_replacement | 恒等替换静默收敛 | 给定替换等于原文的规则命中，当闭环，则收敛、零发现、终稿不变——恒等候选按原引擎同约静默丢弃，不产发现也不破坏停滞检测 | 2026-12-14 |
| declared_diagnostics_count_is_judged_against_delivered_findings | 用例按声明核对诊断数 | 给定声明期望诊断数（expect_diagnostics）的用例，当逐条运行，则建议性发现（只报、被拦降级、未闭合、超限）计数与声明一致，已落地修正不计；计数不符的用例失败并点名差异 | 2026-12-14 |
| normalize_judges_only_when_the_field_exceeds_the_char_budget | 超字符预算只判不改 | 给定超过字符预算的字段，当闭环，则文本原样、发现照出——超界部分不落地机械修正 | 2026-12-14 |
| external_regions_follow_edits_and_still_protect_their_content | 外部区域随修正前移并继续保护 | 给定缩短修正与修正之后的外部区域，当闭环，则区域随长度差前移、移后的内容仍被保护不判 | 2026-12-14 |
| run_cases_drives_every_case_through_its_own_rule | 用例逐条驱动所属规则 | 给定一条期望相符与一条期望相悖的用例，当逐条运行，则相符者过、相悖者不过且失败缘由点名期望与交付 | 2026-12-14 |
| run_error_messages_name_the_failed_stage | 运行错误点名失败环节 | 给定结构层错误的运行错误，当取消息，则消息点名环节且可读 | 2026-12-15 |
| fallback_rules_carry_the_declared_flag_into_solving | 兜底声明随数据落位 | 给定声明兜底与未声明的两条规则，当编译读约束，则声明者置位、未声明者不置位 | 2026-12-15 |
| fallback_findings_yield_to_other_rules_claims | 兜底只报发现与落定修正并立 | 给定兜底只报规则与具体规则各一条的字段，当审计，则未被索赔的兜底发现与落定修正并立，各带坐标 | 2026-12-15 |
| fallback_findings_yield_when_a_fix_lands_on_their_position | 兜底让开已改掉的字符位 | 给定兜底命中部分落在具体规则修正跨度内的字段，当审计，则被索赔的兜底发现让开、孤立者与修正保留 | 2026-12-15 |

### `crates/gloss-plumb/src/engine/normalize.rs`

归一变换（封闭六函数）的单元测试（`L1`）。

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| strip_leading_zero_keeps_one_zero | 去前导零保单零 | 给定 05、000、10 与空串，当变换，则 05 得 5、000 得 0、其余原样 | 2026-12-14 |
| halfwidth_maps_only_the_ascii_fullwidth_block | 全角映射只动对应区段 | 给定全角字母数字标点与区段外字符（罗马数字、圈号、平方米记号）混排，当变换，则区段内逐位半角、区段外原样 | 2026-12-14 |
| chinese_numeral_reads_the_meteorological_range_and_rejects_the_rest | 汉字数字读计量段拒表外 | 给定 0、10、110、1010、0900 与 10000、汉字数字，当变换，则计量段逐位转汉字、超界与表外原样 | 2026-12-14 |
| arabic_from_chinese_reads_regular_forms_and_returns_the_rest | 阿拉伯转读规范形还表外 | 给定规范汉字数字（二十三、两千三百、三千零三百、一万零五百、两）与不合文法形态（五百千、三千〇五、两万两万），当变换，则规范形逐位转阿拉伯、表外原样 | 2026-12-14 |
| commas_fold_with_their_gaps_into_dunhao | 逗号连同空隙折顿号 | 给定夹用英文的并列词串、夹带空隙的并列词串与全角逗号，当变换，则半角逗号连同两侧空隙折成顿号、全角逗号原样 | 2026-12-14 |
| capitalize_touches_only_the_first_code_point | 首字母只动首个码点 | 给定小写英文短句、全大写缩略语与汉字，当变换，则首码点大写、既有大写与汉字原样 | 2026-12-14 |

### `crates/gloss-plumb/src/match/guard.rs`

守卫体（保护区匹配器）的单元测试（`L1`）。

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| guard_zones_merge_part_hits_into_ordered_spans | 守卫区并段有序 | 给定两具部件各命中的号码与书号串，当取保护区跨度，则各部件区间有序并段 | 2026-12-14 |
| adjacent_zone_hits_join_into_one_span | 相邻命中并作一段 | 给定首尾相接的两条命中，当取保护区跨度，则并作单一区间——区域表要求有序不相交 | 2026-12-14 |
| guard_body_refuses_an_empty_part_list | 空部件表拒绝 | 给定零部件的守卫体，当构造，则交回点名言由的类型化错误 | 2026-12-14 |
| guard_part_predicates_veto_only_their_own_part | 谓词只否决自家部件 | 给定带前邻拒绝谓词的部件与不带谓词的部件同扫一段，当取保护区跨度，则带谓词部件静默、不带部件照常命中 | 2026-12-14 |

### `crates/gloss-plumb/src/match/guards.rs`

首批命名守卫的单元测试（`L1`）。

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| builtin_registry_resolves_every_named_guard | 名册解析每个守卫名 | 给定首批守卫名，当查名册，则各自可解析 | 2026-12-14 |
| period_guard_passes_sentence_end_and_vetoes_decimals_and_lists | 句末点号门正反两侧 | 给定句末点、序次语加点、小数点、虚词邻接点与双汉字夹点，当守卫，则句末与虚词放行、其余让开 | 2026-12-14 |
| conjunction_guard_vetoes_compounds_and_escapes_the_patched_form | 顿号连词门否决与逃逸 | 给定和睦及时一类合成词形、连词后接分隔号的斜杠对（读/写、和/或）、连词加顿号补写形态与普通并列，当守卫，则合成词形与后接分隔号让开（补写形态逃逸）、普通并列放行 | 2026-12-14 |
| dash_length_guard_mirrors_the_original_verdicts | 破折号补长门复刻原判定 | 给定真破折号、数值范围、地名对、链式、助词窗与年月日邻接，当守卫，则判定与原式逐条一致 | 2026-12-14 |
| year_pair_guard_vetoes_the_four_digit_form_only | 年份对门只拦四位形 | 给定四位年份起止与页码起止，当守卫，则年份对让开、页码照常 | 2026-12-14 |
| cn_en_boundary_guard_vetoes_aux_windows_and_passes_plain_borders | 中西边界门判虚词窗 | 给定拉丁到汉字与汉字到拉丁的边界、左右虚词窗与普通边界，当守卫，则虚词窗让开、普通放行 | 2026-12-14 |
| approx_amb_gate_reads_the_branch_by_the_span_shape | 概数歧义门按跨度形态分派 | 给定量词直随的三字跨度、无量词的三字跨度、普通歧义位四字跨度、禁列表词起头的四字跨度与异形跨度，当守卫，则量词支与普通歧义放行、无量词与禁词让开、异形让开 | 2026-12-14 |
| approx_suffix_gate_requires_a_classifier_on_the_short_span | 概数后缀门短跨度要量词 | 给定量词直随的短跨度、无量词的短跨度与含歧义位的六字跨度，当守卫，则量词与歧义位放行、无量词让开 | 2026-12-14 |
| foreign_name_period_gate_vetoes_the_virtual_word_pivot | 外国人名句点门拦虚词轴 | 给定名点形态与虚词收尾的句读形态，当守卫，则名点放行、虚词轴让开 | 2026-12-14 |
| range_symbol_mix_gate_requires_two_distinct_separators | 连接号异形门要两枚互异 | 给定异形对、同形对、异形全角对与单枚分隔号的跨度，当守卫，则互异放行、同形与单枚让开 | 2026-12-14 |
| time_form_gate_vetoes_the_clock_shape_only | 时刻形态门只拦钟点 | 给定两位钟点、一位钟点、比分与越界小时形态，当守卫，则钟点让开、比分与越界放行 | 2026-12-14 |
| foreign_name_period_gate_vetoes_the_aux_after_the_dot | 外国人名句点门点后虚词 | 给定专名点、点后虚词与点前虚词形态，当守卫，则专名点放行、两侧虚词邻接让开 | 2026-12-14 |
| geo_range_suffix_scans_every_position_of_the_far_side | 地貌后缀门扫远端整段 | 给定远端含地貌后缀的城市对、普通城市对与跨度末位外接后缀形态，当守卫，则含后缀与外接后缀让开、普通城市对放行 | 2026-12-14 |
| mixed_run_context_vetoes_the_run_shapes_both_sides | 标点混排门拦连打让单枚 | 给定顿号后接问叹连打、逗号后接散落句号、冒号后接散落句号与叹号后接散落句号形态，当守卫，则连打垫底的让开、其余放行 | 2026-12-14 |
| unit_a_gate_vetoes_grade_shapes_after_the_bare_letter | 裸字母单位门拦等级形态 | 给定裸字母单位、字母后随等级字、顿号加数字加字母加等级字与字母前贴汉字形态，当守卫，则等级与列举加等级让开、其余放行 | 2026-12-14 |
| month_day_name_gate_vetoes_the_live_word_names | 月日专名门拦活字名 | 给定工日名、生日名、节日名与无句点形态，当守卫，则工日与生日让开、节日与其他放行 | 2026-12-14 |

### `crates/gloss-plumb/src/match/prose_guards.rs`

散文语境守卫的单元测试（`L1`）。

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| quoted_word_gate_reads_the_three_lead_windows | 引号裹词门前窗三支 | 给定汉字邻接与拉丁邻接的引号词，当守卫，则汉字窗放行、拉丁窗让开 | 2026-12-14 |
| quoted_proper_noun_yield_gate_vetoes_candidates_containing_registered_forms | 引号句专名让位守卫 | 给定携带在册专名形态（品牌名大小写两态、长词覆盖形）与洁净小写句的引号句候选，当过让位守卫，则带专名者整句否决、洁净句保持修复路径——大小写不敏感整词界扫描 | 2026-12-15 |
| proper_noun_forms_match_the_degraded_rule_pattern_face | 让位词面与降级条正则面同源 | 给定降级判定条规则文件的正则交替面（编译期内嵌读取），当拆词排序与守卫常量比对，则两份词面逐词一致——词面单源靠测试锁定，漂移即红 | 2026-12-15 |
| book_title_gate_vetoes_the_number_dash_form | 题名门拦编号形态 | 给定纯西文题名与夹数字加连接号的编号名段，当守卫，则题名放行、编号让开 | 2026-12-14 |
| paren_strip_gate_vetoes_the_function_word_head | 剥除门拦虚词头词 | 给定虚词收尾头词与普通头词的括注，当守卫，则虚词让开、普通放行 | 2026-12-14 |
| paren_dup_gate_detects_the_repeated_han_tail | 重复注记门认尾段重复 | 给定带重复汉字段的括注与普通括注，当守卫，则重复放行、普通静默 | 2026-12-14 |
| en_question_gate_requires_a_space_and_a_function_word | 问号门要空白加功能词 | 给定含功能词与无功能词的引语西文体，当守卫，则功能词体放行、无词静默 | 2026-12-14 |
| subtitle_and_colon_gates_read_their_lead_windows | 副标题与冒号门读前窗 | 给定汉字前窗副标题与两词头冒号体、功能词冒号体，当守卫，则各自放行与让开 | 2026-12-14 |
| term_annotate_gate_vetoes_paren_inner_and_word_fragments | 术语注记门拦括注内壁与词片段 | 给定全角括号内壁隔空格的英文段、字母邻接的词片段、汉字前窗与句首后窗形态，当守卫，则括注内壁与词片段让开、汉字语境放行 | 2026-12-14 |

### `crates/gloss-plumb/src/match/bib_guard.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| unknown_kind_and_numbering_gap_entries_leave_the_admitted_face | 类型不可判与编号跳变出判面 | 给定未知类型码条目、跳号前后的编号条目，当守卫准入，则未知码与跳号条目落选、跳号后归位编号的条目照常入选 | 2026-12-21 |
| consecutive_numbers_and_unnumbered_blocks_keep_admission | 无编号块不断编号链 | 给定编号条目夹无编号条目再接后继编号的文献区，当守卫准入，则全体条目入选——无编号块不参与也不打断连续性 | 2026-12-21 |
| core_item_absence_and_glued_marker_block_admission | 无核心项目与标识贴号出判面 | 给定只带标准编号加标识的条目、类型标识紧贴条目编号的条目，当守卫准入，则两条都落选 | 2026-12-21 |
| year_before_marker_and_title_slot_year_block_admission | 前置年份与题名位年份出判面 | 给定出版年带分隔符落在标识之前的条目、题名位恰为四位年份的条目，当守卫准入，则两条都落选 | 2026-12-21 |
| institution_colon_title_and_short_title_place_period_block_admission | 题名位出版项对与短题名出版地夹点出判面 | 给定题名承载出版地加机构名而出版项无机构后缀的条目、无著者短题名且出版地夹句点的条目，当守卫准入，则两条都落选 | 2026-12-21 |
| author_slot_year_blocks_admission | 著者位年份出判面 | 给定著者位以四位年份起头的条目，当守卫准入，则条目落选 | 2026-12-21 |
| well_formed_entries_stay_admitted_with_items_readable | 完好条目照常入选 | 给定著录齐全的专著条目，当守卫准入，则条目入选且著录项目区间可读 | 2026-12-21 |
| admission_never_keeps_unknown_kind_or_breaks_on_arbitrary_text | 性质·守卫准入 | 给定随机拼接的文献区文本，当守卫准入，则入选条目的归一类型都不落在未知码、入选者都来自扫描表原行 | 2026-12-21 |

### `crates/gloss-plumb/src/match/complement.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| scene_complement_catches_marks_outside_the_scene_allow_face | 场景补集拦允许表外字符 | 给定汉字、全角引号与允许面内标点的中文文本和带摄氏附随符、直角引号的对照文本，当中文入口逐位扫描，则允许面与字母数字空白之外逐字符命中，引号附随面照放 | 2026-12-15 |
| scene_complement_takes_the_allow_face_by_the_entry_language | 补集按入口语言取允许表 | 给定带全角逗号的英文文本与带半角逗号的中文文本，当各按入口语言扫描，则场景外语标各中一次、场景内放行 | 2026-12-15 |
| attached_faces_pass_by_position_and_dash_family_passes | 附随面按位置放行与家族豁免 | 给定前邻数字、离位、数字夹住、破折号省略号家族各形态的中英文本，当扫描，则贴位与家族放行、离位照判 | 2026-12-15 |
| face_complement_catches_everything_outside_the_registered_face | 单一面补集拦面外字符 | 给定登记面内外的音标串与汉字数字混入文本，当扫描，则面外逐字符命中且入口语言不参与 | 2026-12-15 |
| complement_refuses_empty_faces_and_the_bare_mode | 补集面的构造拒收面 | 给定双缺、空面与空附随面的构造入参，当构造补集体，则各交回类型化错误且消息可读 | 2026-12-15 |
| complement_triggers_everywhere_for_the_prescreen | 补集触发表全域 | 给定场景补集体，当读首字符集，则全域触发——补集没有可枚举首字符集，预筛恒在场 | 2026-12-15 |

### `crates/gloss-plumb/src/match/annotate_guards.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| mixed_paren_yield_gate_yields_only_inside_mixed_fullwidth_parens | 混排括注让开的判定面 | 给定混排括注内的命中、纯外文括注、单字不成段与括注外命中，当守卫判定，则仅混排全角括注内让开，其余照判 | 2026-12-16 |
| bare_latin_annotate_gate_needs_both_halves_to_pass | 表外拉丁合成守卫取合 | 给定括注外命中与混排括注内命中，当守卫判定，则前者两半放行、后者让开半否决（规则单守卫名双判据） | 2026-12-16 |

### `crates/gloss-plumb/src/match/container_gates.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| container_mixing_gate_flags_mixed_bodies_and_passes_pure_ones | 容器混语守卫的判定面 | 给定混排、纯外文、纯中文与单字不成段四类括注，当守卫判定，则两字符阈值上并见者判罚、其余放行 | 2026-12-15 |
| container_mixing_gate_reads_the_registered_han_face | 混语守卫读登记汉字区段全三区间 | 给定扩展甲区两字形与外文并见的括注，当守卫判定，则登记区段内的文字段并见判罚 | 2026-12-15 |
| han_outside_container_gate_exempts_han_inside_each_container_shape | 汉字容器豁免的四类容器形态 | 给定弯引号、全角括注、半角括注与直引号四类容器内的汉字命中加容器外对照，当守卫判定，则容器内豁免、容器外照判 | 2026-12-15 |
| han_outside_container_gate_keeps_unpaired_and_partial_shapes_judged | 未闭合容器不豁免 | 给定未闭合弯引号与未闭合括注内的汉字命中，当守卫判定，则无成对跨度即不豁免照判 | 2026-12-15 |
| han_quote_yield_gate_yields_only_inside_han_quote_bodies | 引语繁体让开的判定面 | 给定引语内汉字命中、引语外繁体、无汉字引语与未闭合引语四类，当守卫判定，则仅装汉字的成对引语内让开，其余照判 | 2026-12-16 |

### `crates/gloss-plumb/src/match/custom_guards.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| pangu_gate_judges_plain_adjacency_and_exempts_the_decided_faces | 盘古守卫的判罚面与已定豁免面 | 给定版本号、日期时刻、序次引导、量级概数与汉字前邻各形态的单字符命中，当守卫判定，则普通相邻与豁免面外照判、已定六族与序次引导放行 | 2026-12-15 |
| pangu_gate_splits_registered_terms_from_unregistered_letter_runs | 盘古守卫的字母侧分流 | 给定登记词两端相邻、未登记两字母段与孤立单字母的命中，当守卫判定，则登记词与孤立字母判罚、未登记字母段否决归外文 | 2026-12-15 |
| guards_read_the_registered_han_face_beyond_the_basic_block | 守卫读登记汉字区段全三区间 | 给定扩展甲区与兼容区字形上的锚点、盘古与行无汉字各一处命中，当守卫判定，则按登记区段判罚与放行，基本区外的汉字不再漏判误判 | 2026-12-15 |
| gloss_anchor_gate_flags_dangling_function_and_single_han_anchors | 注记括号锚点守卫的三判据 | 给定悬空、虚词粘着、单字粘着、双字锚定、例外词表与纯中文括注六类，当守卫判定，则前三类判罚、后三类放行，判据次序一致 | 2026-12-15 |
| gloss_coherence_gate_flags_phrase_like_and_overlong_glosses | 锚连贯守卫的启发式 | 给定含虚词短语、超长从句、短术语与混语括注四类，当守卫判定，则前两类出候选、短术语与混语面不出 | 2026-12-15 |
| line_han_free_gate_silences_lines_carrying_han | 英文行无汉字守卫 | 给定纯英文行、含汉字行与换行后英文行各一处命中，当守卫判定，则汉字行沉默、换行界隔离两行 | 2026-12-15 |
| pangu_registered_gate_keeps_digits_and_terms_and_drops_lone_letters | 仓库档盘古变体守卫的面 | 给定数字相邻、已定豁免面、登记词相邻与孤立单字母各一处命中，当守卫判定，则数字面照判、已定豁免面放行、登记词保持盘古判罚、孤立单字母出面归外文判罚 | 2026-12-18 |

### `crates/gloss-plumb/src/match/fields.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| constructor_refuses_empty_or_unknown_types_and_marker_require | 著录项目匹配器的构造拒收面 | 给定空类型集、含未知码的类型集与以类型标识为必备项目的组合，当 `FieldsBody::try_new`，则各交回点名的类型化错误且消息点名缺项谓词 | 2026-12-21 |
| monograph_missing_publication_reports_the_entry_span | 缺必备项目报条目区间 | 给定缺出版项的专著条目文献区，当著录项目匹配器判定，则条目区间放报且内容即条目原文 | 2026-12-21 |
| complete_entries_and_other_types_stay_silent | 齐备条目与类型集外静默 | 给定著录齐全的专著与期刊条目，当按专著缺出版项与期刊缺页码两套声明判定，则齐备者与类型集外者都静默 | 2026-12-21 |
| inferred_and_unknown_type_entries_stay_silent_on_missing_fields | 推断与未知类型静默 | 给定无标识推断条目与未知码条目，当缺项判定，则显式标识门槛挡住两者——宁漏不误 | 2026-12-21 |
| shared_type_sets_judge_each_declared_kind | 类型集逐类判定 | 给定专著与学位论文各缺出版地的条目，当类型集含两码判定，则两条各自放报 | 2026-12-21 |

### `crates/gloss-plumb/src/match/firstset.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| first_set_reads_literals_classes_alternations_and_anchors | 首字符集的解析面 | 给定字面、字符类、交替与锚定起手的模式，当折出首字符集，则字面取首字、类取区段、交替取并、文首与词界锚不定约束首字符，大小写折叠加宽集合，汉字区段逐位成立 | 2026-12-13 |
| empty_able_repetitions_and_lookarounds_open_the_set_to_everywhere | 可空式全域触发 | 给定可匹配空串的重复与含空支的交替，当折出首字符集，则交回全域——可空式处处可能起手；必耗字符的重复与带尾式的可空重复不全域 | 2026-12-13 |
| concat_follows_prefixes_until_one_element_consumes | 连接沿前缀走 | 给定可选头与零宽头夹实体的连接式，当折出首字符集，则零宽段放行不约束、第一个必耗段起约束——可选头两端都在集内 | 2026-12-13 |
| structural_sets_come_from_their_key_faces | 结构面键集的直接给出 | 给定字符表键、词表键与空键面，当折出首字符集，则键面逐字给出且排序去重、空键面全域外全不触发 | 2026-12-13 |
| membership_covers_range_edges_and_gaps | 区段成员的边界 | 给定跨区段字符类，当逐字符查成员，则端点在内、缝隙与区段外不在——查表二分对排序区段成立 | 2026-12-13 |
| any_set_holds_everything_and_reads_back_its_flag | 全域集的旗标读回 | 给定全域集，当读旗标与查任意字符（含码位上限与空字符），则旗标在、任意字符都在、区段表为空 | 2026-12-13 |
| first_set_covers_every_regex_match_start_char | 性质·首字符集可靠 | 给定任意可编译的小模式（字面、类、交替、量词组合）与任意短文本，当正则的任一命中起点字符对首字符集查成员，则全部落在集内——触发面写窄即红 | 2026-12-13 |

### `crates/gloss-plumb/src/match/lexicon.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| char_table_hits_every_registered_char_once_per_position | 字符表逐位命中 | 给定登记键与混排文本，当扫字符表，则每个登记字符按位交出单字符跨度且键面排序读回，未登记字符不命中 | 2026-12-13 |
| char_table_rejects_empty_and_duplicated_key_faces | 字符表键面的拒收面 | 给定空键面与含重复键的键面，当构造，则分别交回空表与重复键的类型化错误且消息可读 | 2026-12-13 |
| terms_hit_the_longest_key_at_each_position | 词表长键优先 | 给定互为前缀的词表与混排文本，当走长键优先的交替式，则同位命中最长键、键面按长度降序加字典序读回、逐键索引随命中交出 | 2026-12-13 |
| terms_reject_empty_and_duplicated_key_faces | 词表键面的拒收面 | 给定空键、空表与重复键，当构造，则交回各自点名的类型化错误且消息可读 | 2026-12-13 |
| text_literal_hits_each_occurrence_exactly | 文字段逐处命中 | 给定固定字面段与含多处命中的文本，当滑窗比对，则每处交出等长跨度、残缺形态不命中 | 2026-12-13 |
| text_literal_rejects_the_empty_segment | 文字段的拒收面 | 给定空字面段，当构造，则交回类型化错误且消息可读 | 2026-12-13 |

### `crates/gloss-plumb/src/match/mod.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| target_language_parse_reads_the_two_codes_and_rejects_the_rest | 目标语言封闭集的解析面 | 给定中英两码与表外码，当 `TargetLang::parse`，则在册者读回、表外交回类型化错误且消息可读 | 2026-12-13 |
| admission_follows_targets_and_scope | 门的启用面 | 给定声明中文字段的规则，当按各入口判收录，则语言不符与入口不符都拒、四种作用面与其入口逐对相符（音标随字段入口同行）、零目标语言的规则拒收 | 2026-12-15 |
| run_collects_hits_in_rule_order_with_payloads | 运行入口按规则序收命中 | 给定文字段与字符表两条规则与混排文本，当运行，则命中按规则次序分组、各组内按位升序、载荷逐类读回、命中携带规则号 | 2026-12-13 |
| gated_out_rules_contribute_nothing_even_when_their_body_matches | 门拒的规则零产出 | 给定英文目标与文档作用面两条正文可命中的规则，当中文字段入口运行，则两者都被门滤掉、产出为空 | 2026-12-13 |
| haystack_converts_byte_and_char_indices_both_ways | 字节字符换算的往返 | 给定多字节文本的每个边界位与越界下标，当双向换算，则边界位互逆、越界回折到总长，缺席堆栈同样成立 | 2026-12-13 |
| rules_outside_the_entry_language_never_produce_hits | 性质·目标语言隔离 | 给定任意声明目标语言、作用面与文字段正文的规则集和任意短文本，当按任意入口运行，则每条命中的所属规则必被门收录——适用目标语言不含入口语言的规则产出恒为空 | 2026-12-13 |
| document_and_refs_scope_rules_never_produce_hits_on_field_entries | 性质·文档入口隔离 | 给定任意文档与文献作用面的规则集和任意短文本，当按字段入口运行，则产出恒为空——整篇规则套到字段入口上无路可走 | 2026-12-13 |
| prescreen_selection_never_drops_a_hit | 性质·预筛等价 | 给定任意启用规则集与任意短文本，当预筛后运行与全量逐规则运行对拍，则命中集合逐位相同——预筛只做可靠上界，漏筛即红 | 2026-12-13 |

### `crates/gloss-plumb/src/match/named.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| guard_id_accepts_word_segments_and_rejects_the_rest | 守卫名的段文法 | 给定连字小段的守卫名与空串、大写起头、下划线、双连字、尾连字、首连字的负样本，当 `GuardId::parse`，则正样本原样读回、负样本按类交回类型化错误 | 2026-12-13 |
| guard_registry_resolves_names_and_rejects_duplicates | 名册的存取与唯一 | 给定两条守卫的名册，当解析名，则在册者交回函数、缺席者交回空；重复名构造交回点名的类型化错误且消息可读 | 2026-12-13 |
| guard_registry_defaults_to_empty_and_stays_inert | 空名册的缺省态 | 给定缺省与显式空构造的名册，当读空态并解析任意名，则名册为空、解析恒为空——机制先立，名册内容随规则迁入批次登记 | 2026-12-13 |

### `crates/gloss-plumb/src/match/pattern.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| pattern_compiles_linear_syntax_and_refuses_lookaround_and_backreference | 线性编译门的模式面 | 给定环视、反向引用、空串与语法错误的模式，当构造模式体，则环视与反向引用按类拒绝、空串与语法错误各交回类型化错误——写进环视或反向引用的规则装不进包由构造成立 | 2026-12-13 |
| pattern_with_before_predicate_hits_the_overlapping_tail | 否决后从起点续扫 | 给定 `aba` 加前邻拒绝谓词与 `aababa` 文本，当扫描，则被否决的头部候选把光标交给起点后一位、末三字照常命中；无谓词时头部候选胜出——两条实现细节之一，漏掉重叠匹配即红 | 2026-12-13 |
| sheet_predicates_gate_candidates_by_neighbor_glyphs | 字符面谓词在扫描环内生效 | 给定两侧夹数字与字母的逗号文本，当带双谓词扫描，则邻字为数字的逗号被否决、其余照常命中——谓词否决走同一条续扫规则 | 2026-12-13 |
| empty_matches_are_rejected_only_when_consecutive | 空匹配紧接不接受 | 给定可空模式与短文本，当扫描，则首个空匹配照常报出、紧接的空匹配不接受；非空命中隔开后空匹配重获接受——两条实现细节之二，迭代规则与主流引擎一致 | 2026-12-13 |
| named_guard_vetoes_candidates_from_the_registry | 命名守卫的否决面 | 给定拒绝型与放行型守卫各一的名册，当带守卫扫描，则拒绝型守卫压掉全部候选、未登记的守卫名拒收、放行型守卫全数放行——守卫否决与谓词否决同路续扫 | 2026-12-13 |
| captures_read_back_named_groups_of_each_hit | 命名捕获随命中读回 | 给定带命名捕获组的模式与两处命中，当扫描，则每条命中携带组名到组值的映射，值与位置逐位对上 | 2026-12-13 |

### `crates/gloss-plumb/src/match/predicates.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| repeat_reports_every_later_twin_and_spares_first_occurrences | 判据·重复 | 给定含两对同值编号向量的序列与单条、空序列，当 `repeat_positions`，则后现的每个同值序位放报、首现与独条不报——首序位无前驱 | 2026-12-20 |
| gap_accepts_the_three_successor_forms_and_reports_the_rest | 判据·断档 | 给定同长末段加一、加深段全一、升层加一三形紧后继链与同深跳号、越段回跳的反例，当 `gap_positions`，则三形链不报、跳号与回跳各在后者放报 | 2026-12-20 |
| regress_reports_anchors_with_a_smaller_same_parent_tail_later | 判据·回退（顺序集合判） | 给定同父降号、加深前缀、等值、换父与超枚举界尾段五形，当 `regress_positions`，则锚位之后存在同父同长更小尾段的锚位放报、加深前缀与等值与换父不报、界外尾段不判 | 2026-12-20 |
| skip_reports_only_deeper_than_one_level | 判据·越级 | 给定逐级、回退与跳两级的层级串，当 `skip_positions`，则只跳过一级以上者在后者放报，逐级与回退不报；单条与空序列空态 | 2026-12-20 |
| dangling_reports_isolated_values_but_never_at_the_ends | 判据·悬空 | 给定孤立键值夹在两异值之间的序列、两端异值与全同值序列，当 `dangling_positions`，则只前后皆异者放报——序列两端不判 | 2026-12-20 |
| count_reports_whole_runs_whose_length_misses_the_declared_count | 判据·计数 | 给定三段等值连续段与期望项数三、二、一各一遍，当 `count_positions`，则段长不等于期望的整段放报、相等段静默——不挑首项 | 2026-12-20 |
| successor_edges_stay_total_at_component_and_level_bounds | 边界处全函数 | 给定层级顶值序列与分量顶值的编号对，当越级与断档判定，则顶值之后的加一溢出按放行处理——不回绕不误报 | 2026-12-20 |
| repeat_positions_match_the_definition_on_random_number_vectors | 性质·序列谓词 | 给定随机编号向量序列（零到八条、段一至三、分量零至八），当重复判定与判据 `oracle` 对拍，则报出集逐元素相同 | 2026-12-20 |
| gap_positions_match_the_definition_on_random_number_vectors | 性质·序列谓词 | 给定随机编号向量序列，当断档判定与判据 `oracle` 对拍，则报出集逐元素相同 | 2026-12-20 |
| regress_positions_match_the_definition_on_random_number_vectors | 性质·序列谓词 | 给定随机编号向量序列，当回退判定与判据 `oracle` 对拍，则报出集逐元素相同 | 2026-12-20 |
| skip_positions_match_the_definition_on_random_level_runs | 性质·序列谓词 | 给定随机层级串，当越级判定与判据 `oracle` 对拍，则报出集逐元素相同 | 2026-12-20 |
| dangling_positions_match_the_definition_on_random_value_runs | 性质·序列谓词 | 给定随机键值串，当悬空判定与判据 `oracle` 对拍，则报出集逐元素相同 | 2026-12-20 |
| count_positions_match_the_definition_on_random_value_runs | 性质·序列谓词 | 给定随机键值串与期望项数一至五，当计数判定与判据 `oracle` 对拍，则报出集逐元素相同 | 2026-12-20 |

### `crates/gloss-plumb/src/match/prescreen.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| trigger_table_marks_rules_by_first_char_intervals | 触发表按位标记 | 给定三类键面互异的规则与混排文本，当扫触发表，则命中位上各规则标记、区段外文本零标记、空文本零标记 | 2026-12-13 |
| anywhere_rules_stay_marked_on_every_text | 全域规则恒在场 | 给定全域触发规则与汉字键规则，当扫任意文本（含空），则全域规则恒被标记、键面规则只认自己的键 | 2026-12-13 |
| overlapping_first_chars_share_one_interval | 共享首字符并入同段 | 给定首字符共享的三条规则，当编触发表，则共享字符并入同段并携带双方、独立字符各自成段——扫线区段互不相交 | 2026-12-13 |
| swept_build_matches_the_per_window_reference_on_wide_scattered_ranges | 扫线建表与逐窗参照等价 | 给定宽散区段首集（大字符表面形态）与稀疏、拉丁首集并立，当扫线建表，则区间表与逐窗全量参照逐区间一致、探针文本标记逐位一致 | 2026-12-15 |

### `crates/gloss-plumb/src/match/sequence.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| constructor_refuses_elements_the_predicates_do_not_judge | 相称矩阵的要素拒绝 | 给定列举项上的重号、越级与对不上三类错配构造，当 `SequenceBody::try_new`，则各交回要素不相称的类型化错误 | 2026-12-20 |
| constructor_refuses_keys_the_predicates_do_not_read | 相称矩阵的键拒绝 | 给定重号带层级键与对不上带引导键的两类错配构造，当 `SequenceBody::try_new`，则各交回键不相称的类型化错误且消息点名谓词 | 2026-12-20 |
| constructor_refuses_parameter_violations_and_keeps_the_legal_shape | 参数规则与合法构造 | 给定计数缺期望项数、悬空带期望项数与期望项数为零三类组合加一类合法构造，当 `SequenceBody::try_new`，则各交回点名的类型化错误、合法者逐字段读回 | 2026-12-20 |
| sequence_projection_runs_gap_and_repeat_over_scanned_headings | 要素表投影与谓词衔接 | 给定含重复、跳号与回退的标题序列，当投影编号向量并跑三谓词，则报出区间即要素行区间、内容逐条对上 | 2026-12-20 |
| sequence_runs_over_scanned_items_for_dangling_and_counts | 列举项上的悬空与计数 | 给定孤立标记夹在两异值之间与各长度连续段的列举序列，当悬空与计数判定，则孤立项放报、段长不等于期望的整段放报 | 2026-12-20 |
| mismatch_judges_toc_entries_against_heading_title_suffixes | 对不上·目次对标题 | 给定目次区三条目次项与正文两条对应标题加一条缺席标题，当目次向对不上判定，则无标题可对（标题文字非其后缀）的目次项放报、有对应者静默 | 2026-12-20 |
| mismatch_judges_references_captions_and_sections_across_the_tables | 对不上·引注题注互查 | 给定被引题注、缺席题注与缺题注引注、无标题可对的节引注，当引注向与题注向判定，则各向缺席者放报、已对上者静默 | 2026-12-20 |
| unnumbered_elements_stay_off_the_numbering_sequences | 键缺位的要素不进序列 | 给定章体标题（无层级标记）加点分标题、单标记标题的文档，当重复与越级判定，则缺键行不参与序列、无对可判空态 | 2026-12-20 |
| mismatch_reports_exactly_the_unmatched_elements_on_random_documents | 性质·序列谓词 | 给定随机文档与随机声明要素，当对不上判定与逐要素核对 `oracle` 对拍，则报出集逐元素相同 | 2026-12-20 |
| repeat_reports_exactly_the_later_twins_on_random_documents | 性质·序列谓词 | 给定随机文档，当标题重复判定与逐行同值对拍 `oracle` 对拍，则报出集逐元素相同 | 2026-12-20 |
| constructor_anchors_missing_and_misform_on_bib_items | 文献谓词的相称矩阵 | 给定非文献要素上的缺项、文献要素带非项目键、缺键的缺项、缺拒绝字形面的出形与类型集错挂计数谓词的组合，当 `SequenceBody::try_new`，则各交回点名的类型化错误且消息可读 | 2026-12-21 |
| missing_predicate_reports_bib_rows_lacking_the_declared_item | 缺项谓词报缺键条目 | 给定无标识推断条目与带标识期刊条目的文献区，当按十六码缺类型标识与期刊缺页码两套声明判定，则无标识者放报、带键者静默 | 2026-12-21 |
| misform_predicate_reports_bib_items_off_the_declared_face | 出形谓词报出脸项目 | 给定全角括号标识与半角标识并存、半角著者分隔符并存的文献区，当按标识拒绝面与著者分隔面判定，则出脸项目区间放报（非条目区间）、合脸者静默 | 2026-12-21 |

### `crates/gloss-plumb/src/match/structure.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| range_body_filters_tokens_by_kind_and_separator | 范围件按声明过滤记号 | 给定混有数值范围与年份形态的文本，当按记号种类与分隔号声明过滤，则声内记号逐个交出、种类与分隔号在声明外的让位 | 2026-12-13 |
| percent_ranges_pass_only_when_declared | 百分号范围的声明门 | 给定带尾随百分号的记号，当声明不放行时运行则空、声明放行且种类在册时逐个交出——百分号形态归专门规则管的口径由声明承载 | 2026-12-13 |
| range_body_rejects_empty_faces_and_duplicate_separators | 范围件的拒收面 | 给定空种类表、空分隔号表与重复分隔号，当构造，则各自交回类型化错误且消息可读 | 2026-12-13 |
| pairs_body_yields_family_pairs_and_skips_external_spans | 配对件按家族交对 | 给定双引号家族的配平文本与落进外部区域的文本，当运行配对件，则配平者逐对交出并携带家族名、外部区域里的检出字符不进栈不成对 | 2026-12-13 |
| pairs_body_rejects_empty_names_and_blind_families | 配对件的拒收面 | 给定空家族名与无检出字符的盲家族，当构造，则各自交回类型化错误且消息可读 | 2026-12-13 |
| pairs_group_runs_each_family_and_triggers_on_the_char_union | 配对家族组逐家族配平 | 给定双引号与单引号两家族的混排文本，当家族组运行，则各家族在各自栈上配平并携带各自家族名、触发表取两家族检出字符的并集、空家族组在构造期拒绝 | 2026-12-13 |

### `crates/gloss-plumb/src/match/tally.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| tally_reports_the_qualifying_minority_elements | 开票报少数派 | 给定三票多数派加两票少数派的列举标记分布（每派下限二、门槛五百千分），当全文计票，则少数派各要素的区间按文档序放报、两派计数按首见序读回 | 2026-12-20 |
| tally_stays_silent_without_a_clear_majority | 开票·并列不开票 | 给定两派各两票的并列分布，当全文计票，则最高票并列时静默——无明确多数派不判谁改谁 | 2026-12-20 |
| tally_stays_silent_when_a_camp_misses_the_per_camp_floor | 开票·每派下限 | 给定三票加一票的分布（单票不成派），当全文计票，则不足每派下限的分布静默——孤例不是第二种写法 | 2026-12-20 |
| declared_camps_keep_off_list_values_off_the_ballot | 参判票值声明 | 给定两全角、四半角与顶格列举项混排的文档，当按缩进键计票，则无声明时顶格项参与投票、声明票值二与四后只有两派投票且少数派区间放报、空声明清单交回类型化错误 | 2026-12-20 |
| tally_respects_the_permille_ceiling_on_the_minority_share | 开票·千分门槛 | 给定少数派占比九分之四的分布，当门槛五百千分时放报、门槛四百千分时静默，则占比判定逐档成立——门槛是千分数，不用浮点 | 2026-12-20 |
| constructor_refuses_unscalable_keys_and_out_of_range_parameters | 构造拒收面 | 给定编号键、要素与键不相称、每派下限为零、门槛为零与越过千分的组合，当 `TallyBody::try_new`，则各交回点名的类型化错误且消息点名界；合法者逐字段读回 | 2026-12-20 |
| tallied_levels_read_marks_and_the_inferred_pattern_level | 票面归属随层级来源 | 给定带标记标题加模式标题加章体标题的文档，当按层级键计票，则标记行按声明层级、模式行按段数折算层级上选票，章体行无层级不上选票 | 2026-12-20 |
| tally_camps_count_exactly_the_per_element_attribution | 性质·计票一致 | 给定随机文档与全部可计票键组合，当全文计票的两派计数与逐要素归属折叠对拍，则逐派计数相同且总票数等于要素数——每要素恰投一票 | 2026-12-20 |

### `crates/gloss-plumb/src/pack/agent_tests.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| compile_stage_requires_exactly_one_agent_definition | 代理定义的恰一约束 | 给定缺代理定义与两份代理定义的包，当走全链，则分别交回零份与两份的定义数错误——输出面恰一份由装载期成立 | 2026-12-21 |

### `crates/gloss-plumb/src/pack/document_tests.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| compiled_pack_carries_sequence_and_tally_document_rules | 文档族两体的装载面 | 给定合法清单加 `c4-style` 目录下要素序列与全文计票两条规则，当装载，则匹配体各成其体、产出面交回无产出、计票缺省字段逐位读回 | 2026-12-20 |
| document_matchers_reject_field_scope_and_stray_fields | 文档族装载的作用面与杂散字段 | 给定字段作用面声明的要素序列规则与带越种类杂散字段的样本，当装载，则分别交回点名作用面与点名杂散字段的类型化错误——字段作用面下两体永不触发，装载期拒绝 | 2026-12-20 |
| document_sequence_rules_reject_inconsistent_predicates | 要素序列装载的谓词相称 | 给定计数缺期望项数与对不上带键两类样本，当装载，则各交回带文件与字段（match）的匹配体类型化错误 | 2026-12-20 |
| tally_rules_reject_vector_keys_and_out_of_range_thresholds | 全文计票装载的拒收面 | 给定计票带编号键与门槛越千分界两类样本，当装载，则各交回带文件与字段（match）的匹配体类型化错误 | 2026-12-20 |
| compiled_pack_carries_the_fields_matcher_body | 文献族装载·著录项目体 | 给定合法清单加 `ref-references` 目录下著录项目规则，当装载，则匹配体成其体、类型集与必备项目逐位读回 | 2026-12-21 |
| compiled_pack_carries_the_bib_missing_predicate_body | 文献族装载·缺项谓词体 | 给定合法清单加缺类型标识规则，当装载，则序列体成其体、谓词与类型集逐位读回 | 2026-12-21 |
| compiled_pack_carries_the_bib_misform_predicate_body | 文献族装载·出形谓词体 | 给定合法清单加标识字形规则，当装载，则序列体成其体、拒绝字形面逐位读回 | 2026-12-21 |
| fields_rules_reject_missing_type_set_or_required_item_and_field_scope | 著录项目装载的拒收面 | 给定字段作用面声明、缺类型集、缺必备项目与带越种类杂散字段的著录项目规则，当装载，则各交回点名字段或作用面的类型化错误 | 2026-12-21 |
| bibliography_predicates_reject_missing_key_or_face_and_unknown_codes | 文献谓词装载的拒收面 | 给定缺键缺项、类型集带未知码、类型集错挂出形与缺拒绝字形面的样本，当装载，则各交回类型化错误 | 2026-12-21 |

### `crates/gloss-plumb/src/pack/error.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| error_display_names_file_field_and_cause | 错误三问的展示面 | 给定带字段与整文件级两类装载错误，当展示，则前者点文件、字段与毛病、后者不带字段段 | 2026-12-13 |
| budget_failure_reports_both_sides_of_the_bound | 预算错误的两端证据 | 给定超界字节数与上限，当展示，则实量与上限同时在消息里 | 2026-12-13 |
| profile_refusal_names_the_charter_axis | 档案点名的轴别措辞 | 给定目标语言不符与作用面不符两类点名被拒，当展示，则两类在消息里可分辨 | 2026-12-13 |

### `crates/gloss-plumb/src/pack/fingerprint.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| fingerprint_is_stable_for_the_same_input | 指纹对同输入稳定 | 给定同一份文件清单，当两次计指纹，则逐位相同 | 2026-12-13 |
| fingerprint_moves_with_content_path_and_order | 指纹随内容路径移动 | 给定内容、路径、次序三组变体，当计指纹，则内容与路径一变即变、次序不敏感（按路径字典序折入） | 2026-12-13 |
| empty_pack_digests_to_the_format_marker_alone | 空包指纹 | 给定空清单，当计指纹，则交回形态标记的哈希而非零，且与非空包错开 | 2026-12-13 |
| path_content_boundary_resists_concatenation | 路径与内容的分隔 | 给定路径加内容可拼接成另一份路径的两份清单，当计指纹，则分隔字节挡住拼接撞流 | 2026-12-13 |

### `crates/gloss-plumb/src/pack/guide_tests.rs`

`L1` 链级夹具（工作包 3.6）：引导覆盖门禁的非法样本从合法夹具上裁出，
判据与编译环的装载判罚同口径；判据只看类型化错误与读回面。

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| popup_semantic_channel_refuses_a_rule_without_a_guide | 引导覆盖的装载期拒绝 | 给定弹窗档案与低依据等级的可修复规则缺引导段，当走装载链，则交回点名词段的缺引导错误——进弹窗档案语义通道的规则引导中英齐全由构造成立（工作包 3.6） | 2026-12-15 |
| popup_mechanical_channel_rules_load_without_a_guide | 机械通道规则免引导 | 给定弹窗档案与依据等级达门槛的可修复规则缺引导段，当走装载链，则照常装载——机械修正不经过模型，以规则名兜底（工作包 3.6） | 2026-12-15 |
| popup_profiles_demand_guides_from_advised_and_trial_rules_too | 只报点名与试验规则同受引导覆盖 | 给定弹窗档案只报点名或启用点名一条缺引导的规则，当走装载链，则各自交回缺引导错误——引号四条一类只报点名的诊断带引导进修复轮（工作包 3.6） | 2026-12-15 |
| non_popup_profiles_do_not_demand_guides | 引导覆盖只判弹窗档 | 给定仓库侧档案与缺引导的语义通道规则，当走装载链，则照常装载——覆盖面按设计钉在弹窗档案（工作包 3.6） | 2026-12-15 |
| a_guide_with_an_empty_action_is_refused | 引导动作的空值拒绝 | 给定引导段动作措辞为空白的规则，当走装载链，则交回点名词段的语法拒绝——引导段在场但为空与缺席同罪 | 2026-12-15 |

### `crates/gloss-plumb/src/pack/raw.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| raw_pack_accepts_the_four_kinds_and_sorts_the_manifest | 原文环的合法面与清单次序 | 给定四类落点俱全乱序提交的清单，当构造原文，则全收且按路径字典序存放——指纹与装载的次序前提在此登记 | 2026-12-21 |
| raw_pack_rejects_paths_outside_the_four_kinds | 落点形状的拒收面 | 给定规则缺组目录、事实表带多余段、档案带多余段、代理定义带多余段、登记表落点与错误扩展名七类路径，当构造，则全拒且交回线格式错误 | 2026-12-21 |
| raw_pack_rejects_empty_stems_and_traversal_segments | 路径段的边界 | 给定空文件干与目录穿越段，当构造，则拒收；非英文文件干合法，身份核对归下一环 | 2026-12-13 |
| raw_pack_enforces_the_file_budget_before_any_parsing | 单文件预算 | 给定超预算单文件，当构造，则交回带文件与上下限的预算错误——解析之前拒绝 | 2026-12-13 |
| raw_pack_enforces_the_total_budget_across_files | 全包总预算 | 给定合计超预算的多文件清单，当构造，则交回带上限的总预算错误 | 2026-12-13 |
| raw_pack_rejects_duplicate_paths | 重复路径的拒收面 | 给定同路径两份文本，当构造，则交回重复错误——重复即歧义，不静默合并 | 2026-12-13 |

### `crates/gloss-plumb/src/pack/tests.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| raw_stage_accepts_legal_manifest_and_rejects_budget | 原文环的正反样本 | 给定最小合法包与超预算文件，当走原文环，则合法包十一件全收、超界者交回预算错误 | 2026-12-21 |
| parse_stage_accepts_legal_files_and_rejects_unknown_fields | 解析环的正反样本 | 给定最小合法包与带未知字段的规则文件，当走解析环，则合法者三类文件齐备、未知字段者交回点名字段的拒绝 | 2026-12-13 |
| parse_stage_rejects_identity_and_vocabulary_breaks | 身份文法的拒收面 | 给定文件名与规则号不符的规则文件，当走解析环，则交回身份错误并点名期望形态 | 2026-12-13 |
| validate_stage_rejects_dangling_forbids_and_cross_group_files | 校验环的悬空与跨组 | 给定禁斥对端不在包内与规则落错组目录两份包，当走全链，则分别交回悬空规则与组目录错误 | 2026-12-13 |
| profile_file_identity_must_match_its_name | 档案身份即文件名 | 给定档案号与文件名不符的档案文件，当走全链，则交回身份错误 | 2026-12-13 |
| validate_stage_rejects_cyclic_mappings | 词表映射不成环 | 给定两条互指的词表映射，当走全链，则交回点名环点的成环错误 | 2026-12-13 |
| compile_stage_requires_each_sheet_face_exactly_once | 运行底座的恰一约束 | 给定缺一张底座面与两份同种底座面的包，当走全链，则分别交回缺员与多份的面数错误 | 2026-12-13 |
| compile_stage_refuses_lookaround_patterns_through_the_linear_gate | 线性门的由构造拒绝 | 给定写进后顾环视的模式规则，当走全链，则交回匹配体编译错误——环视不进包由构造成立 | 2026-12-13 |
| compiled_pack_carries_rules_profiles_sheets_agent_and_fingerprint | 已编译包的五件读回 | 给定最小合法包两次装载，则规则、档案、字符归类底座、代理定义逐件读回，启用面点名相符规则，句末面与汉字区段随包取面，两次指纹逐位相同 | 2026-12-21 |
| compiled_pack_drops_disabled_and_foreign_rules_from_the_face | 启用面按目标语言分流 | 给定中文规则与英文规则各一条加中英两份档案，当装载，则各档案的启用面只收目标语言相符者——相符却不该生效的走停用清单 | 2026-12-13 |
| embedded_pack_loads_with_the_shipped_fact_faces | 嵌入面随入库数据装载 | 给定编译期嵌入的包（命令行批次的最小样例数据），当取嵌入包，则种子规则与种子档案读回非空、包指纹非零——四张底座面恰一约束使嵌入面可装载 | 2026-12-14 |
| confidence_below_the_review_line_cannot_be_fixable | 置信度评审线的行为面 | 给定置信度七十且标可修复的规则，当走装载链，则交回点名置信度的评审线错误；同一置信改标只报则照常装载——评审线拦的是可修复声明不是低置信本身 | 2026-12-13 |
| profile_naming_a_rule_of_another_target_language_is_refused | 档案点名的目标语言轴 | 给定英文档案只报点名一条中文规则，当走装载链，则交回目标语言不符的点名拒绝并指向清单字段 | 2026-12-13 |
| profile_naming_a_rule_outside_its_scopes_is_refused | 档案点名的作用面轴 | 给定只收文档面的档案点名一条字段面规则，当走装载链，则交回作用面不符的点名拒绝并指向清单字段 | 2026-12-13 |
| enable_list_naming_a_non_trial_rule_is_refused | 启用清单只收试验规则 | 给定启用清单点名一条启用态规则，当走装载链，则交回点名规则的非试验拒绝——空转的启用清单是静默吞错，按显式失败处理 | 2026-12-13 |
| profile_file_rejects_unknown_fields_with_the_field_named | 档案文件的未知字段 | 给定档案文件带模式（schema）之外的字段，当走装载链，则交回未知字段拒绝并点名该字段——四件事之外的档案内容不静默忽略 | 2026-12-13 |
| a_targetless_profile_computes_its_face_across_both_targets | 目标语言缺席即不限 | 给定不声明目标语言的档案与中英规则各一条，当走装载链求启用面，则两条同入启用面、档案目标读回空——音标档一份服务两种目标 | 2026-12-15 |
| a_targetless_profile_still_refuses_names_outside_its_scopes | 不限目标的点名仍受作用面约束 | 给定不声明目标语言但只收文档面的档案点名一条字段面规则，当走装载链，则交回作用面不符的点名拒绝——不限目标不免除作用面核对 | 2026-12-15 |
| a_rule_naming_an_unknown_guard_is_refused_until_the_roster_carries_it | 命名守卫的名册封闭 | 给定模式规则引用名册外的守卫名，当走装载链，则交回匹配体错误并点名空名册——名册是引擎侧封闭代码面，装载入口不带名册参数，登记随工作包 3.3 | 2026-12-13 |

### `crates/gloss-plumb/src/repair/accept.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| improved_when_a_named_spot_survives_shifted_by_an_earlier_fix | 漂移残余不清零 | 给定点名两处、修复只删第一处且残余违约漂出旧跨度（甲　乙　丙改甲乙　丙），当验收，则判改善并带残余缘由——按旧坐标相交比对会漏判半修文本（评审 1 轮实证的回归测试） | 2026-12-16 |
| improved_survives_length_changes_inside_the_named_spans | 点名段内长度变化不伤判据 | 给定点名段被拉长一字符、尾段锚仍对上且另一违约原位仍在，当验收，则判改善并带残余缘由——未点名段包含不因段内长度变化误判 | 2026-12-16 |
| untouched_frame_reads_as_textual_containment_not_edit_tracking | 未点名段是文本包含判据 | 给定段内替换文复写相邻原文而原文被删的构造型输入（甲　好　丙改甲某好丙），当验收，则判清零——文本上看不出点名段外字符序列有变，判据不追踪编辑，语义在此钉明 | 2026-12-16 |
| cleared_when_every_named_spot_is_fixed_and_nothing_else_moves | 清零的分档边界 | 给定点名一处且修复只动该处的文本，当验收，则判清零且缘由为空——点名修净而四周未动 | 2026-12-16 |
| improved_adopts_a_round_that_only_edits_named_spans | 改善的分档边界 | 给定点名两处且修复只落其中一处、其余未动，当验收，则判改善且缘由恰为余下的点名诊断——采纳为新的底座 | 2026-12-16 |
| worse_when_the_edit_lands_outside_the_named_spans | 未点名未动的判据 | 给定改动落在点名跨度之外（头字符被换），当验收，则判劣化——未点名文本有变不得判清零或改善 | 2026-12-16 |
| worse_when_an_external_region_is_rewritten | 外部区域未动的判据 | 给定修复前后文本同一处外部区域内容被换，当验收，则判劣化——外部区域有变不得判清零或改善 | 2026-12-16 |
| worse_while_named_diagnostics_persist | 点名仍在即不收工 | 给定全等轮次（诊断与文本俱未动），当验收，则判劣化——点名未消且一无减少 | 2026-12-16 |
| cleared_keeps_the_unnamed_leftovers_in_the_reasons | 清零带未点名存量 | 给定点名清单只覆盖当轮一部分且其余诊断原样仍在，当验收，则判清零且缘由恰为未点名存量——缘由只带规则号与位置 | 2026-12-16 |
| cleared_verdicts_only_when_named_diagnostics_are_gone | 性质·清零必真 | 给定任意输入（两份文本、三次审计投影、两组外部区域），当判为清零，则每条点名规则在修复后审计里零诊断——按规则计不按跨度相交，位置漂移免疫 | 2026-12-16 |
| identical_rounds_clear_only_when_nothing_was_named | 性质·全等轮次不清零 | 给定全等轮次（文本、诊断与外部区域俱未动）且点名取全部诊断，当验收，则点名非空判劣化、点名真空判清零 | 2026-12-16 |
| grown_diagnostics_are_never_accepted | 性质·增员不放行 | 给定一条规则增员而总数仍降的修复例（三诊断换两诊断同规则），当验收，则判劣化——逐规则只减不增，不看总数 | 2026-12-16 |
| edits_outside_named_spans_are_never_accepted | 性质·越点名不放行 | 给定修复后文本在点名跨度之外改动一字符的样本，当验收，则判劣化——未点名文本有变不得判清零或改善 | 2026-12-16 |
| changed_external_regions_are_never_accepted | 性质·区域有变不放行 | 给定修复后外部区域多重集多出一员的样本，当验收，则判劣化——外部区域有变不得判清零或改善 | 2026-12-16 |
| verdicts_repeat_on_identical_assessments | 性质·判定确定 | 给定任意输入两次验收，则结论与缘由逐位相同——纯函数无隐藏状态 | 2026-12-16 |

### `crates/gloss-plumb/src/repair/guide.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| guide_table_hands_each_language_its_own_wording | 引导表的双册查找 | 给定带引导段的已编译规则，当按目标语言查动作措辞，则中英两册逐字读回各自措辞，引导结构整体可达 | 2026-12-16 |
| guide_table_leaves_guideless_and_unknown_rules_uncovered | 引导表的缺档面 | 给定缺引导段与表外规则号，当查动作措辞与引导结构，则一律交回空——兜底归宿主，本件不代行 | 2026-12-16 |

### `crates/gloss-plumb/src/repair/request.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| same_field_same_rule_hits_merge_into_one_row_with_ascending_positions | 同字段同规则并成一行 | 给定同字段同规则多处命中（含重复跨度）与其他字段、其他规则的命中，当构造请求，则前者并成一行且位置升序去重、后者各留一行 | 2026-12-16 |
| rows_sort_by_severity_desc_then_first_position_then_field_then_rule | 行序按严重度先于位置 | 给定不同严重度与位置交错的命中集，当构造请求，则错误先于警示先于提示、首位位置升序、同级同位按字段序与规则号兜底全序 | 2026-12-16 |
| capped_request_flags_truncation_and_drops_the_off_budget_rows | 封顶附截断标记 | 给定三行命中集与行预算二，当构造请求，则保留排序在前两行、置截断标记、预算外行不静默溢出 | 2026-12-16 |
| request_within_the_cap_carries_no_truncation_flag | 预算内不置截断 | 给定两行命中集与行预算二，当构造请求，则全部保留且截断标记为假 | 2026-12-16 |
| empty_items_build_an_empty_untruncated_request | 空清单的平凡请求 | 给定空命中清单，当构造请求，则行清单为空且不置截断标记 | 2026-12-16 |
| finding_projection_carries_field_rule_span_severity_and_action | 发现到请求项的投影 | 给定带引导的发现，当按字段投影为请求项，则字段序号、规则号、跨度、严重度与动作措辞逐项读回 | 2026-12-16 |
| named_positions_flatten_rows_into_rule_position_pairs | 行清单到点名清单的展开 | 给定含多位置行的请求，当展开点名清单，则每行每个位置折成一条规则号加位置对——验收判据的交接面 | 2026-12-16 |

### `crates/gloss-plumb/src/scan/code.rs`

| 名称 | 目标 | 场景与结果 | 更新日期 |
| --- | --- | --- | --- |
| equal_length_inline_code_is_marked_and_stray_ticks_are_not | 等长行内代码划区落单不划 | 给定行内代码与落单反引号，当检出，则等长配对的代码段连定界符成区、落单不成区 | 2026-12-14 |
| fenced_blocks_are_marked_and_ticks_inside_do_not_pair | 围栏块整段划区 | 给定三引号围栏与围栏内反引号，当检出，则围栏整段成区、围栏内反引号不参与配对 | 2026-12-14 |
| only_equal_length_tick_runs_pair | 等长反引号串才配对 | 给定双反引号串与单反引号串混排，当配对，则等长串互配、不等长不配 | 2026-12-14 |

### `crates/gloss-plumb/src/scan/class.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| minimal_sheets_classify_the_sample_glyphs | 八类封闭分类的每类可观察 | 给定事实表最小样例与八类各至少一个代表字符（半角字母数字标点、空白含全角空格、汉字含扩展区段、中文标点区段、全角形式区段、其他），当逐字符归类，则类与预期一致 | 2026-12-13 |
| sheets_read_back_the_construction_faces | 事实表五样读回一致 | 给定带弯引号对、两对括号与两枚单位符号的事实表，当读弯引号、括号对与单位查寻，则与构造逐位一致，整词精确匹配前缀不误中；登记面缺席的样例查词为否 | 2026-12-15 |
| sheets_match_registered_terms_exactly_and_case_sensitively | 登记面整词精确匹配 | 给定在册词、变体大小写与带后缀词形，当查登记面，则原形命中、大小写有异与超长词形不中 | 2026-12-15 |
| sheets_reject_empty_and_unsorted_term_faces | 登记面的拒收面 | 给定乱序表、相等邻居与空词条，当构造，则交回类型化错误且消息点名升序要求 | 2026-12-15 |
| sheets_reject_reversed_and_overlapping_han_ranges | 汉字区段的拒收面 | 给定倒挂区段与相邻重叠区段，当构造，则交回类型化错误且倒挂者携带两端码位 | 2026-12-13 |
| sheets_reject_collapsing_and_repeated_pairs | 引号与括号对的拒收面 | 给定两端相同的弯引号对、两端相同的括号对与重复括号对，当构造，则三类各自交回类型化错误 | 2026-12-13 |
| sheets_reject_empty_and_unsorted_unit_tables | 单位表的拒收面 | 给定空符号、乱序表与重复符号，当构造，则交回类型化错误且消息点名升序要求 | 2026-12-13 |

### `crates/gloss-plumb/src/scan/document.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| marked_headings_carry_level_number_vector_and_forms | 适配器标记标题的属性折出 | 给定掩蔽文本与两枚标题标记，当扫描文档要素，则每枚标记一行标题：层级原样读回、编号向量按段折出、序次形式与点号形态按分隔记号归类、编号与题名间空格读回、题名区间取编号后首个非空白起 | 2026-12-20 |
| pattern_headings_detect_chapter_and_dotted_numbering_without_marks | 无标记文本的模式标题 | 给定章体行与多段点分阿拉伯行加一行正文，当无标记扫描，则两行各出一行标题（层级未知置空）、正文行不认领，单段与汉字序数行不进标题表 | 2026-12-20 |
| list_items_read_marker_form_indent_and_final_punct | 列举标记缩进与句末标点的读出面 | 给定顿号、括号、数字加点、圈点与缩进列举行的文档，当扫描，则各标记形态与缩进逐位读回；单段下脚点加空白的行归标题（工作包 7.3 分类次序调整），题名带句读或顿号收尾的照归列举 | 2026-12-20 |
| captions_read_kind_chapter_prefix_ending_and_formula_tail | 题注行的事实行 | 给定图表行首题注（带章前缀、冒号结尾、空格结尾与行尾收束）与含数学记号的行尾括号编号行，当识别，则种类、编号、章前缀、行序与结尾形态逐行读回，行尾括号编号折出章前缀 | 2026-12-20 |
| toc_entries_open_at_the_region_marker_and_read_leader_and_page | 目次区的开合与条目 | 给定“目次”开行加点线引导与空格引导两形条目、一条正文与一行题注，当逐行走定，则开行后两条目读出标题文字、页码与引导形态，正文行闭合目次区，其后题注行归题注表 | 2026-12-20 |
| references_read_object_number_pairs_and_skip_opaque_regions | 引注的触发词判读与掩蔽 | 给定如图、详见、按式、见第几章与见几几节五形加反引号掩蔽区，当字符级扫描，则五种被引对象与编号向量逐条读回，掩蔽区内的触发词不产出，命中区间不越入掩蔽 | 2026-12-20 |
| external_regions_and_marks_suppress_line_classification | 掩蔽与标记的整行放行 | 给定被标记的标题行、未标记的汉字序数行与被外部区域覆盖的列举行，当分类，则标记行只出标题行、外部区域整行不出任何要素行 | 2026-12-20 |
| unmarked_han_ordinal_lines_classify_as_list_items_not_headings | 汉字序数行的有意归属 | 给定无标记的“一、”行，当扫描，则该行归列举项（标记形态汉字）而不进标题表——模式标题只认章体与多段点分阿拉伯，属已登记的有意判定 | 2026-12-20 |
| malformed_marks_and_external_regions_are_rejected_with_typed_errors | 输入面的类型化拒绝 | 给定越界、零级、乱序、重叠的标记与越界外部区域五组输入，当扫描，则各自交回点名的类型化错误且消息可读，不静默截断 | 2026-12-20 |
| document_element_tables_are_well_formed_on_arbitrary_documents | 性质·区域良构扩到文档要素 | 给定任意行结构化文档文本（编号、标记、题注、目次、引注与正文词元折出）加任意有界外部区域与逐行折出的标题标记，当扫描两遍，则恒成功且五张表各自升序互不相交不越界、两次逐位相同、每枚标记恰对应一行标题 | 2026-12-20 |

### `crates/gloss-plumb/src/scan/document/bib/entry.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| standard_entry_reads_number_then_title_without_author | 标准条目的编号加名称连写面 | 给定显式 `[S]` 标识的无著者标准条目，当拆项目，则标准编号带年份连号一并读回、题名右移到编号分隔之后，无著者分隔不惩罚 | 2026-12-21 |
| patent_entry_carries_number_title_and_issue_date | 专利条目的编号题名与发布日期 | 给定 `[P]` 标识条目（编号在题名段内、行末裸日期），当拆项目，则专利申请号、题名、类型标识与发布日期各自成项，题名与编号重叠按原式保留 | 2026-12-21 |
| electronic_entry_carries_dates_and_url | 电子文献的日期与路径 | 给定带载体标识的电子文献条目（更新日期加引用日期加路径），当拆项目，则圆括号更新日期、方括号引用日期与路径各自成项，路径尾句点不进字段 | 2026-12-21 |
| anonymous_entry_degrades_to_whole_title_without_author_cut | 匿名条目的整题名归属 | 给定书名词组式句前串（判不出著者名单），当拆项目，则整段按题名处理，不把书名当人名切著者——保守方向与原式一致 | 2026-12-21 |

### `crates/gloss-plumb/src/scan/document/bib/marker.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| entry_marker_reads_bracketed_and_bare_forms_with_content_offset | 条目编号的形态面与正文起点 | 给定方括号编号、裸顿号编号与小数点章节号行，当扫编号，则前两者交回编号区间与含行首空白的正文起点，章节号（分隔号后接数字）不认领 | 2026-12-21 |
| type_marker_selection_rejects_title_brackets_and_prefers_carrier_code | 真类型标识的字段边界判据 | 给定载体标识条目与题名夹方括号缩写的条目，当选标识，则前者按载体分隔号前的已知码选中，后者的题名缩写不认——交回 `None` 交类型推断 | 2026-12-21 |

### `crates/gloss-plumb/src/scan/document/bib/mod.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| monograph_entry_splits_into_items_with_spans | 专著条目的项目拆分面 | 给定文后专著条目，当逐条解析，则著者、题名、类型标识、出版地、出版者、出版年与页码各自带原文区间成项，类型折为专著 | 2026-12-21 |
| journal_entry_carries_volume_and_pages | 期刊条目的卷期页码 | 给定期刊条目（刊名、年、卷期、页码），当拆项目，则出版物名整段不拆冒号、卷期与页码各自成项 | 2026-12-21 |
| prose_without_section_yields_no_entries | 正文引注不进条目表 | 给定正文里夹条目形态字串但无文后参考文献段的文档，当扫描，则条目表为空——区域定位先行 | 2026-12-21 |
| entry_lookup_finds_item_by_name_only | 按项目名的查找面 | 给定学位论文条目，当按项目名查找，则在册项目交回区间、表外项目（页码缺席）交回 `None` | 2026-12-21 |

### `crates/gloss-plumb/src/scan/document/bib/recognize.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| author_sep_cuts_chinese_name_lists_and_stays_anonymous_on_titles | 著者题名分隔点的中文面 | 给定中文姓名、顿号逗号名单、书名与词组四形句前串，当选分隔句点，则姓名与名单切首个句点，书名词组判匿名不切——保守方向锁死 | 2026-12-21 |
| author_sep_walks_latin_initials_to_the_surname_boundary | 分隔点的英文首字母面 | 给定首字母起手的西文名串与姓前名后的名单串，当选分隔点，则前者跳首字母落在姓后句点，后者取名单末句点并标歧义 | 2026-12-21 |
| personal_name_reads_surname_tables_and_compound_surnames | 人名判据的表驱动面 | 给定单姓、复姓、词组与多形名单，当判人名与著者名单，则单姓两到三字收、复姓三四字收、词组拒、名单逐段判定、等字收尾放行 | 2026-12-21 |
| prose_lines_take_leads_and_flagged_anchors | 说明行守卫的形态面 | 给定引导行、顶格说明句、著录续行与短句，当判说明行，则引导词行认、顶格主语句认、带年份锚点的折行续行与短句不认 | 2026-12-21 |

### `crates/gloss-plumb/src/scan/document/bib/section.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| section_anchor_takes_the_last_heading_and_stops_at_boundary | 区域锚的最后一处与部件边界 | 给定目录同名标题、正文后真标题与其后附录行，当定位区域，则取最后一处标题、内容止于附录行首 | 2026-12-21 |
| headingless_fallback_requires_dense_anchored_tail | 无标题兜底的密度门槛 | 给定文末连续著录条目与正文步骤列表两形，当定位区域，则前者按兜底认段，后者（缺著录锚点与强锚点密度）不认 | 2026-12-21 |
| unmarked_tail_splits_prose_lines_out_of_numbered_entries | 编号条目间说明行的拆出 | 给定编号条目夹注字引导行的段，当切条目，则说明行独立成块，前后条目互不污染 | 2026-12-21 |
| external_region_lines_are_skipped_and_blocks_clipped | 代码片段行的跳过与截断 | 给定条目间夹围栏代码块的段与片段区间，当切条目，则片段内编号行不成条目、条目区间在片段起点截断 | 2026-12-21 |

### `crates/gloss-plumb/src/scan/latin.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| latin_words_start_on_letters_stop_at_cjk_and_skip_single_letters | 片段的起点终点与最短长度 | 给定汉字夹单词、单字母与数字起头三段文本，当扫描，则只在半角字母上起头、遇汉字截止、单字母不成片段、数字不作起点 | 2026-12-13 |
| latin_words_swallow_inner_punct_and_shrink_cut_tails | 词内标点吸收与尾部收缩 | 给定英文句、尾随逗号、双加号、单词问号与多词问号五段文本，当扫描，则词内标点与空格续段被吸收、切错尾部收缩、问叹号按词数取舍 | 2026-12-13 |
| latin_urls_and_paths_claim_their_spans | 网址与路径先认领 | 给定四类网址前缀与盘符、点斜杠、点、波浪线四类路径形态，当扫描，则各自整段认领为网址或路径种类 | 2026-12-13 |
| latin_units_need_a_registered_symbol_and_a_digit_before | 单位判据的双条件 | 给定数字后随登记符号、裸登记符号、跳空格数字与登记表外符号四段文本，当扫描，则只有登记面内加紧邻数字的成单位，其余是词 | 2026-12-13 |
| latin_abbrs_need_short_upper_cores_or_dotted_marks | 缩写判据的两形态 | 给定全大写短串、多点短记号与全大写多点长串三段文本，当扫描，则前两类成缩写、长串不进缩写面 | 2026-12-13 |
| latin_gaps_mark_half_punct_between_printable_sides_with_a_letter | 窄缝的两侧判据 | 给定词间逗号、句读隔词、千分位、中文数字列表与全角引号五段文本，当扫缝，则只在两侧可打印半角、至少一侧字母处出缝，区间含两侧空格 | 2026-12-13 |
| latin_gaps_do_not_rescan_inside_a_previous_span | 窄缝不回扫已覆盖位置 | 给定连续两组缝隙与句号链两段文本，当扫缝，则上一段覆盖过的位置不再起缝，逐个补缝场景只出后缝 | 2026-12-13 |
| latin_multi_word_bodies_split_phrase_from_sentence | 多词片段按句末标点分类 | 给定无句末标点与带叹号、带点号缩写的多词文本，当扫描，则句末标点收尾的成句、否则成短语 | 2026-12-13 |
| latin_output_stays_ordered_disjoint_and_in_bounds | 性质·区域良构的片段窄缝面 | 给定任意偏置混合文本（词元级字母数字汉字全半角标点引号连接号与网址路径单位词元），当扫描片段与窄缝，则各自升序互不相交不越界 | 2026-12-15 |

### `crates/gloss-plumb/src/scan/mod.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| region_map_validates_per_kind_order_and_disjointness | 区域表的逐种类校验 | 给定乱序、重叠、首尾相接与空表，当构造，则乱序与重叠各交回点名种类与两条越界跨度的类型化错误，相接与空表通过 | 2026-12-13 |
| region_map_rejects_duplicate_kinds_instead_of_silently_keeping_one | 重复种类的拒收面 | 给定同一种类出现两条的条目集，当构造，则交回点名种类的类型化错误且消息可读——读侧只认首条，重复即静默吞并 | 2026-12-13 |
| region_map_reads_back_tables_by_kind | 区域表的按种类读回 | 给定两类各一跨度与一类缺席的表，当按种类读，则在册者读回一致、缺席者回空、种类清单与构造次序一致 | 2026-12-13 |
| structure_merges_scanned_and_external_regions_by_kind | 装配是并表不是改判 | 给定混排文本（缩写词、图表编号、网址），当装配，则各类区域各进各自种类、联合面收全部片段、外部区域缺席为空表 | 2026-12-13 |
| structure_carries_external_regions_and_rejects_bad_ones | 外部区域的携带与拒收 | 给定良构外部区域与越界、互相重叠的外部区域，当装配，则良构者原样进表，越界与重叠各交回类型化错误 | 2026-12-13 |
| every_paired_paren_claims_the_annot_kind_and_nested_pairs_merge | 注记括号区扩为全部配对并合并嵌套 | 给定一纯西文对一含汉字对加一组嵌套对的全角括号文本，当装配，则每对整对划区（含括号本身，混排对不再让出）、嵌套对合并为单个极大跨度且区域表逐位良构 | 2026-12-18 |
| translated_english_quotes_enter_the_annot_kind_untranslated_yield | 形态四引文注区认领与让位 | 给定弯引号对包英文短语或整句的文本，当装配，则内容无汉字且含词间空格、紧跟全角括号对（译文括注）的整段划区，无译文括注的不划区 | 2026-12-14 |
| structure_reads_range_tokens_alongside_the_region_table | 记号清单与区域表同源 | 给定含数值范围的文本，当装配，则范围清单携带分类且跨度与区域表内的范围种类逐位一致 | 2026-12-13 |
| structure_errors_are_typed_and_readable | 装配错误的类型化面 | 给定越界、种类重叠与覆盖越界三类错误，当读消息，则各自点名关键证据且可读 | 2026-12-13 |
| regions_are_well_formed_for_every_kind_on_arbitrary_text | 性质·区域良构扩到全部区域种类 | 给定任意偏置混合文本（词元级字母数字汉字全半角标点四类引号括号连接号冒号百分号空白与网址单位标准号词元）加任意良构外部区域，当装配，则恒成功且每一种类升序互不相交不越界、两次装配逐位相同 | 2026-12-13 |

### `crates/gloss-plumb/src/scan/pairing.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| straight_quotes_pair_by_alternation_and_report_unclosed | 无方向家族的交替配平 | 给定一枚落单、闭多于开与恰成一对的直引号文本，当配平，则落单与闭多于开报失衡、成对者交出一对 | 2026-12-13 |
| curly_quotes_pair_by_direction_and_flip_when_the_convention_reverses | 方向栈与全篇约定翻转 | 给定正常配对、整段反向与同家族嵌套三段文本，当配平，则按字符方向配对、首闭翻转成交替、嵌套出内外两对 | 2026-12-13 |
| multi_paragraph_quotes_leave_line_initial_opens_unreported | 多段引文的行首判据 | 给定每段开头仅前引号末段收后引号的合法形态与段首开了后面忘了闭的残缺形态，当配平，则前者放行且末段完整配对仍解出、后者报失衡 | 2026-12-15 |
| paired_balance_carries_no_unclosed_positions | 配对即无未闭合位不变量 | 给定多段引文形态（每段开头仅前引号、末段收后引号），当解算配对，则余额判定为配对时未闭合位为空——引擎按未闭合位出报，带位会把豁免形态报成失衡（语料差分抓到的回归） | 2026-12-15 |
| english_adjacent_and_skipped_positions_stay_off_the_stack | 英文邻接与跳过跨度 | 给定词内撇号文本与代码片段内的落单引号，当配平，则两者都不进栈、不误报失衡 | 2026-12-13 |
| brackets_pair_by_direction_when_english_adjacency_is_off | 括号家族的方向栈 | 给定紧贴英文的配平括注、真失衡、孤儿闭括号与同形嵌套四段文本，当配平（英文邻接关），则配平者交出对、失衡者报失衡、嵌套出内外两对 | 2026-12-13 |

### `crates/gloss-plumb/src/scan/range.rs`

### `crates/gloss-plumb/src/scan/zones.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| single_letter_zones_claim_lonely_letter_tokens_not_subscripted_ones | 单字母放行区的认领面 | 给定单字母变量、字母数字连串、下脚点缩写、两字母段与纯中文五段文本，当划区，则全单字母且词尾不跟下脚点的连串整串入区，其余不入 | 2026-12-15 |
| measure_marks_claim_digit_adjacent_primes_only | 计量记号区的认领面 | 给定数字后随的分秒号英寸记号与汉字后随、孤立撇号各形态，当划区，则只有前邻数字的记号单字入区 | 2026-12-15 |
| bare_term_zones_claim_registered_tokens_exactly | 裸词登记区的整词精确认领 | 给定登记面在册词、带后缀词形与未登记词形三段文本，当按登记面划区，则在册整词入区、后缀形与未登记形不入 | 2026-12-15 |

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| numeric_ranges_are_the_default_classification | 缺省分类与四枚连接号 | 给定半角连字符、全角一字线、半一字线与一字线分隔的数值段，当扫描，则前三者归数值范围、一字线形单列 | 2026-12-13 |
| figure_and_ordinal_and_time_forms_leave_the_range_face | 图表序次与时刻的让位 | 给定图表编号、尾部带连号的图表编号、序次编号与冒号钟点内的子串段，当扫描，则图表认前缀、序次双侧夹住、时刻子串从钟点认出 | 2026-12-13 |
| standard_numbers_and_percent_ranges_are_set_apart | 标准编号与百分号范围 | 给定标准号前缀、自带百分号与隔空格百分号三段文本，当扫描，则标准号归编号面、自带者归百分号面、隔空格者仍归数值范围 | 2026-12-13 |
| year_and_date_forms_take_the_em_dash_jurisdiction | 年份与日期形态归时间起止 | 给定四位年份对、补年月、完整日期、后随月份与月日段五段文本，当扫描，则各归时间起止或其子类 | 2026-12-13 |
| month_day_needs_a_preposition_anchor_and_a_context_tail | 月日的三道闸 | 给定介词夹合法月日加语境词尾、量词尾、无介词与带小数四段文本，当扫描，则只有第一段进月日面 | 2026-12-13 |
| range_scanning_skips_numbers_glued_to_digits_or_dots | 起点判据与续扫次序 | 给定冒号钟点、点号夹数与连号链三段文本，当扫描，则起点被数字或点号占住的不起记号、连号链只出首段 | 2026-12-13 |
| range_tokens_stay_ordered_disjoint_and_in_bounds | 性质·区域良构的范围记号面 | 给定任意偏置文本（词元级数字汉字标点连接号冒号百分号与年份标准号词元），当扫描，则记号升序互不相交不越界且左右两数落在记号跨度内 | 2026-12-13 |

### `crates/gloss-plumb/src/solve/guard.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| hard_avoidance_yields_on_any_shared_position | 硬避让按相交判 | 给定外部区域与共享单字符位、相接不共享的两条候选，当分流，则前者让开、后者放行——求解层强制，不靠规则声明 | 2026-12-13 |
| declared_avoid_drops_fully_contained_candidates | 规则避让按完全落入判 | 给定声明避让区域内与压线穿过两条候选，当分流，则区域内者弃、穿线者留——与硬避让刻意两把尺子 | 2026-12-13 |
| jurisdiction_bounds_the_rule_to_its_declared_regions | 限定辖区的声明语义 | 给定辖区内、辖区外与辖区声明为空三种候选，当分流，则内者留、外者弃、空辖区全弃——判空看声明，防全文动手 | 2026-12-13 |
| protected_zones_and_span_caps_demote_instead_of_dropping | 保护区与跨度上限降级 | 给定保护区命中与超限、贴上限两条候选，当分流，则命中与超限降级为只报诊断（各带缘由）、贴限以内照常落地 | 2026-12-13 |
| whitelist_yields_and_the_check_order_sticks | 白名单让开与判据次序 | 给定白名单区内候选与同时候避让与白名单的候选，当分流，则前者让开、后者以避让缘由弃——判据次序可观察 | 2026-12-13 |
| fallback_rules_yield_to_other_rules_claims | 兜底让开只作用于标记者 | 给定与具体规则重叠、未被声索、同位非兜底三条候选，当兜底让开，则重叠者弃（带缘由）、未声索者留、非兜底者留 | 2026-12-13 |
| fallback_yields_to_reports_and_demoted_diagnostics | 既报出也进让开参照面 | 给定兜底候选与只报规则的同位既报出，当兜底让开，则候选弃——参照面不止修正候选 | 2026-12-13 |
| fallback_diagnostics_yield_like_candidates | 降级诊断同样让开 | 给定兜底与非兜底规则各自的保护区降级诊断加同位既报出，当兜底让开，则兜底诊断弃、非兜底诊断留 | 2026-12-13 |
| hard_avoidance_keeps_landed_fixes_off_external_regions | 性质·硬避让 | 给定任意候选与外部区域表，当裁决，则落地修正与外部区域零字符位共享 | 2026-12-13 |
| declared_avoid_keeps_outputs_off_the_avoid_regions | 性质·避让成立 | 给定带避让表的任意候选集，当裁决，则该规则的产出（落地与降级）不落入自己的避让区域 | 2026-12-13 |
| fallback_outputs_never_share_positions_with_other_rules_claims | 性质·兜底让开 | 给定任意候选与既报出，当裁决，则兜底规则的产出不与其他规则任何落地、降级、既报出共享字符位 | 2026-12-13 |

### `crates/gloss-plumb/src/solve/mod.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| solve_routes_triage_fallback_and_schedule_end_to_end | 裁决入口三段组装 | 给定具体规则、兜底规则与压外部区域的候选各一，当裁决，则具体修正落地、兜底让开、硬避让弃，产物三路各就各位 | 2026-12-13 |
| solve_is_reproducible_on_identical_audits | 裁决可复现 | 给定同一审计（含跨度上限降级路径）两次裁决，则产物逐位相等 | 2026-12-13 |
| solve_error_is_typed_and_readable | 装配不变量类型化 | 给定越界的两条跨度构造裁决错误，当读消息，则携带两条越界跨度且可读——崩溃家族不进生产路径 | 2026-12-13 |
| candidate_order_puts_weight_first_and_replacement_last | 候选全序四级判据 | 给定权重悬殊、同键孪生与同键异替换的候选，当比较，则权重降序、孪生相等、异替换按替换字节定向 | 2026-12-13 |

### `crates/gloss-plumb/src/solve/region.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| validated_constructor_accepts_sorted_disjoint_and_touching_tables | 区域表的合法构造面 | 给定有序、相接、单成员、空表与含定位空跨度的表，当 `RegionTable::try_new`，则全部通过且读回一致 | 2026-12-13 |
| validated_constructor_rejects_unordered_and_overlapping_tables | 区域表的拒收面 | 给定乱序、重叠与重复跨度的表，当构造，则分别交回乱序与重叠的类型化错误，消息点名类别 | 2026-12-13 |
| covers_requires_full_containment_of_one_member | 完全落入判据 | 给定成员自身、内部、定位点、越端、缝隙与出界的候选，当 `covers`，则前三类命中、后三类不命中 | 2026-12-13 |
| intersects_any_requires_one_shared_character_position | 任一字符重叠判据 | 给定压边、贴头、成员内部与相接、出界、空跨度的候选，当 `intersects_any`，则前三类真、后三类假——硬避让专用 | 2026-12-13 |
| reads_return_the_construction_spans_in_order | 读回即构造次序 | 给定两成员表，当读成员，则次序与构造一致——表的有序性在读侧可复核 | 2026-12-13 |
| tables_stay_ordered_and_pairwise_disjoint | 性质·区域良构 | 给定任意构造成功的区域表，当逐成员复核，则有序且互不相交 | 2026-12-13 |

### `crates/gloss-plumb/src/solve/schedule.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| duplicates_collapse_onto_the_higher_ranked_candidate | 去重留排序键最高者 | 给定同跨度同替换的两条候选，当裁决，则高者留存、低者以重复缘由记下并者 | 2026-12-13 |
| mutex_groups_keep_one_per_group_per_span | 互斥组桶键带跨度 | 给定同组同跨度两条与同组不同跨度一条，当裁决，则同桶留一条、不同跨度各自保留 | 2026-12-13 |
| forbids_resolve_pairwise_in_either_declaration_direction | 禁斥任一方向生效 | 给定两个声明方向各一对重叠候选，当裁决，则胜负都由排序键定、未声明者不牵连 | 2026-12-13 |
| scheduling_picks_the_exact_optimum_on_a_known_case | 调度取总权重最大 | 给定一条全幅与两条半幅同权重的候选，当裁决，则两条半幅胜出——人工可验的最优例 | 2026-12-13 |
| adjudication_is_deterministic_regardless_of_input_order | 裁决与输入次序无关 | 给定同一候选集两种提交次序，当裁决，则选中集与放弃清单逐位一致 | 2026-12-13 |
| selection_returns_original_indices_of_the_optimum | 选择函数的公开面契约 | 给定已知最优例、空输入与单条输入，当选择，则返回原输入下标升序与空 | 2026-12-13 |
| scheduling_is_optimal_against_every_disjoint_subset | 性质·调度最优 | 给定八条以内任意区间与权重，当穷举全部子集对拍，则选中集自身互不相交且总权重恰等于最大不相交子集 | 2026-12-13 |

## 集成测试

### `crates/gloss-plumb/tests/char_map_property.rs`

`L1` 进程内集成测试：逐字符归一性质（设计 8.3）的宿主。性质判据本身写在本
测试，缘由是层次约束——闭环层不得引用装载边界，引擎行允许面不含装载边界
一层，嵌入包从测试目标进，与规则自带用例同址。

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| char_map_rules_change_only_mapped_positions | 性质·逐字符归一 | 给定任意偏置混合文本（汉字序数字母数字标点空白加任意统一码字符与高频繁体字形含反引号），当嵌入包内产出面为字符表的每条规则单规则闭环，则终稿与原文等长且逐位保持原字或按表换字（保持支含规则声明避让的区，如码片区；换字支沿映射链取不动点），表外字符位不动 | 2026-12-15 |

文件：`crates/gloss-plumb/tests/cli_protocol.rs`（`L1`，起 `plumb` 二进制进程、喂输入行、比对输出行与退出码——`check` 逐行协议、`fix` 与 `verify` 修复核验协议（工作包 9.1，可选配方的后端）、`agent` 定义转储（工作包 9.2）、`test` 用例运行器、`fingerprint` 指纹行与用法出口）。

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| check_reports_findings_line_by_line_reusing_the_input_id | 逐行协议按身份回配 | 给定可修命中、只报点名命中与模式命中三类输入行（弹窗纯文本档），当喂进程，则发现行逐行回配输入身份、只报标记按档案面逐位区分、每条发现必带动作措辞——引导段优先、缺引导以规则名兜底、再缺席退规则号（工作包 9.1 的措辞链）逐字节符合 | 2026-12-21 |
| check_routes_headings_marked_lines_through_the_document_path | 整篇输入行的路由 | 给定字段档案加标题标记非空与空的两行同文本，当逐行审计，则两行发现逐位一致（整篇路径重现字段发现）、标记起止倒置交回用法错退出六十四 | 2026-12-20 |
| check_masks_findings_inside_opaque_regions | 外部区域随行压制发现 | 给定命中完全被外部区域覆盖的输入行，当喂进程，则发现行空——诊断不在外部区域里报 | 2026-12-14 |
| check_rejects_unknown_profiles_with_the_usage_exit | 档案不在包内归用法错 | 给定包内不存在的档案号，当喂进程，则退出码六十四、标准错误点名档案 | 2026-12-14 |
| check_rejects_malformed_input_lines_with_the_usage_exit | 行形态问题归用法错 | 给定缺字段、目标语言表外、外部区域倒置与越界四类输入行，当喂进程，则各自退出码六十四、标准错误点名缘由 | 2026-12-14 |
| the_popup_profile_advises_quote_pairs_instead_of_applying_them | 弹窗档引号只报不落地 | 给定含直角引号对的中文字段行（弹窗纯文本档），当喂进程，则引号条按只报点名给出发现、只报标记为真、引导动作带语境判断依据、正文零改动——引号处置走修复轮不走机械替换 | 2026-12-15 |
| the_phonetic_profile_serves_both_target_languages_without_declaring_one | 音标档不限目标共用一份 | 给定同段音标行携带中英两种目标语言（音标档），当喂进程，则两种目标各得一行、出界字符同位同判——目标语言缺席即不限由协议面验证 | 2026-12-15 |
| the_english_profile_takes_the_curly_quotes_into_its_allowed_face | 英文档弯引号入允许表 | 给定弯引号与直引号加汉字残留两类英文行（弹窗纯文本档），当喂进程，则弯引号行零发现、直引号行得只报点名加汉字残留——补集对正确形态静默 | 2026-12-15 |
| fix_rewrites_a_line_and_reports_the_net_change_on_original_coordinates | 修复行多出终稿与净变更 | 给定句号连用输入行（弹窗纯文本档），当喂修复进程，则改后文本、终止态、轮数与净变更（署名规则、原文起止、改前改后）逐字节符合——同一个闭环调用多输出终稿与净变更 | 2026-12-21 |
| fix_lands_several_disjoint_edits_and_keeps_advised_findings_as_leftovers | 修复落多条净变更、剩余诊断随行 | 给定半角冒号、直引号对与句号连用并存的输入行，当喂修复进程，则机械面两条净变更落地、终止态收敛、只报点名的引号条作为剩余诊断随行且动作措辞非空 | 2026-12-21 |
| fix_keeps_masked_regions_intact_and_rejects_document_marks | 修复不碰掩蔽区、拒收整篇标记 | 给定命中被外部区域覆盖与带标题标记的两行，当喂修复进程，则前者零净变更、掩蔽区内容原位，后者交回用法错退出六十四并点名只收字段行——整篇只审计不修复 | 2026-12-21 |
| fix_rejects_unknown_profiles_with_the_usage_exit | 修复的档案不在包内归用法错 | 给定包内不存在的档案号，当喂修复进程，则退出码六十四、标准错误点名档案 | 2026-12-21 |
| verify_clears_when_the_revision_fixes_every_named_finding | 核验清零档 | 给定修复前带句号连用、修复后删净的两份文本，当喂核验进程，则结论清零、修复后审计零发现——点名全部消失且未点名面未动 | 2026-12-21 |
| verify_improves_when_only_part_of_the_named_findings_survive | 核验改善档 | 给定三项点名修复其一的修复前后两份文本，当喂核验进程，则结论改善、两条残余诊断按序带规则号与动作措辞随行——诊断只减不增 | 2026-12-21 |
| verify_worsens_when_the_revision_leaves_or_grows_findings | 核验劣化档 | 给定纹丝不动的修复对与修一处添一处的修复对，当喂核验进程，则两者结论都劣化——点名未消或诊断有增都不过 | 2026-12-21 |
| verify_rejects_document_marks_and_malformed_rows_with_the_usage_exit | 核验的行形态问题归用法错 | 给定带标题标记字段、外部区域倒置与档案不在包内三类输入行，当喂核验进程，则各自退出码六十四、标准错误点名缘由 | 2026-12-21 |
| agent_prints_the_packed_definition_verbatim_and_names_its_subcommands | 代理定义的逐字节转储 | 给定代理命令无输入，当跑进程，则退出码零、标准输出与包内定义原文逐字节一致、四步引述的审计与核验子命令加档案号都在场——定义与二进制同版由同包分发成立 | 2026-12-21 |
| fingerprint_prints_a_stable_sixteen_digit_digest | 指纹行稳定且十六位 | 给定连续两次指纹命令，当比对，则退出码零、两次摘要逐位相同、十六位十六进制 | 2026-12-14 |
| test_runs_every_pack_case_and_reports_a_summary_line | 用例运行器逐条加汇总 | 给定当前嵌入包，当跑用例命令，则每条用例一行结果全过、末行汇总的条数与结果行数一致且失败数为零、退出码零（条数不写死，随包内用例增删演化） | 2026-12-14 |
| missing_subcommand_fails_with_the_usage_exit | 缺子命令归用法错 | 给定无参数调用，当喂进程，则退出码六十四、标准错误带用法文本 | 2026-12-14 |
| help_prints_the_usage_and_exits_zero | 帮助出口零退出 | 给定帮助旗标，当喂进程，则标准错误列六个子命令、退出码零 | 2026-12-21 |

### `crates/gloss-plumb/tests/facts.rs`

`L1` 进程内集成测试：入库事实表经嵌入装载链加载，装载成功即映射无环与形状合法；数据面按迁移源对版，字符面钉重算后的允许表与迁移来的判定面。

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| shipped_fact_tables_load_with_the_expected_counts | 入库表随装载链就绪且条数对版 | 给定当前嵌入包与十五张入库事实表，当整链装载并按表原文数成员，则装载成功、兼容汉字 664、异体字 14、异形词 335、简繁并集 3,156、括号对底座两对 | 2026-12-14 |
| shipped_term_tables_walk_without_hitting_a_cycle | 词表与字符表映射链无环 | 给定五张映射类入库表，当逐键沿映射链行走，则任何链不回到走过的键（装载校验的环检查对真数据整体生效） | 2026-12-14 |
| units_symbols_ascend_without_repeats_and_keep_the_case_pairs | 单位符号面升序无重且大小写词头成对在场 | 给定入库符号面五十七符，当查次序、成员与四对大小写词头，则按码点升序无重、兆毫拍皮尧幺泽仄八符都在场、代表单位与词头符号在场 | 2026-12-14 |
| zh_char_face_carries_the_recalculated_forms_and_composes_the_allow_table | 中文允许表按已定立场重算 | 给定中文字符面与中性面，当逐成员查面，则现行标点集全体在场、浪纹线比号单书名号六角括号四种重算形态在场、中性面与两场景标点面互不相交、允许表为标点二十三符加中性十三符 | 2026-12-14 |
| attached_faces_split_by_position_and_scene | 数字附随面按方向与场景分五面 | 给定入库附随面五面，当逐面比对迁移源，则共用与中文专属的前邻面、共用与中文专属的后邻面、数字夹住面各与语言规范数据逐符号一致且五面齐 | 2026-12-14 |
| anchor_and_phonetic_faces_match_the_migrated_judgment_tables | 锚点判定面与音标字符面逐位对版 | 给定锚点面与音标面，当比对迁移源，则虚词面三字、例外词表两条逐字一致；音标面与七段码点区段加判点符号的展开式重建整串一致 | 2026-12-14 |
| bare_terms_registry_keeps_the_word_with_its_reason | 裸词登记面一词一行缘由 | 给定入库登记面，当读映射，则仅登记词一条且缘由与迁移源逐字一致 | 2026-12-14 |
| char_set_fact_tables_reject_empty_duplicate_and_stray_faces | 命名字符面的形状拒绝面 | 给定面与串全缺、符号重复、种类外字段混载、空白串与合法面五类夹具（四张运行底座面取入库表原文），当整链装载，则前四类各交回带文件与字段的类型化错误、合法类装载成功 | 2026-12-14 |

### `crates/gloss-plumb/tests/mechanical_compliance.rs`

`L1` 进程内集成测试：机械产物合规性质（设计 8.3，工作包 5.2）的宿主——弹窗中文两档（纯文本与标记）的机械通道逐条闭环后，终稿上允许表补集与盘古间距两条横切只报规则零诊断；样例取机械面规则自带正例嵌进工具链宿主句池的洁净句子，资格判据与语料生成器同式。落位在测试目标的缘由与逐字符归一性质同款：嵌入包须从测试目标进。

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| mechanical_products_leave_no_complement_or_pangu_findings | 性质·机械产物合规 | 给定弹窗中文纯文本档与中文标记档机械面规则的自带正例嵌进宿主句池的候选（命中只来自登记规则、种植跨度相交、期望文本整条零诊断者为资格），当逐规则扫描至扫描预算内首个合格样本并跑不动点闭环，则收敛样本的终稿上补集与盘古两条横切规则零诊断；资格面与收敛面各锁反空洞下限，预算内到不了资格面的规则按生成器豁免口径跳过，不收敛样本按生产取舍作废不判 | 2026-12-17 |

### `crates/gloss-plumb/tests/normalize_idempotence.rs`

`L1` 进程内集成测试：幂等性质（设计 8.3，工作包 5.2）的宿主——弹窗三份字段档启用面上的规则自带正例，规范化两次等于一次；样本宇宙有限，穷举走完并逐档锁样本下限。

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| normalize_twice_equals_once_on_every_positive_case | 性质·幂等 | 给定弹窗中文纯文本、中文标记与英文纯文本三档启用面内带正例的规则，当逐条正例跑两次规范化，则第二趟终稿与第一趟逐位相同（不收敛退回原文的样本等式平凡成立，实质判据在收敛路径）；每档正例样本数锁下限防空洞 | 2026-12-17 |

### `crates/gloss-plumb/tests/profiles.rs`

`L1` 进程内集成测试：弹窗五档案（批三·工作包 3.5）经嵌入装载链求启用面与
只报面，判据是设计 5.7 的口径——目标语言与作用面相符者默认启用，三段清单
只登记场景取舍；仓库三份随第六与第七批落，本批只有弹窗五份。工作包 3.6 起
加引导覆盖的出货包面：语义通道 80 条——`gloss-plumb` 规则七十一条加自有组九条——引导中英齐全。

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| the_plain_zh_profile_applies_the_scene_trade_offs_and_advises_the_quotes | 中文纯文本档的取舍面 | 给定弹窗中文纯文本档，当读启用面与只报面，则五条停用不在面、引号四条只在只报面、三条试验规则不点名不启用、默认启用者在机械通道、目标声明中文 | 2026-12-15 |
| the_markup_profile_keeps_the_book_title_rule_the_plain_one_drops | 标记档与纯文本档之差 | 给定弹窗中文标记档与纯文本档，当比对两面，则书名条只在标记档面内、剔除该条后两面逐位相同——斜体是标记字段可用的排版手段 | 2026-12-15 |
| the_english_face_excludes_the_chinese_only_rules_and_advises_two_quotes | 英文档的启用面 | 给定弹窗英文纯文本档，当读两面，则中文专属规则不在面、英文目标相符者默认启用、引号两条只报、中文专属引号条不点名——目标语言不符点名即拒绝在真包上成立 | 2026-12-15 |
| the_two_english_popup_profiles_share_one_face | 英文两档共面 | 给定弹窗英文纯文本档与标记档，当比对启用面与只报面，则逐位相同——英文侧取舍尚未分化 | 2026-12-15 |
| the_phonetic_profile_names_exactly_the_phonetic_rule_across_targets | 音标档只认音标面 | 给定弹窗音标档，当读面与声明，则启用面恰为音标字符集一条、只报面空、目标读回空、作用面恰为音标面 | 2026-12-15 |
| every_shipped_profile_is_the_popup_five_plus_three_repo_declarations | 出货档案为弹窗五份加仓库三档 | 给定当前嵌入包，当列档案号，则恰为弹窗五份加仓库散文档档、仓库英文区档与仓库文档档按字典序——没有消费方的档案不入库（最新沿革见批七工作包 7.4：仓库文档档落盘） | 2026-12-20 |
| the_repo_document_profile_carries_the_whole_document_face_report_only | 仓库文档档的整篇面 | 给定仓库文档档，当读两面与声明，则目标中文、文档作用面、机械门槛缺席、只报名单为空，启用面恰为文档作用面的在册规则全集且全为文档体例族——文献面规则随第八批不进档 | 2026-12-20 |
| the_repo_english_profile_carries_the_audit_face_of_the_design_table | 仓库英文区档的审计面 | 给定仓库英文区档，当读两面与声明，则目标英文且机械门槛缺席、映射表来源与两条只划区守卫默认启用、直引号与直角引号只报、材质族归补集承接且合法空白不判、跨行配对不进仓库档（工作包 6.3） | 2026-12-18 |
| the_popup_semantic_face_is_eighty_rules_and_fully_guided | 语义通道恰为八十条且引导齐全 | 给定当前嵌入包与弹窗四个字段档，当求语义通道并集（机械资格两类除外），则恰八十条——`gloss-plumb` 规则七十一条加自有组九条，音标档的试验规则单归音标面——且每条引导中英非空，计划上限与覆盖由出货包锁定（工作包 3.6） | 2026-12-15 |

### `crates/gloss-plumb/tests/rule_cases.rs`

`L1` 进程内集成测试：嵌入包逐条运行全部规则用例，判据与命令行用例子命令同一套运行入口。

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| every_pack_rule_case_passes_and_the_corpus_is_seeded | 全包用例逐条全绿且语料足量 | 给定当前嵌入包，当逐条运行全部规则用例，则零失败、条数过千（单条失败点名判据） | 2026-12-14 |
| field_family_rules_are_seeded_from_the_migration | 字段族规则成规模入库 | 给定字段族四组规则，当查包内规则面，则每组非空且总量不少于迁移规模 | 2026-12-14 |
