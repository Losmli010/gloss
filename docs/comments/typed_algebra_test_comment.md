# typed_algebra_test 验收意图

> 测试的验收意图与辅助契约；测试名即行为规格，登记于 docs/tests/。改到对应测试时同步更新本文件。
> 本文件随仓库跟踪（docs/comments/ 入库），改名与合并用 git mv 保留历史；文件内不留指向本文件的指针。

## 放行侧

- `test_call_inside_the_registered_decode_function_is_allowed`：放行表函数体内的 `from_wire` 调用（`Generation` 与 `ProbeId` 两形态）放行——门禁只管越点，不管单点内的次数。
- `test_call_in_a_test_directory_is_exempt` / `test_call_in_a_bench_directory_is_exempt`：tests/、benches/ 目录整文件豁免（用例与测量从线值起步）。
- `test_call_inside_a_cfg_test_block_is_exempt`：`#[cfg(test)]` 块内构造豁免（计划 §4 T0 的测试豁免口径）。
- `test_definition_and_non_code_forms_do_not_hit`：`fn from_wire` 的定义处、字符串字面量内、注释内、裸函数引用（无括号）都不构成调用形态，不判罚。
- 基线夹具（fixtures）：放行表登记文件在场且无调用——放行表漂移的判罚以“登记物缺席”为触发，基线必须携带登记文件。

## 判罚侧

- `test_call_outside_the_registered_decode_function_is_rejected`：同文件非登记函数体内的调用判罚。
- `test_violation_line_points_at_the_call_itself`：违规行号取调用所在行，不取文件头或函数头。
- `test_lifetime_apostrophe_does_not_break_the_scan`：生存期撇号不破坏遮罩（撇号启发式的反向验证）。
- `test_registered_decode_function_missing_is_rejected` / `test_registered_decode_file_missing_is_rejected`：登记函数改名、登记文件删除都判罚——放行表与代码单边漂移不得静默。
