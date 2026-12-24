# schema.rs 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 软约束测试的形态（契约校验步骤 3 评审，2026-10-11）

- `task_soft_rules_fall_back_field_by_field` 三段分别钉：structured 整体
  缺失/非对象回落空变体而 note 保留（硬约束只在 note）、变体内字段类型错当
  缺省且 null 等同缺省、kind 决定变体（清单外的疏证键——词卡键出现在句译
  任务——就地忽略）。
- 语义依据见 schema.rs_comment.md（校验分级）与 docs/tests/bdd.md 对应行
  （测试名称与场景的一览面）。

## format_detail 矩阵（期三，2026-10-29）

- format_detail_maps_fence_truncation_and_non_object_shapes：围栏（含前后
  空白与围栏内原文不随行的红线断言）、合法非对象（标量、数组、`null`）、
  输入耗尽判截断、首字节语法错不判截断，四形态各归其键。
- format_detail_maps_missing_note_shapes_to_key_or_string_details：缺键与
  非字符串或空白分落两细节，不可解析原文无细节（校验器先于细节，细节函数
  自身防御）。
- format_detail_returns_none_for_undetailed_violations_and_legal_input：
  无细节违约与契约合法输入恒无细节——合法输入返回无细节是矩阵的收尾格。
- classify_category_names_match_the_validator_exactly：类别常量逐个过
  `validate_classify`，类别段渲染与校验器共用同一集合（一致性测试的
  分类一份）。

## 性质测试（mod prop，轻量形式化方法方案 P2，2026-12-04）

- 三组性质内联在本文件的 `mod prop`（第一层（L1）单元测试）：解析器全函数性、任务与
  分类 `Ok` 分支的形态一致性（不变量 INV-8 的解析器半边）。样例数与定标同传输分包：
  环境变量 `PROPTEST_CASES` 统一 256，夜间扩样走配方参数。
- `parsers_never_panic_on_arbitrary_strings`：对任意回复串把三个入口全走一遍——
  `validate_task`（五个 `kind` 各一遍）、`validate_classify`、`format_detail`（四类违约
  各一遍）；不 panic 即通过。生成器是分层组合：`serde_json` 构造的合法任务对象（注、
  疏证、例句全是任意串，序列化转义保证合法（JSON）形态真实可达）、围栏包裹变体、
  按字符位截断变体、分类对象（四个模板类别与任意类别混采）与裸任意串——样本直达
  深路径（`Ok`/截断/非对象/围栏）而不靠运气。
- `task_ok_note_is_nonblank_and_structured_shape_matches_the_kind`：`Ok` 判定的三条
  形态保证——注去空白后非空（硬约束）、结构化载荷变体与 `kind` 的三对应（词卡、代码、
  平铺）、注与回复对象 `note` 字段逐字一致（测试侧独立解析回读，不摸实现内部）。
- `classify_ok_choice_carries_a_template_category_with_its_kind`：`Ok` 判定的类别必属
  模板固定集，且映射与校验器一致（`Fallback` 落通用任务）；映射期望值在测试侧独立
  写出，与实现同源错会被期望值表拦住。
- 误报面不做统计断言：本模块不产假阳性率的随机主张，敏感闸门的反面固定语料在
  guard.rs 的性质组里（见 guard_tests_comment.md）。

## 评审整改（PR #390 findings，2026-12-04）

- 判据收紧：`parsers_never_panic_on_arbitrary_strings` 里 `format_detail` 的断言原为
  “结果属于五个细节变体”——`FormatDetail` 本身只有五个变体，该断言是编译期恒真式，
  抓不住跨违约错派。现按违约类别收紧：`EmptyReply` 与 `KindNotAllowed` 恒 `None`；
  `NotJson` 只许 `None | Fenced | NotAnObject | Truncated`；`MissingNote` 只许
  `None | NoteKeyMissing | NoteNotString`——任何跨类错派当场变红。
- 生成器补强：`note_parts()` 增加可选 `code_language` 字段（代码讲解契约的第三个
  软约束字段进入采样面）；`classify_ok_choice_carries_a_template_category_with_its_kind`
  的生成器从专用分类串换成 `replies()` 全谱（`Ok` 分支经其中的分类对象族仍然高频
  命中，`Err` 侧则多了任务对象与任意串的组合）。
- 判据元验证（方案 §4.6 解析器侧注入，本地做、不提交）：把 `validate_task` 的注
  非空过滤（`!note.trim().is_empty()`）临时删掉（放宽硬约束），实跑
  `cargo test -p gloss-core --lib task_ok_note_is_nonblank`：
  `task_ok_note_is_nonblank_and_structured_shape_matches_the_kind` 当场变红，最小
  反例 `raw = "{\"note\":\"\"}"`；还原后全绿。`Ok` 分支的注非空判据有失败机制。

## 概率表契约改版的测试换代（2026-12-24）

- 归一化行为九例（`normalized_input_keeps_distribution_and_decision` 幂等、
  `percent_scale_input_normalizes_to_unit_sum` 百分比、
  `negative_values_clamp_to_zero_before_normalizing` 钳零、
  `partial_coverage_normalizes_over_the_named_categories` 部分覆盖、
  `exact_ties_take_the_earlier_template_category` 两分并列、
  `a_four_way_tie_lands_on_the_first_template_category` 四方全并列、
  `off_table_keys_and_non_numeric_values_are_skipped` 表外与非数值、
  `classify_violation_matrix_covers_empty_not_json_and_probabilities` 例外、
  `probabilities_accessors_distinguish_named_unnamed_and_decided` 访问器）：
  精确比较用二进制可精确表示的输入（`3/1` 除 4、整数除 100）钉末位无漂移；
  幂等例以首遍分布的 Rust 调试渲染回灌第二遍，容差只放在末位误差（1e-12）。
- `classify_violation_matrix_covers_empty_not_json_and_probabilities`：违约
  集换账——`MissingProbabilities` 收编缺失、非对象、无在册键、未知键、
  `ImageExplain`/`General` 键、全非数值、全非正与旧形状 `kind` 对象；
  `KindNotAllowed` 断言随行退役（变体保留但不再产出）；评审整改（2026-12-24，PR #447 首轮评审 F1）补溢出格——两条近 `f64` 上界的值累加溢出为无穷时总和判非有限正数，落 `MissingProbabilities` 进修复轮，不再产出全零分布。
- 性质组更新：`classify_payloads` 生成器改产概率表对象（在册键随机子集配
  任意整数权重、可选表外噪声键），`legacy_kind_payloads` 保旧形状样本可
  达；`classify_ok_choice_is_normalized_and_argmax_decides` 断言分布非空、
  按模板序、有限且落在单位区间、和为一（1e-9 末位容差），argmax 类别映射
  判定任务且置信度等于最大项；`format_detail` 断言把 `MissingProbabilities`
  恒 `None` 收进收紧矩阵。
- 判罚元验证口径不变：违约集断言保持“枚举穷举”式（回归时逐条红）。
