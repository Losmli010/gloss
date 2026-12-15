# pairing 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 测试行为速览（BDD）

已统一迁往 docs/tests/gloss-plumb.md（以测试代码为唯一事实源）；本文件只留缘由与形态。

## 验收意图（工作包 2.1，2026-12-13）

- `straight_quotes_pair_by_alternation_and_report_unclosed`：无方向家族（直引号三兄弟）按交替配对；一枚落单报失衡，闭多于开与开多于闭同判。
- `curly_quotes_pair_by_direction_and_flip_when_the_convention_reverses`：方向栈正常配对；全文以闭引号开头（整段反向）改按位置交替；同家族嵌套出内层外层两对。
- `multi_paragraph_quotes_leave_line_initial_opens_unreported`：GB/T 15834 4.8.3.5 的多段引文（每段开头仅前引号、末段收后引号）不误报失衡；段首开了后面忘了闭仍报。
- `paired_balance_carries_no_unclosed_positions`（2026-12-15，工作包 3.7）：余额配对与未闭合位的不变量——每段起头的前引号是正当形态，余额判定为配对时未闭合位必须为空；工作包 3.7 的语料差分抓到多段引文的行首前引号被报成失衡（Paired 带未闭合位，引擎按位出报），回归测试钉住配对即无位。
- `multi_paragraph_quotes_leave_line_initial_opens_unreported` 的断言随上条细化：多段引文最后一段的完整配对仍要解出（配对数为一），豁免不吞配对。
- `english_adjacent_and_skipped_positions_stay_off_the_stack`：词内撇号（It's 一类）跳栈不误报；跳过跨度（代码片段）内的落单引号不与正文配平。
- `brackets_pair_by_direction_when_english_adjacency_is_off`：英文邻接关闭后紧贴英文的配平括注不误报、真失衡照报、孤儿闭括号报失衡、同形嵌套配平。

## 层与形态

第一层（L1）纯逻辑：栈语义与方向判定不碰输入输出。夹具文本取自参考实现规则的用例形态（直引号三兄弟、多段引文、网址括注），不是语料正文。
