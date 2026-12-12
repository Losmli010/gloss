# plumb_text 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

记录名带语义家族前缀（plumb_text）：与核心库语言门的文本模块撞名，登记在命名映射表。

## 测试行为速览（BDD）

已统一迁往 docs/tests/gloss-plumb.md（以测试代码为唯一事实源）；本文件只留缘由与形态。

## 验收意图（工作包 1.2，2026-12-13）

- `view_is_a_char_vector_of_the_input`：视图是输入的字符向量，多字节输入逐位保留，空输入合法。
- `slice_equals_the_original_interval`：按区间切片与原区间逐位相同——含贴边、空区间与全域切片。
- `slice_beyond_length_returns_none`：越界切片交回空，不截断不猜测。
- `byte_offset_covers_every_boundary_position`：字符下标到字节偏移覆盖全部边界位置（含总长端点），越界交回空；多字节字符的偏移逐位对上。
- `char_index_requires_a_char_boundary`：字节到字符只认字符边界，中位字节交回空。
- `ascii_and_empty_inputs_map_one_to_one`：纯（ASCII）与空输入两向换算一一对应。

## 性质（mod prop）

- `coordinates_round_trip`（性质“坐标往返”）：任意文本上，字符下标到字节的换算与字节到字符的换算互逆——正向逐边界位置往返，反向沿字符走一遍字节并逐位往返，末位落在总长。生成器是有意偏置的混合文本（小写字母、（CJK）汉字、任意字符），保证多字节边界持续在场；样例数走统一变量（缺省 256，夜间扩样）。
