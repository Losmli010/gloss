# engine_document 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 验收意图（工作包 7.1，2026-12-20）

- `document_audit_runs_inline_rules_over_the_whole_text`：整篇审计确实路由行内规则，发现坐标落在整篇文本上——整篇入口不是空壳。
- `document_audit_rejects_unvalidated_regions_with_a_document_error`：旁路校验面（extend_external）塞入的越界区域在整篇审计被类型化拒绝——扫描入口的校验不是死代码，消息可读。
- `structured_input_validates_heading_marks_and_plain_carries_none`：标记五组非法形态（倒序、零级、越界、乱序、重叠）各交点名版式错误，合法组原样读回，无标记输入空态——输入面校验与错误消息在此锁定。
