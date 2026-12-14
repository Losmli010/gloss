# complement 决策记录

> 按符号锚定（不写行号，防漂移）。改到相关代码时同步更新本文件。
> 本文件随仓库跟踪（docs/comments/ 入库），改名与合并用 git mv 保留历史；文件内不留指向本文件的指针。

## 决策与形态（工作包 3.4，2026-12-15）

- 补集匹配器是新匹配种类（`kind = "complement"`），两种形态：场景允许表补集（数据段不带 `match.face`）与单一字符面补集（带 `match.face`，指向恰一面的 char_sets 事实表）。恰一由面域的缺席与在场判，形状核验在 rule_shape。
- 场景允许表在装载期自约定面名合成：中文取 zh_chars.punct 与 shared_math.math，英文取 en_chars.punct 与 shared_math.math；附随面取 digit_attached 三族（中文补场景专属面，英文只取共用面）。面名是约定面，缺席即悬空面类型化错误——不引入第二份配置通道。
- 破折号省略号家族（—–…）与逐位重复的短横点号是判定机制，由本件自持常量（现行判据的 is_dash_or_ellipsis 语义）；gloss 侧同源面住 langspec，plumb 不依赖核心库，两处互指由记录承载。
- 字母数字与空白天然在判定面外（`char::is_alphanumeric` 含汉字——现行判据的收集口径）。
- 入口语言经匹配上下文携带（MatchCtx 新增 lang 字段，hits 从 Entry 取），场景补集按语言取面；单一面模式不读语言。
- 触发表全域（FirstSet::any）：补集没有可枚举首字符集，预筛恒在场，宁多触发不可漏判。
