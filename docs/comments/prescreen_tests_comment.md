# prescreen 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关代码时同步更新本文件。
> 测试代码禁止注释（AGENTS.md 的注释纪律节），测试的验收意图与辅助契约记录在此。

## 验收意图（工作包 2.2，2026-12-13）

- `trigger_table_marks_rules_by_first_char_intervals`：三类键面互异的规则上，命中位各规
  则标记、区段外与空文本零标记——表的编入与读出逐位可观察。
- `anywhere_rules_stay_marked_on_every_text`：全域规则在任意文本（含空文本）恒被标记，
  键面规则只认自己的键——恒在场清单与区间表两条承载都压住。
- `overlapping_first_chars_share_one_interval`：共享首字符的规则并入同段并携带双方，独
  立字符各自成段——扫线区段互不相交，成员表是并集。
