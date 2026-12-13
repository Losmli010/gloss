# named 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关代码时同步更新本文件。
> 测试代码禁止注释（AGENTS.md 的注释纪律节），测试的验收意图与辅助契约记录在此。

## 验收意图（工作包 2.2，2026-12-13）

- `guard_id_accepts_word_segments_and_rejects_the_rest`：连字小段守卫名原样读回，六类负
  样本（空串、大写起头、下划线、双连字、尾连字、首连字）按类交回类型化错误——名字文
  法与规则号段文法同源，判据独立实现但形态一致。
- `guard_registry_resolves_names_and_rejects_duplicates`：在册名交回函数、缺席名交回
  空、重复名构造即拒且消息可读——名册的唯一性由构造成立，不在读取侧兜底。
- `guard_registry_defaults_to_empty_and_stays_inert`：缺省与显式空构造都是空名册、解析恒
  为空——机制先立可测，名册内容随迁入批登记；空名册不是错误态。
