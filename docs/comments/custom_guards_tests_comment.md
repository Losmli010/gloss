# custom_guards 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 验收意图（工作包 3.4，2026-12-15；评审一轮修订）

- `guards_read_the_registered_han_face_beyond_the_basic_block`：扩展甲区与兼容区字形上的锚点、盘古、行无汉字判定按登记区段成立（收窄回归面）。
- `pangu_gate_judges_plain_adjacency_and_exempts_the_decided_faces`：版本3、汉字前邻照判；日期时刻、序次引导、量级概数放行。
- `pangu_gate_splits_registered_terms_from_unregistered_letter_runs`：登记词两端相邻归盘古；未登记两字母段否决；孤立单字母判罚。
- `gloss_anchor_gate_flags_dangling_function_and_single_han_anchors`：悬空、虚词、单字三判据判罚；双字锚定、例外词表、纯中文括注放行，判据次序与仓库判定模块一致。
- `gloss_coherence_gate_flags_phrase_like_and_overlong_glosses`：虚词短语与超长从句出候选；短术语与混语面不出。
- `line_han_free_gate_silences_lines_carrying_han`：汉字行沉默，换行隔离两行。
