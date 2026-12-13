# raw 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 本文件随仓库跟踪（docs/comments/ 入库），改名与合并用 git mv 保留历史；文件内不留指向本文件的指针。

## 测试行为速览（BDD）

已统一迁往 docs/tests/gloss-plumb.md（以测试代码为唯一事实源）；本文件只留缘由与形态。

## 验收意图（工作包 2.3，2026-12-13）

- `raw_pack_accepts_the_three_kinds_and_sorts_the_manifest`：三类落点全收，清单按路径字典序——指纹与装载的次序前提在此登记。
- `raw_pack_rejects_paths_outside_the_three_kinds`：落点形状负样本全拒，标准登记表不入嵌入面在这道文法上显形。
- `raw_pack_enforces_the_file_budget_before_any_parsing` 与 `raw_pack_enforces_the_total_budget_across_files`：两道预算各一条负样本，超界拒绝发生在解析之前，错误带文件。
