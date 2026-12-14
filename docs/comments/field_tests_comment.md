# field 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 验收意图（工作包 3.1，2026-12-14）

- `plain_fields_carry_the_chars_and_no_regions`：纯文本字段带字符、无区域。
- `opaque_regions_read_back_half_open`：不透明区半开区间读回，乱序输入保持原序。
- `empty_opaque_regions_are_legal_position_marks`：零宽不透明区是合法的位置标记。
- `reversed_opaque_regions_are_rejected_with_both_ends`：倒序不透明区拒绝并报两端。
- `opaque_regions_beyond_the_field_are_rejected_with_the_length`：越界不透明区拒绝
  并报字段长度。
- 代码片段用例的验收意图随检出逻辑迁往 scan/code（见 code 记录的测试章）：
  用例装配面回归纯文本后，片段不再是这里的掩蔽契约。
