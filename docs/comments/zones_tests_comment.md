# zones 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 验收意图（工作包 3.4，2026-12-15）

- `single_letter_zones_claim_lonely_letter_tokens_not_subscripted_ones`：孤立单字母与字母数字连串（1920x1080、x2y3）整串入区；下脚点后单字母、两字母段、纯中文不入。
- `measure_marks_claim_digit_adjacent_primes_only`：前邻数字的′″单字入区，汉字后随与孤立撇号不入。
- `bare_term_zones_claim_registered_tokens_exactly`：在册整词入区；带后缀词形与未登记词形不入。
