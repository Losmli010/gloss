# fingerprint 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 本文件随仓库跟踪（docs/comments/ 入库），改名与合并用 git mv 保留历史；文件内不留指向本文件的指针。

## 测试行为速览（BDD）

已统一迁往 docs/tests/gloss-plumb.md（以测试代码为唯一事实源）；本文件只留缘由与形态。

## 验收意图（工作包 2.3，2026-12-13）

- `fingerprint_is_stable_for_the_same_input` 与 `fingerprint_moves_with_content_path_and_order`：同输入同指纹，内容、路径与文件次序的变化分别推得动指纹——次序不敏感由字典序折入兑现。
- `empty_pack_digests_to_the_format_marker_alone` 与 `path_content_boundary_resists_concatenation`：空包指纹是形态标记的哈希而非零；分隔字节挡住路径与内容的拼接撞流。
