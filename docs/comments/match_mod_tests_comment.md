# match_mod 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md 的注释纪律节），测试的验收意图与辅助契约记录在此。

## 验收意图（工作包 2.2，2026-12-13）

- `target_language_parse_reads_the_two_codes_and_rejects_the_rest`：目标语言封闭集的解析
  面，表外码拒收且消息可读——解析是唯一入口。
- `admission_follows_targets_and_scope`：门的收录表逐格成立，三种作用面与其入口逐对相
  符，零目标语言的规则拒收——门是两道隔离的执行点，表错了隔离就空转。
- `run_collects_hits_in_rule_order_with_payloads`：命中按规则次序分组、组内按位升序、载
  荷逐类读回——运行产物确定有序，可复现性质的地基。
- `gated_out_rules_contribute_nothing_even_when_their_body_matches`：正文可命中的规则被
  门滤掉后零产出——门滤的是规则而不是命中，滤完就没了。
- `haystack_converts_byte_and_char_indices_both_ways`：字节与字符双向换算在多字节文本上
  互逆，越界回折到总长——正则族匹配器的一切跨度换算都经这条路，错了就是坐标漂移。

## 性质（mod prop）

- `rules_outside_the_entry_language_never_produce_hits`（性质“目标语言隔离”）：任意目标
  语言、作用面与文字段正文的规则集，任意入口运行，每条命中的所属规则必被门收录。生成
  器刻意让键面与文本同字母表，保证“能命中”与“被门滤”两种情形都高频出现——性质若退化
  成恒空断言就失去牙口。
- `document_and_refs_scope_rules_never_produce_hits_on_field_entries`（性质“文档入口隔离”）：文档与文献作用面的规则集在字段入口下产出恒为空。批七的文档匹配器接入后，同
  一扇门就是这条性质继续成立的依据。
- `prescreen_selection_never_drops_a_hit`（性质“预筛等价”）：预筛后运行与全量逐规则运行
  的命中集合逐位相同——预筛是可靠上界而非近似，这条是“写窄即红”的运行面证据；首字符
  集自身的可靠性另由 firstset 的性质锁定。
