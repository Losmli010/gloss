# range 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 测试行为速览（BDD）

已统一迁往 docs/tests/gloss-plumb.md（以测试代码为唯一事实源）；本文件只留缘由与形态。

## 验收意图（工作包 2.1，2026-12-13）

- `numeric_ranges_are_the_default_classification`：缺省分类与四枚连接号全形态（全角一字线、半一字线、一字线、半角连字符）都收；一字线形单列。
- `figure_and_ordinal_and_time_forms_leave_the_range_face`：图表编号前缀认领（含“表3-1-2”的尾部连日期形态不误判）；序次编号双侧夹住；时刻范围子串（冒号两侧数字）从钟点里认出。
- `standard_numbers_and_percent_ranges_are_set_apart`：标准编号看前缀代号（斜杠 T 加空白加数字）；百分号自带归百分号范围、隔空格的百分号仍归数值范围。
- `year_and_date_forms_take_the_em_dash_jurisdiction`：四位年份对、补年月、完整日期、年月日单位后随（含“5月1-7日”的子串形态）各归各位。
- `month_day_needs_a_preposition_anchor_and_a_context_tail`：日期介词加语境词尾才认月日；量词、无介词、带小数三道反例全不进月日面。
- `range_scanning_skips_numbers_glued_to_digits_or_dots`：冒号钟点中段、点号夹住的数、重叠连号链都不另起记号（扫描从记号终点续走，起点被数字或点号占住的不认）。

## 性质（mod prop）

- `range_tokens_stay_ordered_disjoint_and_in_bounds`：任意偏置文本上记号升序、互不相交、不越界，左右两数都落在记号跨度内——匹配层按记号直接取模板的前提。
