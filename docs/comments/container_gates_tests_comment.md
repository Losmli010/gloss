# container_gates 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 验收意图（工作包 3.4 评审修订，2026-12-15）

- `container_mixing_gate_flags_mixed_bodies_and_passes_pure_ones`：两字符阈值上的并见判罚，纯面与单字放行。
- `container_mixing_gate_reads_the_registered_han_face`：扩展甲区字形与外文并见照判（登记区段全三区间，评审一轮的收窄回归面）。
- `han_outside_container_gate_exempts_han_inside_each_container_shape`：弯引号、全角括注、半角括注与直引号四类容器内的汉字豁免，容器外照判——评审一轮点名的“再见再见”与“（道德）”两形态在此锁定。
- `han_outside_container_gate_keeps_unpaired_and_partial_shapes_judged`：未闭合容器不成对、不豁免。
