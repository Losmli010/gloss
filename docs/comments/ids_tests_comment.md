# ids 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 测试行为速览（BDD）

已统一迁往 docs/tests/gloss-plumb.md（以测试代码为唯一事实源）；本文件只留缘由与形态。

## 验收意图（工作包 1.2，2026-12-13）

- `rule_id_accepts_canonical_forms`：六个迁移组加自有组的代表性规则号逐字通过并原样读回——迁移来源的规则号在本文法下零换算。
- `rule_id_rejects_groups_outside_the_closed_set`：未知组、小写组与越号组被拒；头段无连字符视作未知组。
- `rule_id_requires_three_digits_after_the_group`：序号位数与数字性逐项拒收。
- `rule_id_requires_three_dot_segments`：段数两与四按段数报错，空串按空报错。
- `rule_id_word_segments_must_start_and_end_alphanumeric`：小段文法的负样本逐个拒收（连字首尾、双连字、大写、空段），数字收下——含迁移语料里实际存在的带数字短名。
- `rule_ids_order_lexicographically`：全序是规范串字典序，组号语义序不参与。
- `profile_id_accepts_the_sample_forms`：出厂档案样本（弹窗、仓库档）逐字通过。
- `profile_id_rejects_malformed_shapes`：空串、大写与下划线起头、连字符、非（ASCII）字拒收，字母起头后接数字合法。
