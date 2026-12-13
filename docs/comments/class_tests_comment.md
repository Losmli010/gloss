# class 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 测试行为速览（BDD）

已统一迁往 docs/tests/gloss-plumb.md（以测试代码为唯一事实源）；本文件只留缘由与形态。

## 验收意图（工作包 2.1，2026-12-13）

- `minimal_sheets_classify_the_sample_glyphs`：八类封闭分类的每类至少一个代表字符（半角字母数字标点、空白含全角空格、汉字含扩展区段、中文标点区段、全角形式区段、其他），分类表不是摆设——八类全可观察。
- `sheets_read_back_the_construction_faces`：弯引号对、括号对与单位表读回一致；单位表按整词精确匹配，前缀不误中。
- `sheets_reject_reversed_and_overlapping_han_ranges`：倒挂区段与重叠区段都拒，错误携带越界区段。
- `sheets_reject_collapsing_and_repeated_pairs`：弯引号与括号对两端相异、括号对不重复，违者各自类型化错误。
- `sheets_reject_empty_and_unsorted_unit_tables`：空符号与乱序表拒，重复符号同判（升序无重），消息点名升序要求。

## 层与形态

第一层（L1）纯逻辑：构造器校验与字符分类不碰输入输出。事实表最小样例是测试的公共夹具，正式装载接入后夹具换成装载产物。
