# span 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 测试行为速览（BDD）

已统一迁往 docs/tests/gloss-plumb.md（以测试代码为唯一事实源）；本文件只留缘由与形态。

## 验收意图（工作包 1.2，2026-12-13）

- `validated_constructor_accepts_half_open_and_empty_spans`：合法构造的两端读回、长度与空态判定——校验构造器不是摆设，空区间按“只用于定位”合法通过。
- `validated_constructor_rejects_reversed_ends`：起点在终点之后被拒，错误携带两端且消息可读（ humans 读坐标）。
- `containment_requires_full_coverage_including_endpoints`：包含含端点——区域含自身、内部区间、贴边区间与空区间都在内，越出一端即不算。
- `position_membership_is_half_open`：单点归属也是半开，终点边界不在内，空区间不覆盖任何位置。
- `intersection_requires_strict_overlap`：严格重叠才算相交，首尾相接不算——这是调度层“相邻编辑合法”的根基，钉死在区间代数里而不是求解层。
- `empty_interval_intersects_nothing`：空区间与任何区间（含自己）都不相交。
- `order_sorts_by_start_then_end`：全序按起点再终点；顺带钉住极大坐标（全宇长）下长度不溢出。

## 性质（mod prop）

- `intersection_is_symmetric`（性质“相交对称”）：任意区间对的相交判定对操作数对称。生成器是四个有界标量折成两个区间（起点加长度，零长度合法），覆盖相离、相接、包含、重叠与双空全形态；规模有界即可穷尽形态空间，样例数走统一变量（缺省 256，夜间扩样）。
