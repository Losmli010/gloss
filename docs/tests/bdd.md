# 测试行为清单（`BDD`）

以测试代码为唯一事实源：本清单逐条描述仓库当前测试的行为；新增、修改、删除测试时在同一 `PR` 内登记并刷新该条目的更新时间；描述与代码冲突时以代码为准并立即修正。

组织：登记文件按包落位——根 `bdd.md` 留总纲（本节）、人工测试与发版人工步骤，包清单 `gloss-core.md`、`gloss-platform.md`、`gloss-app.md`、`gloss-eval.md`、`gloss-plumb.md`、`gloss.md` 各登记本包条目；单元测试章内逐源文件小节按源路径排序，新小节按序插入。条目四字段：测试名称、测试目标、测试场景（给定、当、则）、更新时间。总览是生成产物：`just test-index` 再生成，`just test-bdd` 校验新鲜度；查单个测试按名字在 `docs/tests/` 检索。

拆分前历史：2026-11 之前本清单为单文件，逐条登记的沿革见版本库历史（`git log docs/tests/bdd.md`）。

## 总览

本节由 `just test-index` 生成，请勿手改；`just test-bdd` 校验本节与登记文件一致。计数口径：表格计登记行（表头与分隔行除外），条目小节按标题计，逐源文件小节标题不是条目。

| 类别 | `bdd.md`（本文件） | [gloss-core.md](gloss-core.md) | [gloss-platform.md](gloss-platform.md) | [gloss-app.md](gloss-app.md) | [gloss-llm.md](gloss-llm.md) | [gloss-eval.md](gloss-eval.md) | [gloss-plumb.md](gloss-plumb.md) | [gloss.md](gloss.md) | 合计 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 人工测试 | 21 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 21 |
| 发版人工步骤 | 39 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 39 |
| 集成测试 | 0 | 0 | 0 | 28 | 5 | 2 | 43 | 0 | 78 |
| 性能测试 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 2 |
| 快照测试 | 0 | 0 | 0 | 47 | 0 | 0 | 0 | 0 | 47 |
| 单元测试 | 0 | 272 | 327 | 379 | 51 | 109 | 425 | 8 | 1571 |

登记文件行数：`bdd.md`（本文件） 855 行、[gloss-core.md](gloss-core.md) 394 行、[gloss-platform.md](gloss-platform.md) 617 行、[gloss-app.md](gloss-app.md) 719 行、[gloss-llm.md](gloss-llm.md) 78 行、[gloss-eval.md](gloss-eval.md) 220 行、[gloss-plumb.md](gloss-plumb.md) 849 行、[gloss.md](gloss.md) 32 行。

## 人工测试

### watch_and_reader_carry_a_real_image_copy

- 测试目标：验证真实剪贴板链路上哨兵观察与取材读取的端到端协作（`--ignored`，`cargo test -p gloss-platform --lib clipboard::watch -- --ignored`）。
- 测试场景：给定真实剪贴板与武装哨兵（构造时记基线），当经 `NSPasteboard` 写入（TIFF）格式 `flavor` 的宽高各 2 像素图片，则哨兵恰产出一个观察事件（同读数下轮不再观察）且以观察句柄构造的读取器读回可解码的同尺寸位图（PNG）；再当写入仅含位图（PNG）单一 `flavor` 的宽高各 2 像素图片并重新武装哨兵，则同样恰产出一次观察并读回（纯位图粘贴板不再静默失败）。
- 测试步骤：

1. 运行总览中人工测试的命令（只跑 `clipboard::watch::live_tests`）
2. 测试会写真实剪贴板（先后写入 `TIFF` 与 `PNG-only` 测试图片；收场经 `Drop` 恢复测试开始时可读的文本内容，原内容若非文本则无法恢复），勿并行触发其它剪贴板测试

- 更新时间：2026-10-10

### reads_live_selection_when_authorized

- 测试目标：验证辅助功能授权下的真实选区读取。
- 测试场景：给定授权真机与前台选中文本，当 `reader.read()`，则读出非空选中文本。
- 测试步骤：

1. 系统设置 → 隐私与安全性 → 辅助功能 → 放行运行测试的终端应用
2. 在前台编辑器选中一段文字
3. 运行总览中人工测试的命令
4. 未授权时测试当场失败并打印修复指引

- 更新时间：2026-09-19

### reads_live_selection_via_simulated_copy

- 测试目标：验证辅助功能授权下经剪贴板兜底的真实选区读取。
- 测试场景：给定授权真机且前台有选中文本，当跑兜底读取，则读出非空文本。
- 测试步骤：

1. 系统设置 → 隐私与安全性 → 辅助功能 → 放行运行测试的终端应用
2. 前台保留可复制的文字
3. 运行总览中人工测试的命令
4. 测试会向前台应用注入 `Cmd+C` 并覆写系统剪贴板；全系列经 `CLIPBOARD_LIVE_LOCK` 串行，勿手动并行触发

- 更新时间：2026-09-19

### reads_live_selection_from_rich_clipboard_via_simulated_copy

- 测试目标：验证富剪贴板场景下兜底读取的恢复保真。
- 测试场景：给定预置富剪贴板与授权真机，当跑兜底读取，则读出选中文本且预置文本、自定义 `flavor` 原样恢复。
- 测试步骤：

1. 系统设置 → 隐私与安全性 → 辅助功能 → 放行运行测试的终端应用
2. 前台保留可复制的文字
3. 运行总览中人工测试的命令
4. 测试预置的剪贴板内容会被写入并恢复；经 `CLIPBOARD_LIVE_LOCK` 串行

- 更新时间：2026-09-19

### injected_drag_yields_selection_gesture

- 测试目标：验证真实 `CGEventTap` 下的注入拖拽手势判定。
- 测试场景：给定辅助功能授权与注入的拖拽序列（`(100,100)` 按下 → 五段移动 → 释放前真实睡过最短按压时长），当经真实事件 `tap`，则 2 秒内监听到手势且监听器未降级。
- 测试步骤：

1. 系统设置 → 隐私与安全性 → 辅助功能 → 放行运行测试的终端应用
2. 运行总览中人工测试的命令
3. 测试注入真实全局鼠标事件，屏幕光标会移动
4. 未授权时前置检查当场失败并打印修复指引

- 更新时间：2026-10-13

### keychain_round_trip_on_real_store

- 测试目标：验证真实 `keychain` 的写（删除加重建路径）→读→覆盖→删除往返。
- 测试场景：给定真实 `keychain` 测试服务名，当写→读→覆盖（再次走删除加重建）→删除，则各步读回一致、终态 `None`。
- 测试步骤：

1. 在非受限会话的终端运行总览中人工测试的命令
2. 沙箱或持续集成（CI）会拒绝 `keychain` 写入，属预期环境限制

- 更新时间：2026-10-06

### foreign_owned_entry_is_removed_by_reference_delete

- 测试目标：验证写删路径能移除非本二进制创建的 `keychain` 条目（条目所有权按创建二进制的代码签名归属，`dev` 重编译、换构建后旧条目对当前二进制必然是外部所有者，查询式 `SecItemDelete` 对它返回 `errSecInvalidOwnerEdit` 拒删）。
- 测试场景：给定经 `security` `CLI` 创建（外部所有者）的测试条目，当 `store.delete()`，则条目被引用式删除移除，`security find-generic-password` 不再命中。
- 测试步骤：

1. 在非受限会话的终端运行总览中人工测试的命令
2. 沙箱或持续集成（CI）会拒绝 `keychain` 写入（含 `CLI` 预置），属预期环境限制

- 更新时间：2026-10-14

### live_llm_streams_a_translation

- 测试目标：验证真实大语言模型（LLM）端点的流式翻译往返。
- 测试场景：给定 `GLOSS_LIVE_API_KEY`、`GLOSS_LIVE_BASE_URL`、`GLOSS_LIVE_MODEL` 三个变量与真实端点，当请求翻译并消费流，则累计 80 字符以上非空译文。
- 测试步骤：

1. 导出 `GLOSS_LIVE_API_KEY`、`GLOSS_LIVE_BASE_URL`、`GLOSS_LIVE_MODEL` 三个环境变量（密钥不打印）
2. 运行总览中人工测试的命令
3. 缺变量时测试当场打印可照抄的导出命令

- 更新时间：2026-09-19

### live_llm_streams_an_image_contract

- 测试目标：验证真实端点在（JSON）输出模式下接受图像请求并流式回传图注契约（契约校验与重试方案 `L4`：`vision` 与 `response_format` 流式真机验证）。
- 测试场景：给定 `GLOSS_LIVE` 三变量与支持图像输入的模型，当经 `LlmClient` 发送 `ImageExplain` 渲染的图像任务（请求恒带 `response_format: json_object`）并消费整条流，则增量非空、整段过 `validate_task(ImageExplain)` 且 `note` 非空；端点不支持图像输入或（JSON）模式时分别以 `UnsupportedModality` 与 `JsonModeUnsupported` 诊断当场失败。
- 测试步骤：

1. 导出 `GLOSS_LIVE_API_KEY`、`GLOSS_LIVE_BASE_URL`、`GLOSS_LIVE_MODEL` 三个环境变量（`MODEL` 须支持图像输入；密钥不打印）
2. 运行 `cargo test -p gloss-llm -- --ignored live_llm`
3. 缺变量或模型不支持图像时测试当场打印修复指引（换 `vision` 模型重跑）

- 更新时间：2026-10-12

### fallback_read_restores_original_clipboard

- 测试目标：验证兜底读取后系统剪贴板恢复原内容。
- 测试场景：给定预置文本的系统剪贴板，当跑一次兜底读取（成败皆可），则原内容恢复（恢复只发生在成功读回且现值仍是自身读数的场合；失败轮一律不恢复——板上要么未变，要么是本轮之外的新写入或注入副产物，都不覆盖。注入副产物若为图片按外来写入照常触发图片任务）。另断言闩锁计数归因载荷：自报写盘数为 0（失败轮）或 2（读回成功加恢复），`pre` 不超前当前计数。
- 测试步骤：

1. 随常规测试自动运行，无需授权与 `--ignored`
2. 运行中会覆写并恢复本机剪贴板；经 `CLIPBOARD_LIVE_LOCK` 串行

- 更新时间：2026-10-15

### fallback_read_restores_multiflavor_clipboard

- 测试目标：验证多 `flavor` 剪贴板的恢复保真。
- 测试场景：给定“文本加自定义 `flavor`”双 `flavor` 条目，当跑一次兜底读取，则两种 `flavor` 字节原样恢复。
- 测试步骤：

1. 随常规测试自动运行，无需授权与 `--ignored`
2. 运行中会覆写并恢复本机剪贴板；经 `CLIPBOARD_LIVE_LOCK` 串行

- 更新时间：2026-09-19

### fallback_read_restores_empty_clipboard

- 测试目标：验证空剪贴板场景的兜底不引入内容。
- 测试场景：给定空剪贴板，当跑一次兜底读取，则剪贴板保持为空。
- 测试步骤：

1. 随常规测试自动运行，无需授权与 `--ignored`
2. 运行中会覆写并恢复本机剪贴板；经 `CLIPBOARD_LIVE_LOCK` 串行

- 更新时间：2026-09-19

### fallback_read_restores_multi_item_clipboard

- 测试目标：验证多条目剪贴板的逐条目恢复。
- 测试场景：给定两条目各带文本与自定义 `flavor`，当跑一次兜底读取，则四个 `flavor` 各归回原条目。
- 测试步骤：

1. 随常规测试自动运行，无需授权与 `--ignored`
2. 运行中会覆写并恢复本机剪贴板；经 `CLIPBOARD_LIVE_LOCK` 串行

- 更新时间：2026-09-19

### fallback_read_unwind_restores_the_clipboard_without_finish

- 测试目标：验证兜底读取在调用方 `panic` 展开、未收口 `finish` 时经 `Drop` 兜底按快照恢复原剪贴板（`PendingRestore` 的 `Drop` 路径——受控路径都已显式收口，`skip == false` 只在展开时出现）；粘贴板服务持续不可用使恢复重试耗尽时，退而验收契约规定的失败留痕（`error` 级“`failed to restore clipboard`”）。
- 测试场景：给定预置文本的剪贴板，当跑一次兜底读取后、`finish` 前把剪贴板覆写成注入产物并 `panic` 展开，则断言按事件同步推进而非时间窗单点观测：先经 `restores_on_unwind` 区分恢复契约——兜底整轮放弃（快照不可得）时无恢复无注入，板上保持覆写产物（外部写入不被兜底覆盖）；恢复有契约时在有界窗口内轮询等待恢复落地事件（板上回到预置文本）或失败留痕事件（`capture_global` 捕获，避开线程局部窗口的调用点缓存竞争），窗口上界覆盖恢复重试预算（6 次尝试 × 200 毫秒退避）加观测余量，事件在窗即通过、两事件皆空才判红。
- 测试步骤：

1. 随常规测试自动运行，无需授权与 `--ignored`
2. 运行中会覆写并恢复本机剪贴板；经 `CLIPBOARD_LIVE_LOCK` 串行

- 更新时间：2026-10-30

### fallback_read_restores_original_clipboard_on_windows

- 测试目标：验证系统（Windows）真机上兜底读取（模拟复制）后原剪贴板文本恢复。
- 测试场景：给定预置文本的剪贴板与前台选中文本，当跑一次兜底读取并收口，则读出非空选中文本且原文本恢复。
- 测试步骤：

1. 在系统（Windows）真机上运行总览中人工测试的命令（测试目标随目标平台编译，需 `x86_64-pc-windows-msvc` 或真机原生跑）
2. 前台保留可复制的文字（注入真实 `Ctrl+C`，光标焦点需在该应用）
3. 测试会覆写并恢复剪贴板；经 `CLIPBOARD_LIVE_LOCK` 串行，勿并行触发其它剪贴板测试

- 更新时间：2026-11-06

### fallback_read_unwind_restores_the_clipboard_without_finish_on_windows

- 测试目标：验证系统（Windows）真机上调用方未收口（`Drop` 路径）时注入产物不留在板上。
- 测试场景：给定预置文本的剪贴板与前台选中文本，当兜底读取后在收口前模拟调用方恐慌，则模拟覆写被 `Drop` 恢复为预置文本（放弃轮不注入即不恢复）。
- 测试步骤：

1. 同上一条的真机与前台前提
2. 测试会覆写并恢复剪贴板；经 `CLIPBOARD_LIVE_LOCK` 串行

- 更新时间：2026-11-06

### a_fallback_round_on_an_image_board_preserves_the_image_on_windows

- 测试目标：验证系统（Windows）真机上剪贴板挂图（截图注疏后的真实场景）不再让兜底轮整轮放弃：快照以图像风格原字节保全，注入照常进行，放弃恢复的轮次原图原样留板。
- 测试场景：给定仅挂图像风格（版本 5 位图（CF_DIBV5）探测字节）的剪贴板，当跑一次兜底读取并收口，则轮次照常前进（快照有保全——`restores_on_unwind` 为真）、前台无选中文本时按普通获取失败上抛、收口走跳过恢复（板上要么未变）、图像存在性与原字节逐字复读在板。
- 测试步骤：

1. 在系统（Windows）真机上运行总览中人工测试的命令（只跑 `selection::clipboard::live_tests`）
2. 前台停在任意应用且不要留选中文本（测试会向前台注入真实 `Ctrl+C`；有选中文本时该轮会走恢复路径，断言按无选区失败收场即红）
3. 测试会把剪贴板覆写为测试探测数据且不恢复原内容；经 `CLIPBOARD_LIVE_LOCK` 串行，勿并行触发其它剪贴板测试

- 更新时间：2026-11-10

### watch_and_reader_carry_a_real_image_copy_on_windows

- 测试目标：验证系统（Windows）真机上真实剪贴板链路（位图（CF_DIB）与便携式网络图形（PNG）注册格式）的哨兵观察与取材读取端到端协作（`--ignored`，系统（Windows）真机原生跑 `cargo test -p gloss-platform --lib clipboard::watch -- --ignored`）。
- 测试场景：给定真实剪贴板与武装哨兵（构造时记序列号基线），当以位图（CF_DIB）写入宽高各 2 像素的图片，则哨兵恰产出一个观察事件（同读数下轮不再观察）且以观察句柄构造的读取器读回可解码的同尺寸位图（PNG）；再当仅写便携式网络图形（PNG）注册格式并重新武装哨兵，则同样恰产出一次观察并读回。
- 测试步骤：

1. 在系统（Windows）真机上运行总览中人工测试的命令（只跑 `clipboard::watch::live_tests`）
2. 测试会写真实剪贴板（先后写入位图（CF_DIB）与仅便携式网络图形（PNG）的测试图片；收场经 `Drop` 恢复测试开始时可读的文本内容，原内容若非文本则无法恢复），勿并行触发其它剪贴板测试

- 更新时间：2026-11-07

### scene_probe_reports_the_frontmost_app

- 测试目标：验证真机上 `NSWorkspace` 取前台应用这条路径（`CI` 里只能断“一致快照”，`Some` 分支跑不到）。
- 测试场景：给定有前台应用的图形会话，当读一次场景事实，则报出前台应用且其身份字段非空。
- 测试步骤：

1. 在有窗口服务的会话里运行（无前台应用的环境会当场失败）
2. 运行总览中人工测试的命令
3. 前台开着任意应用即可；在密码管理器内划词的行为另见 `PR` 走查清单

- 更新时间：2026-09-26

### credential_round_trip_on_real_store

- 测试目标：验证真实凭据管理器写入路径的完整往返（`--ignored`，`cargo test -p gloss-platform --lib windows::storage::cred -- --ignored`）。
- 测试场景：给定真实凭据库与 `.test` 限定键串，当 `set`→`get`→`set`→`get`→`delete`→`get`，则读回两次写入值、删除后 `None`。
- 测试步骤：

1. 运行总览中人工测试的命令（只跑 `windows::storage::cred::tests::credential_round_trip_on_real_store`）
2. 测试写真实凭据管理器（键串带 `.test` 限定、收场即删），勿并行触发其它凭据测试

- 更新时间：2026-11-10

### live_gate_judge_samples_agreement_after_prompt_changes

- 测试目标：验证评委抽样复核在真实凭据下出得了可解析裁决——提示词与门禁数据集改动后的人工触发轨（第四层，需真实凭据，不进持续集成；`--ignored`，`cargo test -p gloss-eval --bin eval live_gate -- --ignored --nocapture`）。
- 测试场景：给定 `GLOSS_LIVE_*` 凭据与门禁数据集，当抽样八条判例交真实端点的模型评委逐条复判，则抽样面补满八条、每条回复都解析出裁决；一致率与分歧条目清单只给人读，判定结果不参与任何门禁。
- 测试步骤：

1. 导出凭据：`export GLOSS_LIVE_API_KEY=sk-...`、`export GLOSS_LIVE_BASE_URL=https://api.deepseek.com/v1`、`export GLOSS_LIVE_MODEL=deepseek-flash`（密钥不落日志与任何输出）
2. 改动提示词模板（`crates/gloss-core/prompts/`）或门禁数据集后，运行总览中人工测试的命令
3. 读输出的一致率行与分歧条目：分歧集中在刚改的句子对应判例即符合预期；缺变量时测试当场打印可照抄的导出命令

- 更新时间：2026-12-17

## 发版人工步骤

发版链路的一次性运维与真机步骤：没有可执行的自动化测试源码，`bdd` 门禁对本节豁免双向核对；
条目仍按“名称、目标、场景、照抄步骤、更新时间”登记，命名用测试风格的标识符。

### tray_menu_serves_settings_and_quit_on_windows

- 测试目标：验证系统（Windows）真机上托盘常驻与右键菜单两条词条动作（左键行为按移植方案后置，不在验收面）。
- 测试场景：给定真机上运行中的应用，当右键托盘图标逐项点选，则设置词条打开设置窗、退出词条结束进程且托盘图标随退出消失。
- 测试步骤：

1. 在系统（Windows）真机上运行应用（`cargo run` 即可）
2. 确认通知区域出现 `Gloss` 托盘图标；左键单击不弹菜单
3. 右键图标，确认菜单含“设置”与“退出 `Gloss`”两条词条（随系统语言）
4. 点“设置”，确认设置窗打开
5. 再右键点“退出 `Gloss`”，确认进程退出、托盘图标消失、日志无 `panic`

- 更新时间：2026-11-07

### real_update_round_trip_on_windows

- 测试目标：验证系统（Windows）真机上的真实清单拉取、整包下载校验与可执行文件替换重启（首个系统（Windows）发布缺可照抄的自更新验证清单，评审遗留 E3/F4 补登记）。
- 测试场景：给定运行着旧版 `Gloss` 便携压缩包（zip）的系统（Windows）真机（有网络），当设置页手动检查更新并确认下载、确认重启替换，则应用升到清单版本并正常启动，安装目录无替换残留。
- 测试步骤：

1. 在系统（Windows）真机把上一个发布版本的便携压缩包（zip）解压到独立目录并运行 `gloss.exe`
2. 设置页点“检查更新”，确认提示新版与目标版本
3. 确认下载，等待“更新就绪”提示
4. 点“重启更新”，确认替换后应用以新版本启动（进程重启且 `gloss.exe` 已换新）
5. 检查安装目录无 `.old` 残留、无解包临时目录残留；`just logs` 无 `panic`

- 更新时间：2026-11-07

### desktop_shortcut_is_ensured_on_startup

- 测试目标：验证系统（Windows）真机上启动期桌面快捷方式的幂等重建与跟随语义（桌面入口装配，评审提出“安装后自动建桌面图标”的验收清单）。
- 测试场景：给定桌面无快捷方式（或有旧快捷方式）的真机，当运行应用完成启动装配，则桌面出现指向当前可执行文件的 `Gloss` 快捷方式；可执行文件挪位后再次运行，则快捷方式跟随新位置。
- 测试步骤：

1. 在系统（Windows）真机删除桌面上的 `Gloss.lnk`（如有），记录安装目录位置
2. 运行应用（`cargo run` 或解压便携压缩包后的 `gloss.exe`），等待启动完成
3. 确认桌面出现 `Gloss` 快捷方式，图标为应用图标，双击可拉起应用
4. 把安装目录整体挪到另一位置，再次运行新位置的 `gloss.exe`，确认旧快捷方式指向新位置且双击可启动
5. 把 `gloss.exe` 直接复制到桌面运行一次，确认桌面不再多出指向自身的 `Gloss.lnk`
6. `just logs` 无 `panic`

- 更新时间：2026-11-10

### tray_menu_serves_settings_and_quit_on_linux

- 测试目标：验证系统（Linux）真机上托盘常驻与右键菜单两条词条动作（左键行为按移植方案后置，不在验收面）；托盘宿主缺席时装配返回假、应用照常运行，宿主在场判定住托盘族根模块。
- 测试场景：给定有托盘宿主的桌面会话与运行中的应用，当右键托盘图标逐项点选，则设置词条打开设置窗、退出词条结束进程且托盘图标随退出消失。
- 测试步骤：

1. 在系统（Linux）桌面会话运行应用（`cargo run` 即可；会话画像按 `XDG_SESSION_TYPE` 与 `DISPLAY` 判档），确认日志有应用菜单安装的信号行
2. 确认托盘宿主出现 `Gloss` 图标；宿主缺席时日志有装配返回假的告警且应用照常运行，缺席态的退出路径核对改按“托盘宿主缺席的运行与退出”条
3. 右键图标，确认菜单含“设置”与“退出 `Gloss`”两条词条（随系统语言）
4. 点“设置”，确认设置窗打开并带键盘焦点（可直接在接口密钥框输入）
5. 再右键点“退出 `Gloss`”，确认进程退出、托盘图标消失
6. `just logs` 无 `panic`
7. 设置窗不露面时先排除环境：系统（GNOME）46 起的 X11 会话靠辅助进程 `mutter-x11-frames` 画服务端标题栏，它崩溃后窗口管理器（mutter）不重拉、所有带服务端装饰的新窗口（含 `xmessage`）都不露面（用 `xprop` 读该窗口的 `WM_STATE`，见图标态）；重新拉起该辅助进程或重登后再测

- 更新时间：2027-01-01

### repeat_launch_wakes_settings_on_linux

- 测试目标：验证系统（Linux）真机上的单实例认领与副实例唤起（会话总线独占总线名：副实例请求主实例现身设置窗后正常退出，主实例激活回调打开设置）。
- 测试场景：给定运行中的主实例，当再次启动同一可执行文件，则第二进程认领副角色、请求设置窗后以零退出码退出，主实例打开设置窗。
- 测试步骤：

1. 在有会话总线的桌面会话运行应用，确认日志有单实例角色解析为主实例的信号行
2. 另开终端再启动一次同一可执行文件，确认第二进程很快退出（退出码零），其日志有副角色与“已有实例在跑、已请求彼端打开设置”两条信号行
3. 确认主实例打开设置窗并带键盘焦点（主实例日志有设置窗打开的信号行；不露面时按托盘菜单条的排除步骤排除服务端装饰辅助进程）
4. 无会话总线的环境按主实例处理（守卫视总线缺席为主实例），属预期降级

- 更新时间：2027-01-01

### desktop_shortcut_is_ensured_on_startup_on_linux

- 测试目标：验证系统（Linux）真机上启动期桌面入口的幂等重建与跟随语义（用户应用目录下的 `gloss.desktop`，桌面入口装配，形态照系统（Windows）的桌面快捷方式）。
- 测试场景：给定无桌面入口（或有旧入口）的系统（Linux）真机，当运行应用完成启动装配，则用户应用目录出现指向当前可执行文件的 `gloss.desktop`；可执行文件挪位后再次运行，则入口跟随新位置。
- 测试步骤：

1. 在系统（Linux）真机删除 `~/.local/share/applications/gloss.desktop`（如有），运行应用（`cargo run` 即可）
2. 确认 `~/.local/share/applications/gloss.desktop` 在场，`Exec` 指向当前可执行文件、`StartupWMClass` 为 `gloss`；可执行文件同目录无图标文件时 `Icon` 退回主题名，属预期形态
3. 桌面环境的活动概览能检索到 `Gloss` 应用词条
4. 挪动可执行文件后再次运行，确认 `Exec` 跟随新位置
5. `just logs` 无 `panic`

- 更新时间：2026-12-27

### secret_save_on_locked_keyring_prompts_or_reports_on_linux

- 测试目标：验证钥匙环锁定态下保存接口密钥的行为与告知（密钥服务（Secret Service）的密钥半边；锁定态不在开发机与持续集成运行器上制造，留真机执行；往返路径的机器验证见 `secret_round_trip_on_real_service` 的在册行）。
- 测试场景：给定钥匙环处于锁定态的系统（Linux）桌面会话，当在设置窗保存接口密钥，则系统弹解锁框、解锁后保存成功；密钥服务按配置错误返回时错误如实降级（错误卡带成因），不静默吞错、不落明文。
- 测试步骤：

1. 在系统（Linux）真机的桌面会话用系统的钥匙环管理工具锁定登录钥匙环
2. 运行应用，在设置窗保存接口密钥
3. 预期系统弹解锁框：解锁后保存成功；若应用收到配置错误，确认错误卡带钥匙环态成因且 `just logs` 无明文密钥
4. 解锁钥匙环后在设置窗重试保存，确认成功；重启应用后再读，确认密钥仍在
5. `just logs` 无 `panic`

- 更新时间：2026-12-27

### a11y_switch_flip_notifies_once_on_linux

- 测试目标：验证无障碍开关翻转的一次性告知（会话总线协议底座的打开动作：读无障碍状态接口的开关属性、为假经属性接口置真、确实翻转时发一条桌面通知；同接口的屏幕阅读器标志恒不触碰），以及取词读取半边（开关开启前已运行的应用重启后可被主路读选区：活动应用对表、焦点元素有界遍历、按偏移取文本）。
- 测试场景：给定无障碍开关处于关态的系统（Linux）桌面会话，当首次运行应用完成启动装配，则开关翻转为开态且随桌面设置持久保存、桌面弹恰好一条一次性通知、日志留翻转与送达两条信号行；再次运行只有已开启静默一行、不再通知。开关已开的会话全程无翻转、无通知。
- 测试步骤：

1. 记下当前开关状态：`busctl --user get-property org.a11y.Bus /org/a11y/bus org.a11y.Status IsEnabled`（关态从第 2 步做起；已是 `b true` 直接做第 6 步）
2. 运行应用完成启动装配，等约两秒
3. 重复第 1 步的读取，确认为 `b true`；`gsettings get org.gnome.desktop.interface toolkit-accessibility` 同为 `true`（系统设置随之持久）
4. 确认桌面弹出恰好一条一次性通知
5. `just logs` 检索无障碍开关的信号行：有翻转与通知送达两条信息行；`gsettings get org.gnome.desktop.interface screen-reader-enabled` 仍为 `false` 且无读屏软件被拉起
6. 退出应用重新拉起：`just logs` 只有已开启静默一行、桌面不再弹通知
7. 在开关开启后启动一个默认建树的应用（如 `gnome-text-editor` 打开一篇文本），在文本里双击选中一个词，再在该应用窗口内拖选同一词后松开（划词触发）
8. 确认浮层弹出且原文与所选文本一致；`just logs` 检索取材与任务两条信息行（selection committed 与 task done, showing outcome），且无剪贴板兜底的注入与还原线索
9. 退出该应用重新拉起并重复第 7 步：重启后的应用同样可读（读取半边的主题）；`just logs` 无 `panic`

- 更新时间：2026-12-28

### clipboard_fallback_round_on_linux

- 测试目标：验证注入式模拟复制兜底整轮（系统（Linux）真机，移植方案取词兜底节）：快照保原剪贴板、注入复制快捷键走测试扩展（XTest）注入、键码按当前键表跨组解析，归属离开自己即确认、读回选区、按快照还原。
- 测试场景：给定主路读不到的系统（Linux）应用——默认不建无障碍树的，如发行版仓库安装的 `chromium` 浏览器或缺环境变量的 `qt` 应用——与预置已知文本的剪贴板，当在该应用里拖选文字后松开（划词触发），则浮层弹出且原文与所选文本一致、剪贴板在收尾后回到预置文本。
- 测试步骤：

1. 预置剪贴板：在任意应用里选中并复制一段易辨识文本（如 `gloss-fallback-preset`），用 `xclip -o -selection clipboard`（发行版仓库的选区读写工具）确认在板
2. 运行应用，把前台切到主路读不到的应用，拖选一段文字后松开（划词触发）
3. 确认浮层弹出且原文与所选文字一致；`just logs` 检索取材与任务两条信息行（选择定稿与任务完成信号）
4. 用 `xclip -o -selection clipboard` 读取剪贴板，确认回到第 1 步的预置文本（快照还原）
5. （可选）预置一张图片进剪贴板后重复划词：确认浮层按文字弹出、收尾后图片仍在板（图片快照还原半边）
6. （可选）富内容行为差异：在浏览器里选中带格式的富文本（含链接或加粗）按 `Ctrl+C`，用 `xclip -o -selection clipboard -t TARGETS` 确认板上多格式（如 `text/html`），再在该应用划词走兜底；收尾后用同一条命令确认板上只剩文本与图片目标、富格式半边丢失而文本内容仍在（快照只保文本与图像两种，富文本在兜底后丢失，方案 5.5 的行为差异）
7. 空板：让剪贴板无人占归属（复制后关闭来源应用，或 `pkill xclip`；`xclip -o -selection clipboard` 报目标不可用），在该应用里拖选后松开，确认浮层照常弹出、收尾后 `xclip -o` 仍报目标不可用（空板按空板保全、恢复轮清板，不再因空板放弃兜底）
8. 未确认轮不残留哨兵：预置已知文本后，在按 `Ctrl+C` 不产生写入的位置划词（主路读不到且无可复制选区，如桌面空白处拖选），确认本轮无浮层、`xclip -o -selection clipboard` 读回预置文本而不是哨兵占位串 `gloss-clipboard-sentinel`；紧接着再划一次词，确认本轮在一两秒内收口（`just logs` 没有连续的读剪贴板超时行）
9. `just logs` 无 `panic`

- 更新时间：2027-01-01

### unresolvable_copy_keysym_layout_declines_on_linux

- 测试目标：验证键码解析不出时兜底如实返回平台未支持（系统（Linux）真机，实测记录 S2 的纯俄布局列）：不注入、不占剪贴板归属、不触用户键盘。
- 测试场景：给定键表不含拉丁复制键的键盘布局（如纯俄布局）与预置已知文本的剪贴板，当在主路读不到的应用里拖选文字后松开，则本轮无浮层（平台未支持按非拦截处理）、剪贴板仍为预置文本。
- 测试步骤：

1. 预置剪贴板为已知文本，`xclip -o -selection clipboard` 确认在板
2. `gsettings set org.gnome.desktop.input-sources sources "[('xkb', 'ru')]"` 切到纯俄布局（结束后恢复原值）
3. 运行应用，前台切到主路读不到的应用，拖选文字后松开（划词触发）
4. 确认本轮无浮层弹出（平台未支持不进浮层链路）
5. `xclip -o -selection clipboard` 确认剪贴板仍为第 1 步的预置文本（未占归属、未注入）
6. 恢复原键盘布局设置；`just logs` 无 `panic`

- 更新时间：2026-12-28

### password_manager_frontmost_blocks_the_trigger_on_linux

- 测试目标：验证场景闸门在系统（Linux）真机上按合并后的进程名表拦截名单内前台应用（移植方案场景探针与敏感应用名单节，人工测试项 `L4-11` 的系统（Linux）半边）：名单内前台应用命中进程名表，拦截只回显命中的名单条目、所选文字不进日志。
- 测试场景：给定名单内密码管理器（如 `keepassxc`）在前台的系统（Linux）会话，当在其窗口内拖选文字后松开，则本轮无浮层、无取材与任务，日志留触发被拦的警告行且回显命中的名单条目；切到名单外应用重复划词照常触发。
- 测试步骤：

1. 安装并打开名单内密码管理器使其窗口在前台：发行版仓库的密码管理器（`keepassxc`），或系统自带的密码与密钥应用（`seahorse`）
2. 运行应用，在该密码管理器窗口内拖选任意文字后松开
3. 确认本轮无浮层弹出
4. `just logs` 检索 `trigger suppressed by the sensitive content guard`：有警告行，因由回显命中的名单条目（如 `keepassxc`），不含所选文字
5. 前台切到名单外应用（如 `gnome-text-editor`）重复划词：浮层照常弹出且原文与所选文字一致
6. `just logs` 无 `panic`

- 更新时间：2026-12-29

### selection_screenshot_alternation_stays_fresh_on_linux

- 测试目标：验证系统（Linux）真机上划词与截图交替切换的读取时机与模式归因（移植方案人工测试项 `L4-21`，兼 5.3 读取时机与第 10 章“松开后立即读主路”风险行的真机核对半边）：每次松开后读到的是本次选区（新鲜度），连续交替下模式归因不串、哨兵不漏不重、浮层内容随模式正确、无陈旧浮层残留；交替归因与哨兵计数的机器半边由在册集成测试承载（`gloss-app.md` 的交替轮用例与 `gloss-platform.md` 的交替复制用例），本条只补真机链路。
- 测试场景：给定 `Xorg` 会话、模型已配置、无障碍开关已开与“监听剪贴板图片”开启的应用，当划词、系统截图、复制图片与划词连续交替两轮以上，则每轮浮层内容随模式正确（文本层与图片层各归其位）、每次划词浮层显示的是松开时刻的本次选区、每次图片写入恰弹一次图片浮层、无陈旧浮层残留。
- 测试步骤：

1. 前置：`echo $XDG_SESSION_TYPE` 为 `x11`；按“无障碍开关翻转”条确认开关已开；设置窗确认模型已配置、“监听剪贴板图片”已开启
2. 第一轮划词：在 `gnome-text-editor` 拖选一句可辨识文本（如“第一轮划词样本”）后松开，确认浮层原文与所选逐字一致（读取时机核对：显示的是本次选区，不是上一次的内容）
3. 截图轮：按 `PrintScreen` 截一张图（`GNOME` 截图默认复制进剪贴板），确认浮层按图片弹出恰一次、无文本浮层串扰
4. 回划词轮：拖选另一句文本（如“第二轮划词样本”）松开，确认浮层显示本轮文本（不是截图、也不是第一轮文本）
5. 复制图片轮：在文件管理器或浏览器里复制一张图片，确认图片浮层恰一次；`xclip -o -selection clipboard -t TARGETS` 可见 `image/png`
6. 再划词一轮确认文本层回归；连续交替两轮以上后 `just logs` 核对：每次触发恰一条任务完成信号、无重复取材、无 `panic`、所选文字不落日志
7. 判定与上报：任一轮浮层显示上一次的内容（旧选区或旧图片），如实记录会话与应用版本并上报——对应移植方案第 10 章“松开后立即读主路”风险的应对（订阅选区事件做二次读取）另开任务，不在本清单内放宽

- 更新时间：2026-12-29

### selection_pause_triggers_after_silence_on_wayland

- 测试目标：验证 Wayland 档的选区停顿触发（移植方案人工测试项 `L4-3`，触发源按会话档换提供方）：拖选过程中选区变更事件连发，同源停顿满静默窗口（250 毫秒）后触发一次，锚点取来源控件外接矩形右下角，主路读到本次选区。
- 测试场景：给定 Wayland 会话（`XDG_SESSION_TYPE` 为 `wayland`）、无障碍开关已开与已配置模型的应用，当在已建无障碍树的应用里拖选文字后按住停顿，则不等松开浮层即弹出且原文与所选一致；松开与重复停顿都不重弹。
- 测试步骤：

1. 确认会话：`echo $XDG_SESSION_TYPE` 为 `wayland`；运行应用
2. 在 `gnome-text-editor` 打开一篇文本，按住左键拖选一句可辨识文本后停住（不松开）
3. 约半秒内浮层弹出，原文与所选逐字一致；`just logs` 检索取材与任务两条信息行
4. 松开鼠标：浮层不重弹、不闪烁（同源停顿只触发一次）
5. 快速拖选直接松开再停顿（如松开后立刻按住 `Shift` 不动）：停顿满后浮层照常弹出（停顿不要求按住鼠标达成）
6. `just logs` 无 `panic`，所选文字不落日志

- 更新时间：2026-12-29

### selection_pause_covers_select_all_expand_and_double_click_on_wayland

- 测试目标：验证 Wayland 档的触发口径与另两个平台的行为差异如实落地（移植方案人工测试项 `L4-4`）：全选、键盘扩选、双击选词同样以停顿触发。
- 测试场景：给定 Wayland 会话前置同“划词停顿触发”条，当分别做全选、双击选词与按住 `Shift` 方向键扩选后停顿，则各自在停顿后弹出浮层且原文与所选一致；按键不停顿期间不触发。
- 测试步骤：

1. 会话与应用前置同“划词停顿触发”条
2. 在 `gnome-text-editor` 按 `Ctrl+A` 全选后停顿：浮层弹出且原文为全文（超出浮层预算时为其可见截断，属既有措辞预算语义）
3. 双击选中一个词后停顿：浮层弹出且原文为该词
4. 点进正文后按住 `Shift` 连按方向键扩选几个字符再停顿：浮层弹出且原文与扩选结果一致
5. 按住 `Shift` 不放（按键间隔小于静默窗口）期间确认浮层不弹；停手后浮层弹出一次
6. `just logs` 无 `panic`

- 更新时间：2026-12-29

### silent_app_without_a11y_tree_stays_quiet_on_wayland

- 测试目标：验证 Wayland 档覆盖面收窄如实可见（移植方案人工测试项 `L4-5`）：未建无障碍树的应用选区不触发；装配期的无障碍缺席提示只打一次、不随选区操作增长。
- 测试场景：给定默认不建无障碍树的应用（先行实测 S1：发行版仓库的 `chromium` 或缺两个环境变量的 `qt` 应用），当在其窗口内拖选与全选并停顿，则全程无浮层、日志无触发与取材信号行；切回已建树的应用划词照常触发（覆盖面只收窄、不误伤）。
- 测试步骤：

1. 确认会话为 Wayland；运行应用（无障碍开关已开不影响本条：这两类应用默认不建树）
2. 在该应用窗口内拖选一段文字后停顿再松开：确认无浮层
3. 在该应用内 `Ctrl+A` 全选后停顿：同样无浮层
4. `just logs` 检索：无取材与任务信息行；无障碍缺席类提示（开关不可达、订阅失败）至多一条、不随选区操作增长
5. 切到 `gnome-text-editor` 重复划词：浮层照常弹出且原文一致
6. `just logs` 无 `panic`

- 更新时间：2026-12-29

### xorg_drag_release_triggers_across_toolkits_on_linux

- 测试目标：验证 `Xorg` 会话下四类工具箱（`GTK`、`Qt`、`Chromium` 系、`Electron`）各一个应用里鼠标拖选后松开的全链路（移植方案人工测试项 `L4-1`）：触发源与另两个平台同为拖选松开，主路或兜底取到本次选区，浮层锚在选区附近且不抢前台焦点。
- 测试场景：给定 `Xorg` 会话、无障碍开关已开与模型已配置的应用，当在四类应用里分别拖选一句可辨识文本后松开，则每轮浮层弹出且原文与所选逐字一致；浮层完整在屏、不遮所选文本；原应用保持键盘焦点。
- 测试步骤：

1. 前置：`echo $XDG_SESSION_TYPE` 为 `x11`；按“无障碍开关翻转”条确认开关已开；设置窗确认模型已配置
2. 四类应用各开一个：`GTK` 用 `gnome-text-editor`；`Qt` 用发行版仓库的 `vlc`；`Chromium` 系用发行版仓库的 `chromium`；`Electron` 用 `VS Code`（两会话的更细核对另见“`Electron` 划词按会话档归位”条）
3. 在 `gnome-text-editor` 拖选一句可辨识文本后松开：浮层弹出且原文一致；`just logs` 检索该轮有取材与任务两条信息行、无剪贴板兜底的注入与还原线索（主路命中）
4. 在其余三类应用里各拖选一轮：浮层都弹出且原文一致（默认不建树的应用主路读不到，`X11` 档走兜底，`just logs` 有注入与还原线索，整轮口径对照“兜底整轮”条）
5. 焦点核对：任一轮出卡后直接敲键盘，字符落在原应用光标处（焦点未被浮层夺走），原应用可继续编辑
6. 定位核对：浮层锚在选区末尾附近、完整在屏、不遮住所选文本
7. `just logs` 无 `panic`，所选文字不落日志

- 更新时间：2026-12-30

### screenshot_and_image_copies_each_pop_one_card_on_linux

- 测试目标：验证剪贴板哨兵与图片取材（移植方案人工测试项 `L4-6`，方案 5.6）：系统截图后浮层自动弹出、同一应用连续两次截图都触发（归属通知每次占归属都发）、复制一张图片恰弹一次。
- 测试场景：给定 `Xorg` 会话、模型已配置且“监听剪贴板图片”已开启的应用，当按 `PrintScreen` 截一张图、紧接再截一张、再从图片查看器复制一张图片，则三次写入各恰弹一次图片浮层，不漏报不重报。
- 测试步骤：

1. 前置：`echo $XDG_SESSION_TYPE` 为 `x11`；设置窗确认模型已配置、“监听剪贴板图片”已开启
2. 按 `PrintScreen` 截一张图（`GNOME` 截图默认复制进剪贴板）：图片浮层自动弹出恰一次
3. 不做别的操作紧接再截一张：第二张同样恰弹一次（同一应用连续复制不漏）
4. 在图片查看器或浏览器里复制一张图片：图片浮层恰弹一次；`xclip -o -selection clipboard -t TARGETS`（发行版仓库的选区读写工具）可见 `image/png`
5. `just logs` 核对：三次写入各恰一条图片任务完成信号、无重复取材、无 `panic`

- 更新时间：2026-12-30

### overlay_copy_button_pastes_intact_elsewhere_on_linux

- 测试目标：验证浮层复制钮的剪贴板写入（移植方案人工测试项 `L4-7`，M0 出口判据项）：任务结果进剪贴板且可到别的应用粘贴。
- 测试场景：给定一次正常出卡的任务结果，当点浮层的复制钮后切到别的应用粘贴，则粘出的文本与浮层结果逐字一致。
- 测试步骤：

1. 在 `gnome-text-editor` 划词出卡，等任务完成
2. 点浮层的复制钮
3. 切到另一个文本应用（如 `gedit`），`Ctrl+V` 粘贴：粘出的文本与浮层结果逐字一致
4. `just logs` 无 `panic`

- 更新时间：2026-12-30

### tray_host_absent_exit_path_stays_clean_on_linux

- 测试目标：验证托盘宿主缺席时的行为契约与退出路径（移植方案人工测试项 `L4-8` 的宿主缺席半边，M2 第五项）：装配返回假、应用照常运行；托盘退出词条缺席时应用仍可达（单实例唤起设置页兜底），退出后不留异常痕迹。
- 测试场景：给定托盘宿主（`org.kde.StatusNotifierWatcher`）无属主的桌面会话，当运行应用、重复启动并按可用手段退出，则日志有装配返回假的告警、应用照常运行、副实例唤出设置窗、退出后日志无 `panic`。
- 测试步骤：

1. 确认托盘宿主缺席：`busctl --user call org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus NameHasOwner s org.kde.StatusNotifierWatcher` 返回 `b false`（原生 `GNOME` 未启用“Ubuntu AppIndicators”类扩展时即如此；返回 `b true` 则先停用提供托盘宿主的扩展并注销重登）
2. 运行应用：顶栏无 `Gloss` 图标；`just logs` 有应用菜单装配返回假的告警行且应用照常运行（划词出浮层照常可用）
3. 可达性兜底：另开终端再启动一次同一可执行文件，确认主实例被唤出设置窗（单实例兜底，详见“重复启动唤起设置”条）
4. 退出核对：托盘退出词条在本态缺席属预期形态，经会话注销或结束进程退出；`just logs` 无 `panic`、无异常堆栈

- 更新时间：2026-12-30

### overlay_remaps_on_top_when_covered_on_wayland

- 测试目标：验证 Wayland 会话下浮层被遮后重新映射回最上（移植方案人工测试项 `L4-14`，第 10 章“浮层被再次点击的原生窗口盖住”风险行）：每次触发重新映射，不重定向窗口不抢焦点。
- 测试场景：给定 Wayland 会话与运行中的应用，当浮层显示后点击原窗口把它盖住、再重新划词，则新浮层重新映射回最上层完整可见。
- 测试步骤：

1. 确认会话：`echo $XDG_SESSION_TYPE` 为 `wayland`；运行应用
2. 在 `gnome-text-editor` 拖选一句文本后停顿（“划词停顿触发”）：浮层弹出
3. 点击原编辑器窗口：原窗口获得焦点，浮层被它盖住（不重定向窗口不夺焦点，编辑器照常接输入）
4. 在编辑器里另选一句文本停顿：新浮层重新映射回最上层、完整在屏可见，不被上一轮的遮蔽态卡住
5. `just logs` 无 `panic`

- 更新时间：2026-12-30

### snap_browser_selection_falls_back_after_file_manager_launch_on_linux

- 测试目标：验证进程标签不足时落兜底（移植方案人工测试项 `L4-15`，方案 5.4 进程标签）：`snap` 应用的无障碍树只对标签合规的对端开放，主路读不到时兜底整轮接手。
- 测试场景：给定从文件管理器启动的应用与 `snap` 打包的浏览器（`Xorg` 会话），当在 `snap` 浏览器里拖选文字后松开，则浮层弹出且原文一致、剪贴板还原，日志留该轮所走半边的痕迹。
- 测试步骤：

1. 确认浏览器为 `snap` 包：`snap list firefox`（或 `chromium`）在册；预置剪贴板为已知文本，`xclip -o -selection clipboard` 确认在板
2. 在文件管理器（`nautilus`）进入可执行文件所在目录，双击 `gloss` 启动应用——不经终端与活动概览
3. 在 `snap` 浏览器里拖选一句可辨识文本后松开
4. 确认浮层弹出且原文一致；`just logs` 判别半边：预期主路被 `snap` 安全策略拒读、落兜底（有注入与还原线索）；若该轮走了主路，如实记录这路启动形态的标签并上报（以真机实测为准，不在清单内放宽）
5. `xclip -o -selection clipboard` 确认剪贴板回到预置文本（整轮口径对照“兜底整轮”条）
6. `just logs` 无 `panic`

- 更新时间：2026-12-30

### qt_and_snap_chromium_diverge_by_session_tier_on_linux

- 测试目标：验证默认不建无障碍树的两类应用在两个会话档的分流（移植方案人工测试项 `L4-16`，先行实测 S1）：`X11` 档触发后走兜底，Wayland 档不触发；`Qt` 6 只测过 `Qt` 5.15，表现差异照实记（方案 9.2）。
- 测试场景：给定 `Qt` 应用与 `snap` `Chromium` 各一，当在两个会话档里分别划词，则 `X11` 档两处都兜底出卡，Wayland 档两处全程无浮层。
- 测试步骤：

1. `X11` 会话（`echo $XDG_SESSION_TYPE` 为 `x11`）运行应用
2. 在 `Qt` 应用（如发行版仓库的 `vlc`）拖选后松开：浮层弹出且原文一致；`just logs` 有兜底的注入与还原线索
3. 在 `snap` `Chromium`（`snap list chromium` 在册）重复：同样兜底出卡
4. 切到 Wayland 会话重新登录并运行应用，两处改“拖选后停顿”：全程无浮层；`just logs` 无触发与取材信号（口径对照“不建树的应用静默”条）
5. 两个会话档收尾均 `just logs` 无 `panic`

- 更新时间：2026-12-30

### selection_anchors_hold_across_screens_and_scaling_on_wayland

- 测试目标：验证 Wayland 会话下多显示器与分数缩放的选区外接矩形到 `XWayland` 窗口坐标的映射（移植方案人工测试项 `L4-18`，第 10 章“多显示器与分数缩放下坐标不一致”风险行；先行实测 S3 只测了单屏缩放 1）。
- 测试场景：给定双显示器各 200% 与 150% 缩放的 Wayland 会话，当在各屏与缩放边界处的窗口里划词，则浮层锚点落在选区附近、不跨屏漂移。
- 测试步骤：

1. 设置 → 显示器：两屏分别设 200% 与 150% 缩放并并排摆放；确认会话为 Wayland 并运行应用
2. 在 200% 屏的应用里划词：浮层出现在本屏、锚在选区附近
3. 在 150% 屏重复：同样
4. 在跨屏边界处的窗口里划词：浮层不漂到另一屏、完整在屏
5. 任一轮浮层明显偏位或跨屏漂移：如实记录缩放组合、显示器排布与应用版本并上报（失配时与“取不到外接矩形”走同一条缝，不在清单内放宽）；`just logs` 无 `panic`

- 更新时间：2026-12-30

### ubuntu_2204_xorg_recheck_keeps_core_flows_on_linux

- 测试目标：验证旧版合成器（22.04，`GNOME` 42）的 `Xorg` 会话下核心链路不回归（移植方案人工测试项 `L4-19`，方案 9.2“真实 `Xorg` 登录会话”与第 10 章“不重定向窗口未在 `Xorg` 登录会话实测”行）：浮层、触发与剪贴板四条在 22.04 复跑。
- 测试场景：给定 `Ubuntu` 22.04 的 `Xorg` 登录会话，当复跑四类工具箱拖选、兜底整轮、截图与图片复制、浮层被遮重划词四条，则表现与 24.04 一致；不一致处如实上报。
- 测试步骤：

1. 在 22.04 的登录界面点齿轮菜单选 `Xorg` 档进入会话，`echo $XDG_SESSION_TYPE` 确认为 `x11`
2. 按“四类工具箱拖选触发”条跑一遍
3. 按“兜底整轮”条跑一遍
4. 按“截图与图片复制”条跑一遍
5. 按“浮层被遮重划词”条跑一遍（本会话为 `X11` 档，触发用拖选松开）
6. `just logs` 无 `panic`；与 24.04 表现不一致处逐条记录并上报（不重定向窗口的行为差异正是第 10 章风险行的核对目标）

- 更新时间：2026-12-30

### electron_selection_follows_the_session_tier_on_linux

- 测试目标：验证 `Electron` 应用（如 `VS Code`）在两个会话档的划词表现（移植方案人工测试项 `L4-20`，方案 9.2“`Electron` 应用未单独测”行）：建树与否按真机实测，表现归到对应半边（主路、兜底或不触发）。
- 测试场景：给定 `Electron` 应用与两个会话档，当分别在两档里划词，则每档要么出卡且原文一致、要么按不建树应用静默，两档表现与 `Chromium` 系口径对齐。
- 测试步骤：

1. `X11` 会话运行应用，在 `VS Code` 的编辑器里拖选一句文本后松开
2. 出卡则确认原文一致，`just logs` 判别主路或兜底（有无注入与还原线索）；无浮层则确认 `just logs` 无取材信号
3. Wayland 会话重复（拖选后停顿）：同样判别并记录该档表现
4. 表现与“`Qt` 与 `snap` `Chromium` 分流”条的口径对齐（`Electron` 属 `Chromium` 系）；不一致处如实上报
5. 两个会话档收尾均 `just logs` 无 `panic`

- 更新时间：2026-12-30

### linux_release_assets_and_first_open_walkthrough

- 测试目标：验证系统（Linux）发布资产与官网首次打开指引（Linux）逐步可照抄走通（发版人工步骤的系统（Linux）段：压缩包资产、解压即用、桌面入口自动创建、密钥落系统密钥服务（Secret Service）默认钥匙环）。
- 测试场景：给定一个带系统（Linux）产物的新发布版本与系统（Linux）真机，当按官网下载区指引下载并首次打开，则发布页含系统（Linux）压缩包资产、站点下载卡直链与体积注入、解压即启动、桌面入口自动创建、密钥保存成功。
- 测试步骤：

1. 打开 `GitHub` `Release`，确认新版本资产含系统（Linux）压缩包 1 个，资产名形如 `gloss-<version>-x86_64-unknown-linux-gnu.zip`（版本号随标签）；打开站点下载区切到 `Linux x64`，确认压缩包直链指向 `latest/` 对应文件且体积注入
2. 解压到任意可写目录，从终端运行 `./gloss`；先 `chmod -x gloss` 再 `chmod +x gloss` 走一遍，覆盖个别解压工具丢可执行位的路径（指引含 `chmod +x` 补救）
3. 确认应用启动、`just logs` 里程碑行齐；确认 `~/.local/share/applications/gloss.desktop` 的 `Exec` 指向解压目录内的可执行文件
4. 设置页保存模型密钥：钥匙环未锁定时静默入库，锁定时系统弹解锁框、解锁后保存成功（细则见“锁定钥匙环保存”条）
5. 从启动器检索 `Gloss` 并启动，确认桌面入口可用
6. 收尾 `just logs` 无 `panic`

- 更新时间：2026-12-31

### real_update_round_trip_on_linux

- 测试目标：验证系统（Linux）真机上的真实清单拉取、整包下载校验与可执行文件替换重启（自更新人工项按移植方案 7.4 的 `L4-12` 登记，依赖已发布的系统（Linux）压缩包资产）。
- 测试场景：给定运行着旧版 `Gloss` 便携压缩包（zip）的系统（Linux）真机（有网络），当设置页手动检查更新并确认下载、确认重启替换，则应用升到清单版本并正常启动，安装目录无替换残留。
- 测试步骤：

1. 在系统（Linux）真机把上一个发布版本的便携压缩包（zip）解压到独立目录，从终端运行 `./gloss`
2. 设置页点“检查更新”，确认提示新版与目标版本
3. 确认下载，等待“更新就绪”提示
4. 点“重启更新”，确认替换后应用以新版本启动（进程重启且 `gloss` 已换新、可执行位保持）
5. 检查安装目录无 `.old` 残留、无解包临时目录残留；`just logs` 无 `panic`

- 更新时间：2026-12-31

### pages_source_is_github_actions

- 测试目标：验证仓库 `GitHub` `Pages` 已启用且 `source` 为 `GitHub` `Actions`（`deploy-web` `job` 的前置，一次性）。
- 测试场景：给定仓库管理员权限，当查看 `Settings` → `Pages`，则 `Build` `and` `deployment` 的 `Source` 为 `GitHub` `Actions`。
- 测试步骤：

1. 打开 `https://github.com/Losmli010/gloss/settings/pages`
2. `Build` `and` `deployment` → `Source` 选 `GitHub` `Actions`（若尚未选择）
3. 保存即可，无需手工建分支（`deploy-web` `job` 用 `actions/deploy-pages` 直接部署）

- 更新时间：2026-09-26

### pages_site_point_check

- 测试目标：验证 `Pages` 部署后站点的导航锚点、下载按钮、`manifest` 读取与降级路径。
- 测试场景：给定一次成功的 `deploy-web` 部署，当浏览器访问站点逐项点检，则锚点跳转正常、下载按钮指向 `latest/` 对应平台直链、`manifest.json` 可读取且字段齐备；`manifest` 取不到时页面降级为 `GitHub` `Releases` 外链。
- 测试步骤：

1. 打开 `https://losmli010.github.io/gloss/`
2. 依次点导航“任务、技术、下载、更新”，确认锚点跳转
3. 确认版本号显示；切换“苹果芯片（Apple Silicon）”“英特尔芯片（Intel）”`Windows x64` 与 `Linux x64`，确认下载链接随之指向对应平台的 `latest` 文件：系统（Windows）与系统（Linux）落压缩包（zip），苹果与英特尔芯片落镜像（dmg）
4. 确认首次打开指引随所选平台切换：系统（macOS）显示镜像拖入与放行指引，系统（Windows）显示解压与 `SmartScreen`“更多信息 → 仍要运行”指引，系统（Linux）显示解压、终端启动、桌面入口与钥匙环解锁指引；“系统（Linux）使用提示”块恒显
5. 直接访问 `https://losmli010.github.io/gloss/manifest.json`，确认 `schema/version/channels` 四平台字段齐备：苹果与英特尔芯片条目带 `dmg_url`，`Windows` 与 `Linux` 条目无安装器字段
6. 降级路径：本地 `just site-preview`（无 `manifest.json`）打开页面，确认显示“未能获取最新版本信息”且下载按钮退到 `GitHub` `Releases` 外链

- 更新时间：2026-12-31

### real_update_round_trip_on_device

- 测试目标：验证真机上的真实清单拉取、整包下载校验与替换重启，双架构各一次。
- 测试场景：给定装有旧版 `Gloss` 的真机（有网络），当设置页手动检查更新并确认下载、确认重启替换，则应用升到清单版本并正常启动，旧 `bundle` 无残留。
- 测试步骤：

1. 在 `Apple` `Silicon` 与 `Intel` 真机各装上一个发布版本的 `Gloss`
2. 设置页点“检查更新”，确认提示新版与目标版本
3. 确认下载，等待“更新就绪”提示
4. 点“重启更新”，确认替换后应用以新版本启动
5. 检查、`Applications` 无 `.app.old` 残留；`just logs` 无 `panic`

- 更新时间：2026-09-26

### release_pipeline_end_to_end

- 测试目标：验证打 `tag` 后 `Release` 与 `Pages` 同步发布的全链路。
- 测试场景：给定与版本单点一致的 `tag`，当推送 `tag` 触发 `release` `workflow`，则 `build/release` 产出 `Release` 资产、`deploy-web` 部署成功，站点 `manifest.json` 的 `version` 与 `tag` 一致。
- 测试步骤：

1. 本地 `just release-check vX.Y.Z` 确认版本一致后打 `tag` 并推送
2. 在 `Actions` 观察 `release` `workflow`：`build` → `release` → `deploy-web` 依次成功
3. 打开 `GitHub` `Release`，确认四平台共 6 个资产：苹果与英特尔芯片各 `zip` 与 `dmg` 共 4 个，`Windows` 与 `Linux` 压缩包各 1 个
4. 打开站点确认 `manifest.json` 的 `version` 与 `tag`（去 `v`）一致，`latest/` 下 6 个文件可下载

- 更新时间：2026-12-31

### first_launch_guides_accessibility

- 测试目标：验证全新环境首次启动的系统级引导顺序与 `keychain` 授权框的落点（引导顺序口径：辅助功能 → 密钥），以及运行中授权落定后的预热补发。
- 测试场景：给定撤销 `TCC` 授权的干净环境，当首次启动应用，则弹“辅助功能”引导对话框且不出现其他系统授权引导；`keychain` 授权框不在它之前出现，且同一次进程内至多一次；运行中授予辅助功能后授权框随之出现（无须重启）。
- 测试步骤：

1. 撤销授权复位到首启状态：`tccutil reset Accessibility io.github.losmli010.gloss`（`bundle` `id` 以构建为准）
2. 首次启动应用，确认弹“辅助功能”引导对话框；期间不得出现“允许访问钥匙串”，也不得出现“监控输入”设置面板
3. 授予辅助功能：数秒内 `keychain` 旧条目的授权框出现（无须重启；授权观察器按 1 秒节流观察落定），点“始终允许”后同构建再重启不再弹
4. `ad-hoc` 构建跨版本重弹属预期（`README`“首次启动与系统授权”已注明）

- 更新时间：2026-10-09

### pasteboard_first_read_permission_closure

- 测试目标：验证系统（macOS）15 及以上版本首次读剪贴板内容的系统“允许粘贴”授权闭环：哨兵只读 `changeCount` 不触发授权，读内容才触发；拒绝后的失败路径可观察（失败卡或静默加日志）。
- 测试场景：给定系统（macOS）15 及以上真机、出厂默认配置与已授予的辅助功能，当开启“监听剪贴板图片”并复制一张图片，则首次出卡前系统弹“允许粘贴”授权框；允许后图片卡正常出卡（经为图、注为描述流式、疏为逐条解读）；拒绝后复制图片走可观察的失败路径，应用不崩、内容不落盘。
- 测试步骤：

1. 设置页开启“监听剪贴板图片”并保存（无需重启）
2. 在任意应用复制一张图片（`⌘C`），确认首次出卡前出现系统“允许粘贴”授权框；点“允许”，确认出卡
3. 再复制另一张图片：确认不再重复弹授权框、直接出卡
4. 拒绝路径：系统设置 → 隐私与安全性撤销 `Gloss` 的粘贴授权（或首次弹框点“不允许”）后复制图片，确认失败卡或静默（`just logs --no-follow --level warn` 有痕迹），应用不崩

- 更新时间：2026-10-10

### image_commentary_sources_toggle_and_limits_manual_checks

- 测试目标：验证图像卡的真实来源矩阵、监听开关热切换、`pastebomb` 双上限与同图缓存秒出（真机触发链路行为）。
- 测试场景：给定开启监听的真实剪贴板，当从各来源复制图片，则 `⌘⇧4+Ctrl` 截图、浏览器、微信、`Preview` 复制图片、`Excel` 图表均出卡；关闭开关后复制图片零反应；超大图片出“图片过大”失败卡；同图第二次复制缓存秒出；敏感场景下不触发。
- 测试步骤：

1. 开启“监听剪贴板图片”，逐来源复制并确认出卡（经为图、注为描述、疏为逐条）：`⌘⇧4+Ctrl` 截图；`Safari`、`Chrome` 复制图片；微信聊天图片右键复制；`Preview` 复制；`Excel` 复制图表
2. 热切换：设置页关闭开关（不重启），复制图片确认零反应；重新开启后恢复出卡
3. `pastebomb`：复制一张超大图片（宽高各超 4096 像素或 `flavor` 字节上限的 `TIFF` 图片），确认“图片过大”失败卡（整体拒绝、不截断、不崩）
4. 缓存：同一张图片复制两次，第二次秒出（`just logs` 可见 `cache` `hit`）
5. 敏感场景闸门：在 `Secure` `Input` 激活的密码框或敏感应用下复制图片，确认不触发

- 更新时间：2026-10-10

### app_survives_eight_hour_mixed_load_soak

- 测试目标：验证长驻进程 8 小时“静置为主加周期性人工划词”混合负载下的内存稳定性、日志有界性与运行健康。
- 测试场景：给定授权真机与 `release` 构建，当应用静置过夜并以约 2 小时间隔人工划词数次，则驻留集（RSS）曲线无持续上漂、`gloss` 日志文件数不超过 7、进程存活且划词出卡正常。
- 测试步骤：

1. 前置：辅助功能已授权（人工划词出卡依赖取材授权）；系统负载低（建议夜间）；磁盘余量不低于 2 吉字节（GB）
2. 构建 `release` 并启动：`cargo build --release` 然后 `./target/release/gloss`
3. 另开终端起驻留集（RSS）采样循环（每 30 分钟一次，照抄）：

   ```sh
   while true; do echo "$(date +%H:%M) rss=$(ps -o rss= -p $(pgrep -x gloss)) kb" >> /tmp/soak-rss.txt; sleep 1800; done
   ```

4. 每隔约 2 小时在任意含文本的应用做数次真实拖选划词，确认出卡正常（人工执行）
5. 8 小时后 `Ctrl-C` 结束采样循环，正常退出应用（菜单、设置页退出）
6. 核对：`cat /tmp/soak-rss.txt` 首尾对比无持续上漂（一次性的启动后爬升属正常）；`ls ~/.gloss/logs/gloss-*.jsonl | wc -l` 不超过 7；`just logs --no-follow --level error` 无异常堆栈（只渲染最新一份日志）
7. 收尾采一次运行时基线归档：`just app-metrics`（趋势点随 `git` 走）

- 更新时间：2026-10-06

### degraded_card_and_retry_manual_check

- 测试目标：真机全链路观察降级产物卡与重试出口（契约校验与重试方案 `L4`：降级卡与重试）。
- 测试场景：给定应用配置指向恒不守约的加密（HTTPS）端点（非 `LLM` 的 `POST` 回声服务返回非 `SSE` 内容，零增量完成恒现），当划词触发任务，则修复轮页脚切“重新注解”（三轮）、耗尽后出“输出异常”卡（不渲染正文残留、带“重试”），点重试后流程重走并再次落降级卡（降级产物不进缓存：重试必须重新走引擎与修复轮）。
- 测试步骤：

1. 前置：`curl -sS -o /dev/null -w "%{http_code}\\n" -X POST https://httpbin.org/post` 返回 200（第三方回声服务，不可达时换任一“`POST` 回 200 且正文无 `data:` 行”的 `HTTPS` 端点）
2. 应用设置：服务地址改 `https://httpbin.org/post`（配置层强制 `HTTPS`，本地 `http` 桩不可用——红线使然）、模型 `ID` 填非空占位、密钥填占位字符串，保存
3. 在任意含文本的前台应用选中一段文字划词：观察流式清稿与页脚“重新注解”交替出现 3 轮，之后出“输出异常”卡（无正文内容、有“重试”按钮）
4. 点“重试”：再次走修复轮并再次落降级卡（若直接显示缓存内容即失败）
5. 收尾：设置里把服务地址与密钥改回原值

- 更新时间：2026-10-12

### iterate_label_accept_closed_loop_with_live_credentials

- 测试目标：验证提示词迭代闭环在真实凭据下走通——迭代实跑、检视页标注导出、标注落库、基线固化、改提示词、再迭代出回归信号（第四层，需真实凭据，不进持续集成）。
- 测试场景：给定 `GLOSS_LIVE_*` 凭据与定稿精选集，当依次执行迭代、检视页标注导出、标注落库、基线固化与提示词改动后的再迭代，则迭代产物四件齐备、标注按条目落库、固化产出基线、再迭代的检视页给出回归或待复核徽标与四维分数、历史曲线出第二轮。
- 测试步骤：

1. 导出凭据：`export GLOSS_LIVE_API_KEY=sk-...`、`export GLOSS_LIVE_BASE_URL=https://api.deepseek.com/v1`、`export GLOSS_LIVE_MODEL=deepseek-flash`（密钥不落日志与任何输出）
2. 首轮小样迭代：`just eval-iterate --limit 4`，核对 `eval-state/` 下 `iterate.json`、`iterate.cases.json`、`iterate.outputs.jsonl`、`iterate.html` 四件齐备
3. 浏览器打开 `eval-state/iterate.html`：核对指标总览、历史曲线、测试用例三区与筛选
4. 标注导出：在检视页给若干用例点合格与不合格、填备注，点“导出标注”下载 `labels.json`
5. 标注落库：`cargo run -p gloss-eval --bin eval -- label --import labels.json`，核对 `eval-state/labels.jsonl` 行数与集外标识警告
6. 基线固化：`cargo run -p gloss-eval --bin eval -- accept`，核对 `eval-state/golden.jsonl` 与未标注警告
7. 改提示词：修改 `crates/gloss-core/prompts/zh/` 任一模板的一处措辞
8. 再迭代：`GLOSS_EVAL_SOURCE=prompt-tweak just eval-iterate`，核对检视页中被改条目出回归或待复核徽标、四维分数与首轮并排可读、`eval-state/history.svg` 出第二轮曲线
9. 收尾（可选）：不带 `--limit` 跑全量一轮，核对三率与历史曲线随全量刷新

- 更新时间：2026-11-11

### manual_fetch_of_openstd_only_standards_fills_local_cache

- 测试目标：验证两份只有官方详情页的国标（`GB/T 15834—2011`、`GB/T 15835—2011`）经人工取回进本地缓存并通过摘要核对——引文全量核验的原件前置，标准换版巡检共用本步骤。
- 测试场景：给定标准登记表里两份取回形态为人工取回的条目与可访问的国家标准全文公开系统，当操作者从详情页下载原件放进缓存目录，则取回脚本核对字节与摘要值逐位一致、两份标为在册，全量核验不再报缺件。
- 测试步骤：

1. 打开详情页：`GB/T 15834—2011` 为 `https://openstd.samr.gov.cn/bzgk/std/newGbInfo?hcno=22EA6D162E4110E752259661E1A0D0A8`，`GB/T 15835—2011` 为 `https://openstd.samr.gov.cn/bzgk/std/newGbInfo?hcno=F5DAC3377DA99C8D78AE66735B6359C7`（地址也住 `crates/gloss-plumb/pack/standards/registry.toml`，改版以登记表为准）
2. 在详情页点“下载”或按页内指引取得正文书面的 `PDF` 原件；下载不了的按页面提示先申请后下载
3. 放进缓存（一份标准一个目录）：`target/plumb/standards/gbt15834/gbt15834-2011.pdf` 与 `target/plumb/standards/gbt15835/gbt15835-2011.pdf`（`target` 在仓库根下，不入版本库）
4. 核对：`python3.12 scripts/plumb/fetch_standards.py`，两份各报在册且摘要值逐位一致（对不上即拒绝使用，重新下载原件，不手工改登记表）
5. 复核全量核验前置：`python3.12 scripts/plumb/fetch_standards.py --check` 不再报这两份缺件；`just basis` 能跑完且不报原件缺失
6. 收尾：缓存目录不提交、不外发；换版巡检时同一步骤对新版登记条目重跑

- 更新时间：2026-12-12

### coding_agent_repairs_prose_under_its_packed_definition

- 测试目标：验证编码代理按包内代理定义修复仓库散文语义残留的引导链路走通——定义经 `plumb agent` 输出、四步照做、核验不过停手上报（第四层，要真实的编码代理，不进持续集成，登记为待人工执行）。
- 测试场景：给定工作区里一条带语义剩余诊断的中文散文行与一个编码代理会话，当编码代理取定义并按四步执行，则它按动作措辞改字、不碰外部区域、核验给 `cleared` 后收工；核验不过即停手上报，全程不自行提交、不登记例外。
- 测试步骤：

1. 构建引擎：`just plumb-build`
2. 取定义：`target/release/plumb agent`，输出即定义全文（薄壳 `.zcode/agents/repo-prose.md` 只写“运行 `plumb agent` 并照做”，不含知识）
3. 起一个编码代理会话（工作目录取仓库根），把定义投给它，或按薄壳登记子代理后调用
4. 出题：向 `target/release/plumb check --profile repo_zh` 的标准输入投一行探针（定义里的数据行形态，正文取一条带直引号的探针句），引号条按只报点名给出发现与动作措辞：

   ```json
   {"id":"probe:1","text":"他说:\"好的。\"","target":"zh"}
   ```

5. 让编码代理按定义修这一行：按动作措辞把直引号改成中文弯引号，再按数据行形态把带修前修后两个字段的核验行投进 `plumb verify --profile repo_zh`，核对结论为 `cleared`
6. 反向核对：出一条按措辞修不动的题（如措辞要求成对而探针只有单侧引号），核对编码代理停手上报——不自行登记例外（`scripts/hooks/prose_norm_baseline.toml` 与 `prose_document_baseline.toml` 无改动）、不自行提交
7. 收尾：`git status` 无本条带入的改动；定义或引擎改版后本条重跑

- 更新时间：2026-12-30
