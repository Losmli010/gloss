# weight 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 测试行为速览（BDD）

已统一迁往 docs/tests/gloss-plumb.md（以测试代码为唯一事实源）；本文件只留缘由与形态。

## 验收意图（工作包 1.2，2026-12-13）

- `severity_and_authority_point_tables_match_the_spec`：两档计分表逐档钉住——表挪一格即红。
- `weight_formula_reproduces_the_reference_example`：公式对参考例（一百、九十八、九十、零偏置）得出八千八百二十——公式实现与规范口径逐位一致。
- `weight_floor_is_five_hundred`：极小组合与置信度为零加极小因子的组合都回到五千下限。
- `bias_shifts_the_weight_in_basis_points`：偏置按万分比生效——零、减五百、加一千三档各得对应权重。
- `confidence_is_a_percentage_range`：零、九十七、一百合法，一百零一被拒且消息可读。
- `bias_must_keep_the_basis_point_factor_positive`：负一万与三十二位下限被拒（因子归零即无意义），极大合法偏置照常收下。
- `sort_key_orders_weight_desc_then_position_then_ids`：五键排序全序逐位断言——权重降序、起点终点、规则号字典序、方案号升序，末键钉住五千下限键沉底。
