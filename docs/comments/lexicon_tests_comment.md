# lexicon 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md 的注释纪律节），测试的验收意图与辅助契约记录在此。

## 验收意图（工作包 2.2，2026-12-13）

- `char_table_hits_every_registered_char_once_per_position`：登记字符逐位命中、键面排序
  读回、未登记字符不命中——字符表的全部行为就是这一张查表。
- `char_table_rejects_empty_and_duplicated_key_faces`：空表与重复键各自报错——重复键的
  双报或吞并都不该静默发生。
- `terms_hit_the_longest_key_at_each_position`：互为前缀的词表上同位命中最长键、键面按长
  度降序加字典序读回、索引随命中交出——长键优先的交替式语义在此钉死，平局方向确定。
- `terms_reject_empty_and_duplicated_key_faces`：空键、空表、重复键各自的类型化错误——
  数据缺陷报出来，不让匹配层消化。
- `text_literal_hits_each_occurrence_exactly`：多处命中逐处交出等长跨度、残缺形态不命中
  ——滑窗比对的边界（长度不足）不误报。
- `text_literal_rejects_the_empty_segment`：空段拒收且消息可读。
