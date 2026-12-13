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

### `crates/gloss-plumb/src/scan/class.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| minimal_sheets_classify_the_sample_glyphs | 八类封闭分类的每类可观察 | 给定事实表最小样例与八类各至少一个代表字符（半角字母数字标点、空白含全角空格、汉字含扩展区段、中文标点区段、全角形式区段、其他），当逐字符归类，则类与预期一致 | 2026-12-13 |
| sheets_read_back_the_construction_faces | 事实表四样读回一致 | 给定带弯引号对、两对括号与两枚单位符号的事实表，当读弯引号、括号对与单位查寻，则与构造逐位一致，整词精确匹配前缀不误中 | 2026-12-13 |
| sheets_reject_reversed_and_overlapping_han_ranges | 汉字区段的拒收面 | 给定倒挂区段与相邻重叠区段，当构造，则交回类型化错误且倒挂者携带两端码位 | 2026-12-13 |
| sheets_reject_collapsing_and_repeated_pairs | 引号与括号对的拒收面 | 给定两端相同的弯引号对、两端相同的括号对与重复括号对，当构造，则三类各自交回类型化错误 | 2026-12-13 |
| sheets_reject_empty_and_unsorted_unit_tables | 单位表的拒收面 | 给定空符号、乱序表与重复符号，当构造，则交回类型化错误且消息点名升序要求 | 2026-12-13 |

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
| latin_output_stays_ordered_disjoint_and_in_bounds | 性质·区域良构的片段窄缝面 | 给定任意偏置混合文本（词元级字母数字汉字全半角标点引号连接号与网址路径单位词元），当扫描片段与窄缝，则各自升序互不相交不越界 | 2026-12-13 |

### `crates/gloss-plumb/src/scan/mod.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| region_map_validates_per_kind_order_and_disjointness | 区域表的逐种类校验 | 给定乱序、重叠、首尾相接与空表，当构造，则乱序与重叠各交回点名种类与两条越界跨度的类型化错误，相接与空表通过 | 2026-12-13 |
| region_map_rejects_duplicate_kinds_instead_of_silently_keeping_one | 重复种类的拒收面 | 给定同一种类出现两条的条目集，当构造，则交回点名种类的类型化错误且消息可读——读侧只认首条，重复即静默吞并 | 2026-12-13 |
| region_map_reads_back_tables_by_kind | 区域表的按种类读回 | 给定两类各一跨度与一类缺席的表，当按种类读，则在册者读回一致、缺席者回空、种类清单与构造次序一致 | 2026-12-13 |
| structure_merges_scanned_and_external_regions_by_kind | 装配是并表不是改判 | 给定混排文本（缩写词、图表编号、网址），当装配，则各类区域各进各自种类、联合面收全部片段、外部区域缺席为空表 | 2026-12-13 |
| structure_carries_external_regions_and_rejects_bad_ones | 外部区域的携带与拒收 | 给定良构外部区域与越界、互相重叠的外部区域，当装配，则良构者原样进表，越界与重叠各交回类型化错误 | 2026-12-13 |
| quote_and_bracket_pairs_enter_their_kinds_merged_outermost_first | 配对区域的覆盖并集装配 | 给定嵌套引号加括注的文本，当装配，则嵌套引号并成外层覆盖、括号对独立成类 | 2026-12-13 |
| bracket_pairs_enter_regions_with_english_adjacency_off | 括号装配的英文邻接缺省 | 给定前括号两侧皆字母的文本（紧贴英文的合法括注），当装配，则括号对照常进表——装配入口括号路径英文邻接关，引号路径仍开 | 2026-12-13 |
| structure_reads_range_tokens_alongside_the_region_table | 记号清单与区域表同源 | 给定含数值范围的文本，当装配，则范围清单携带分类且跨度与区域表内的范围种类逐位一致 | 2026-12-13 |
| structure_errors_are_typed_and_readable | 装配错误的类型化面 | 给定越界、种类重叠与覆盖越界三类错误，当读消息，则各自点名关键证据且可读 | 2026-12-13 |
| regions_are_well_formed_for_every_kind_on_arbitrary_text | 性质·区域良构扩到全部区域种类 | 给定任意偏置混合文本（词元级字母数字汉字全半角标点四类引号括号连接号冒号百分号空白与网址单位标准号词元）加任意良构外部区域，当装配，则恒成功且每一种类升序互不相交不越界、两次装配逐位相同 | 2026-12-13 |

### `crates/gloss-plumb/src/scan/pairing.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| straight_quotes_pair_by_alternation_and_report_unclosed | 无方向家族的交替配平 | 给定一枚落单、闭多于开与恰成一对的直引号文本，当配平，则落单与闭多于开报失衡、成对者交出一对 | 2026-12-13 |
| curly_quotes_pair_by_direction_and_flip_when_the_convention_reverses | 方向栈与全篇约定翻转 | 给定正常配对、整段反向与同家族嵌套三段文本，当配平，则按字符方向配对、首闭翻转成交替、嵌套出内外两对 | 2026-12-13 |
| multi_paragraph_quotes_leave_line_initial_opens_unreported | 多段引文的行首判据 | 给定每段开头仅前引号末段收后引号的合法形态与段首开了后面忘了闭的残缺形态，当配平，则前者放行、后者报失衡 | 2026-12-13 |
| english_adjacent_and_skipped_positions_stay_off_the_stack | 英文邻接与跳过跨度 | 给定词内撇号文本与代码片段内的落单引号，当配平，则两者都不进栈、不误报失衡 | 2026-12-13 |
| brackets_pair_by_direction_when_english_adjacency_is_off | 括号家族的方向栈 | 给定紧贴英文的配平括注、真失衡、孤儿闭括号与同形嵌套四段文本，当配平（英文邻接关），则配平者交出对、失衡者报失衡、嵌套出内外两对 | 2026-12-13 |

### `crates/gloss-plumb/src/scan/range.rs`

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
