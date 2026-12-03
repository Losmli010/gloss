# typed_algebra_test 验收意图

> 测试的验收意图与辅助契约；测试名即行为规格（脚本侧单测，不入 docs/tests/ 清单）。改到对应测试时同步更新本文件。
> 本文件随仓库跟踪（docs/comments/ 入库），改名与合并用 git mv 保留历史；文件内不留指向本文件的指针。

## 放行侧

- `test_call_inside_the_registered_decode_function_is_allowed`：放行表函数体内的 `from_wire` 引用（`Generation` 与 `ProbeId` 两形态）放行——门禁只管越点，不管单点内的次数。
- `test_call_in_a_test_directory_is_exempt` / `test_call_in_a_bench_directory_is_exempt`：tests/、benches/ 目录整文件豁免（用例与测量从线值起步）。
- `test_call_inside_a_cfg_test_block_is_exempt`：`#[cfg(test)]` 块内构造豁免（计划 §4 T0 的测试豁免口径）。
- `test_attribute_chain_into_a_fn_body_still_exempts`：属性链（连续 `#[...]`）贴函数时函数体照常豁免。
- `test_raw_string_is_masked_without_false_report`：原始字符串整段遮罩——内部含引号、反斜杠与 `from_wire` 字样不误报。
- `test_definition_and_non_code_forms_do_not_hit`：`fn from_wire` 的定义处（无前置点号）、字符串字面量内、注释内不构成引用形态，不判罚。
- 基线夹具（fixtures）：放行表登记文件在场且无调用——放行表漂移的判罚以“登记物缺席”为触发，基线必须携带登记文件（含登记的解码函数本体）。

## 判罚侧

- `test_call_outside_the_registered_decode_function_is_rejected`：同文件非登记函数体内的调用判罚。
- `test_violation_line_points_at_the_call_itself`：违规行号取调用所在行，不取文件头或函数头。
- `test_semicolon_terminated_cfg_test_entry_exempts_nothing`：`#[cfg(test)]` 贴分号终结条目（`use`）不豁免其后生产代码——分号先到即无块可豁免，紧随的越点调用必判罚。
- `test_semicolon_terminated_const_with_attribute_chain_exempts_nothing`：属性链贴 `const ...;` 同上，不吞并后续生产代码。
- `test_raw_string_does_not_shadow_the_following_code`：原始字符串之后的真实代码不得被遮掉——正则字面量（`r#"..."#`）后紧跟生产越点调用必判罚。
- `test_higher_order_passing_of_the_wire_decoder_is_rejected`：高阶传参（`raw.map(Generation::from_wire)`）判罚——引用形态不以括号为必要条件。
- `test_function_pointer_alias_of_the_wire_decoder_is_rejected`：函数指针别名（`let alias: fn(u64) -> Generation = Generation::from_wire;`）判罚。
- `test_lifetime_apostrophe_does_not_break_the_scan`：生存期撇号不破坏遮罩（撇号启发式的反向验证）。
- `test_registered_decode_function_missing_is_rejected` / `test_registered_decode_function_shadowed_by_cfg_test_block_is_rejected` / `test_registered_decode_file_missing_is_rejected`：登记函数改名、同名函数只在测试块内、登记文件删除都判罚——放行表与代码单边漂移不得静默。
