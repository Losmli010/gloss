# wordings.rs 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 完整性与一致性双道（方案 §5.3，期三，2026-10-29）

- registry_frame_wording_is_present_for_both_locales /
  registry_covers_every_format_key_with_worded_rows /
  registry_covers_every_language_action_and_classify_definition：三区全覆盖
  锁“变体 × `locale` 键齐备且措辞非空”，缺行即失败。装载入口本身
  `expect` 解析成功，等于把“嵌入数据可解析”前置锁进每个测试。
- registry_keys_match_the_enums_exactly_in_both_directions：双向集合相等
  ——每键反解回枚举变体（多余键、拼写漂移即失败）加键数对账（缺键即失
  失败）。类别名区无枚举可反解，以校验器常量四标识对账。
- registry_carries_identical_key_sets_across_locales：跨 `locale` 键集合
  相等——措辞分语言、键空间不分语言，新增键漏翻一侧当场报。
- 降级道：missing_keys_and_broken_sources_degrade_to_none_with_a_trace 用
  未登记键与非法（TOML）源驱动缺席路径，断言返回空且警告留痕；生产数据
  触发不了这条路径（完整性测试在前），故直接以解析与查键入口驱动。
- 规则名区（降级批注方案 §3.4）：语言动作与分类定义覆盖测试、键与枚举双向
  相等测试、键集中英对齐测试同步扩到规则名区，缺键有痕降级测试补该区
  查键——扩枚举须同步两份表数据的锁点不变。

## 注册表新加区（2026-10-30，语言规范统一阶段四 G4）

- registry_frame_wording_is_present_for_both_locales 扩区：骨架五词之外，
  连接符非空、例句位置两键必须携带 {{joined}} 且能渲染出实值、分类段头
  与分隔符非空、目标语言名两变体非空——新分区同走“结构体字段＋非空断
  言”的完整性双保险，缺区在解析层、空值在断言层各自拦截。

## 规则名册的完整性测试（工作包 3.6，2026-12-15）

- the_rule_name_covers_every_popup_reachable_rule_in_both_locales：把测试常
  量钉住的弹窗可达清单（171 条）经同一键变换（小写、点号转下划线）折算成键
  集，与规则名册逐键双向集合相等、值非空，双 `locale` 各跑一遍。核心库看不
  见规范包，清单以常量钉在测试侧；规范包规则面变化时清单随工作包更新，跨包
  一致性核对随第四批的适配器接入落位。
- 键集中英对齐的既有测试扩到规则名册整表（逐键对齐由文案域门禁
  的注册表检查逐键复核）。

## 完整性测试随分区变化（工作包 4.3，2026-12-16）

- 语言违约一区的双向集合断言随该区删除退役；骨架非空断言扩批注行模板；
  聚合连接符断言随该区删除退役；查键未中留痕测试的动作键换规则名册键。

## 概率表改版的措辞行扩格（2026-12-24）

- `registry_covers_every_format_key_with_worded_rows` 违约级清单收进
  `MissingProbabilities`（`KindNotAllowed` 旧行保留在清单——变体保留，
  键空间不缩）；`registry_keys_match_the_enums_exactly_in_both_directions`
  的格式区键数对账 9 变 10（五个违约级加五个细节级）。新增键漏翻一侧由
  跨 locale 键集合相等测试当场报。
