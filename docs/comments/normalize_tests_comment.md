# normalize 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 验收意图（工作包 3.1，2026-12-14）

- `strip_leading_zero_keeps_one_zero`：去前导零保留单个零，空串归零。
- `halfwidth_maps_only_the_ascii_fullwidth_block`：全角转半角只动 U+FF01..FF5E
  的 ASCII 全角变体，区段外（罗马数字、圈号、记号）原样保留。
- `chinese_numeral_reads_the_meteorological_range_and_rejects_the_rest`：汉字数字
  产出取计量读法规范形——十位段单独作“十五”、组合位十几段补“一”（一百一十五，
  不是一百十五；一千零一十五同理），超界与非数字字面原样返回。
- `arabic_from_chinese_reads_regular_forms_and_returns_the_rest`：解析侧收计量
  读法与“两”，形态异常原样返回，编号用字与大写不收。
- `commas_fold_with_their_gaps_into_dunhao`：逗号连同其后空格折成顿号。
