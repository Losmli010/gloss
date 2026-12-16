# eval main.rs（gloss-eval CLI）决策记录

> 按符号锚定（不写行号，防漂移）。改到相关代码时同步更新本文件。

## 定位（薄壳）

- 六个子命令（iterate、label、accept、report、history、gate）的参数解析、环境读取与分派：三条流的编排住在库里的 flow 模块，本壳只传参与打印——库层零环境副作用，凭据与目录环境变量的读取收口在此。
- 2026-12-12 语言规范引擎纳入批零：真机装配（LiveEnv、live_runtime、live_config、EnvSecretStore）按文件行数上限迁往真机装配模块（live.rs），本壳回归纯参数解析、环境注入与打印；装配代码逐行原样搬家，行为零变化。

## run_iterate_cli

- 2026-11-02 评测工具链重构步骤 6 接线：评审默认开启（评审是流程核心信号，删除清单明令撤掉 `GLOSS_LIVE_JUDGE` 双保险），`--no-judge` 跳过额外一次模型调用；`GLOSS_LIVE_*` 三变量缺一即错退出码 1（实跑本身就需要模型端点，与评审开关无关）。
- 报告上下文（`GLOSS_EVAL_COMMIT`、`GLOSS_EVAL_SOURCE`）在此读环境注入 `EvalContext`——历史行的同键原地覆盖以提交标识为键，环境缺席即每次追加新行。
- 产物目录 `GLOSS_EVAL_DIR` 缺省回落 eval-state/；成功后打印一行汇总并把报告的 Markdown 表打到标准输出（迭代本身写四件产物，标准输出只是人读的即时回执）。

## run_label_cli / run_accept_cli

- 2026-11-02 步骤 6 接线：离线两命令，无凭据要求。`--import` 缺参即用法的用法错；集外标识的跳过与未标注的固化都只打警告不阻断（裁决权在人），逐条警告到标准输出。

## run_report_cli

- 读评测产物目录里最近一次迭代报告（`iterate.json`）重渲染为 Markdown 打到标准输出；缺文件带修复指引报错（先跑 `eval iterate`），不静默空输出。
- 文件名从报告模式的单一来源（`ITERATE_MODE`）派生，不再写死字面量。2026-11-01 评测工具链重构步骤 1：重放与实跑轨删除后，报告子命令指向迭代产物的目标契约（重构计划 §6.1）。

## run_history_cli

- 从现有 `history.jsonl` 重绘 `<dir>/history.svg`（流水线重绘与本地补绘共用；不跑评测）；文件名引用历史层的常量，不写字面量。

## dir_option / parse_usize / report_dir / env_value

- `--dir PATH` 选项：缺省回落报告目录（GLOSS_EVAL_DIR / eval-state/）；`--limit` 数值解析全命令共用一个助手；环境值读取统一过滤纯空白。
- 2026-11-11 架构重构 E2：缺省目录从 target/eval 移到 eval-state/——人工标注 labels.jsonl 与回归基线 golden.jsonl 是受控工件，落在构建目录会被 `cargo clean` 与性能流水线的清理步骤抹掉；`--dir` 与 `GLOSS_EVAL_DIR` 覆盖通道原样保留；一条内联测试钉住缺省目录不含 `target` 路径段（意图见 eval_main_tests_comment.md）。

## run_gate_cli

- 2026-11-01 门禁子命令在精度召回表之后追加动作收敛表（remedy 模块渲染）：判定器的第二口径与门禁指标同出一份 gate.md；两份内嵌数据集装载失败都带前缀报错上抛，不静默跳过。
- 2026-11-01 评测工具链重构步骤 1：`GLOSS_LIVE_JUDGE=1` 双保险随旧实跑轨删除，评委复核只凭 `GLOSS_LIVE_*` 凭据显式选择参与（凭据缺席即带修复指引报错）；复核有真实计费，仍不进持续集成。
- 2026-12-12 语言规范引擎纳入批零：金样两旗标（`--gold-out` 落盘、`--gold-check` 复核）走离线专用道——金样逻辑住库层 gold 模块，本壳只做旗标解析（`parse_gate_args`）、语料目录环境读取（`corpus_workspace_dir`：变量缺席按缺则跳过并在输出标明，给了变量而语料目录缺席即报错）与打印；金样落盘路径从清单目录派生（`golden_dataset_path`），跑在任何工作目录都写回源树数据集；再生成在语料缺席而仓内金样尚钉语料行时拒绝——缩样必须显式为之；复核不一致整段上抛（消息只带组名键名与类别名），命令非零退出。

## 参数分派与旗标循环（2026-11-20，架构重构 C2）

- 崩溃家族门禁随本文件落地：命令分派改 `split_first`（首参为子命令、余参
  透传；无参走用法报错），三个旗标循环改 `while let Some(arg) =
  args.get(index)`——下标切片消失，分派与循环语义零变化。

## LiveEnv / live_runtime / live_config / EnvSecretStore（2026-12-12 迁出）

- 端点装配（凭据环境变量读取、引擎配置组装、密钥脱敏 Debug）收口在 CLI 薄壳：库层零环境副作用。2026-11-01 自 runner 模块迁入；2026-11-02 步骤 6 抽出 `live_runtime` 供迭代实跑与门禁评委复核共用——引擎与配置句柄的组装只此一份；密钥只经 SecretStore 端口注入引擎，Debug 形态只显式区分“在/不在”，值不落任何输出。
- 2026-12-12 全节随真机装配模块（live.rs）建立迁出，沿革与决策续记于该模块的记录文件（live_comment.md）。

## 新旧对拍旗标（工作包 4.2，2026-12-16）

- 门禁子命令新增 `--gold-compare-new`：金样（旧判定器钉住）对生产适配器逐条复判并按归因清单核对，输出只带组名、样本标识与类别集合，未归因差异或预算漂移退出非零；与金样两旗标互斥，同为离线全量（评委与限位不适用）。
