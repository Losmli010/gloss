# run 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 验收意图（工作包 3.1，2026-12-14）

- `audit_folds_fixable_hits_into_findings_on_input_coordinates`、
  `audit_marks_advised_hits_as_advisory`、`audit_skips_hits_inside_external_regions`：
  审计面的三类可观察契约——可修命中按原文坐标出发现、点名只报带 advisory 标记、
  外部区域里的命中整条静默。
- `normalize_converges_through_several_rounds_and_delivers_the_final_text`、
  `normalize_reverts_to_the_original_and_reaudits_when_the_budget_exhausts`：闭环
  两态——多轮收敛出终稿、预算耗尽整体作废并对原文重报。
- `normalize_silences_the_identity_replacement`：替换等于原文的命中静默——收敛、
  零发现、终稿不变；恒等候选不产发现、不进裁决，也不破坏停滞检测（原引擎同约，
  评审一轮改定：恒等命中降级只报会把合规文本报成假阳性，与原引擎报告面冲突）。
- `declared_diagnostics_count_is_judged_against_delivered_findings`：用例声明
  expect_diagnostics 时逐条核对建议性发现计数（只报命中、被拦降级、未闭合、
  超限降级），计数不符即失败并点名差异——已落地的修正不算诊断。
- `run_cases_drives_every_case_through_its_own_rule`：用例运行入口逐条驱动
  单规则隔离，期望相符与否决定 pass，失败详情点名期望。
- `normalize_judges_only_when_the_field_exceeds_the_char_budget`：超字数预算的字段
  只判不改。
- `external_regions_follow_edits_and_still_protect_their_content`：外部区域随机械
  修正平移且继续压制区内的命中。
- `run_error_messages_name_the_failed_stage`：运行错误的分类消息点名失败阶段。
