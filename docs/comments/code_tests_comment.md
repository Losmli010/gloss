# code 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 验收意图（工作包 3.1，2026-12-14）

- `equal_length_inline_code_is_marked_and_stray_ticks_are_not`：等长互配含定界符、
  落单不成区。
- `fenced_blocks_are_marked_and_ticks_inside_do_not_pair`：围栏整段成区，围栏内
  反引号不参与行内配对。
- `only_equal_length_tick_runs_pair`：双串互配，不等长不串。
