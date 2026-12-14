# case_run 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 验收意图（工作包 3.1，2026-12-14）

- `audit_folds_fixable_hits_into_findings_on_input_coordinates`、
  `audit_marks_advised_hits_as_advisory`、`audit_skips_hits_inside_external_regions`：
  审计面的三类可观察契约——可修命中按原文坐标出发现、点名只报带 advisory 标记、
  外部区域里的命中整条静默。
- `normalize_converges_through_several_rounds_and_delivers_the_final_text`、
  `normalize_reverts_to_the_original_and_reaudits_when_the_budget_exhausts`、
  `normalize_marks_stalled_when_the_replacement_equals_the_original`、
  `normalize_degrades_the_identity_replacement_to_findings_only`：闭环四态——多轮
  收敛出终稿、预算耗尽整体作废并对原文重报、替换等于原文即停滞、恒等替换降级只报。
- `normalize_judges_only_when_the_field_exceeds_the_char_budget`：超字数预算的字段
  只判不改。
- `external_regions_follow_edits_and_still_protect_their_content`：外部区域随机械
  修正平移且继续压制区内的命中。
- `run_error_messages_name_the_failed_stage`：运行错误的分类消息点名失败阶段。
