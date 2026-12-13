# pattern 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md 的注释纪律节），测试的验收意图与辅助契约记录在此。

## 验收意图（工作包 2.2，2026-12-13）

- `pattern_compiles_linear_syntax_and_refuses_lookaround_and_backreference`：环视与反向
  引用按类拒绝、空串与语法错误各归各类——“写进环视或反向引用的规则装不进包”在构造期
  成立，错误类别可读。
- `pattern_with_before_predicate_hits_the_overlapping_tail`：重叠命中的续扫细节。无谓词
  时头部候选胜出作对照，带谓词时头部被否决、光标交给起点后一位、末段命中照常报出——
  按终点续扫的旧错法在这条测试上是红的。
- `sheet_predicates_gate_candidates_by_neighbor_glyphs`：字符面谓词在扫描环内生效，被否
  决的候选走同一条续扫规则——谓词评价与循环推进的接线可观察。
- `empty_matches_are_rejected_only_when_consecutive`：空匹配三条边：首个照常报、紧接不接
  受、非空隔开后重获接受。可空模式选不与文本字符相交者，保证空匹配链与非空命中两条路
  各自可观察。
- `named_guard_vetoes_candidates_from_the_registry`：拒绝型守卫压掉全部候选、未登记的守
  卫名构造即拒、放行型守卫全数放行——守卫接线在构造期校验、在运行期生效，两头都压住。
- `captures_read_back_named_groups_of_each_hit`：两处命中的捕获映射逐位对上——模板填充
  的取值来源就在这里，错位即产出错字。
