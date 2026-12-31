# justfile 决策记录

> 按符号锚定（不写行号，防漂移）。改到相关配方时同步更新本文件。
> 本文件随仓库跟踪（docs/comments/ 入库），文件内不留指向本文件的指针。

## coverage_min

- 2026-09-18 70 的来历：M3 分层测试（状态机抽出 + pipeline/popup 集成与 harness 测试）落地后总量实测 81%，先前 35 的临时值还账调回 70；本地 `just coverage` 与 CI 的 coverage job 共用同一判定。

## fmt-toml

- 2026-09-18 CI 的 tombi 钉 1.5.5，本地版本以接近为佳——版本差远了会出现本地绿、CI 红的格式判定漂移。

## lint-toml

- 2026-09-18 不带 --error-on-warnings 的缘由：根 Cargo.toml 现有 6 条“表格乱序”风格 warning 待整理；error 级（语法/schema 错误）仍会失败。

## miri

- 2026-09-18 只覆盖 gloss-core 纯逻辑层的原因：Miri 解释执行 MIR、无法执行 FFI，平台层（macOS 框架）与渲染层（wgpu/egui）跑不了。
- 2026-09-18 两处实测裁剪（2026-09-17）：`--skip cache:: / engine::`——moka 背后的 crossbeam-epoch 指针技巧在 Miri 的 Stacked Borrows 下报 UB（tree-borrows 更糟），凡经 MokaCache 的测试整体排除；`-Zmiri-disable-isolation`——放行 config 落盘类测试的文件/环境访问，内存 UB 检测不变。
- 2026-09-18 CI 的 sanitizers.yml 跑同一条配方；Miri 只随 nightly 发布、上游只对最新 nightly 测试，跑挂了先跟着升 nightly。
- 2026-09-19 第三处裁剪 `--skip file_writer_persists_lines_into_daily_file`：该测试断言“WorkerGuard drop（shutdown + join）后日志行已落盘”，语义本身确定，但 tracing-appender 的非阻塞 worker 线程在 Miri 解释执行 + libtest 并行下偶发不落盘——CI 实测约半数轮次以“文件内容为空”失败（8bda13c/5b43efc/bc57b29 三轮失败，4502ca0/d4c6745 等同代码轮次通过；本地单测 Miri 单线程复现不出）。疑似 worker 在 Miri 的 IO 转发下失败后 channel 断开、shutdown send 失败跳过 join，无法从外部观测确认。与 crossbeam-epoch 裁剪同一先例：上游组件在 Miri 下不可靠即裁剪并记录；该测试在常规测试（非 Miri）里保持全绿，刷盘契约的覆盖不丢失。
- 2026-11-18 跳过面再收窄（重构方案 C3 第二步）：`--skip engine::llm::` 删除——传输适配器组随传输分包（gloss-llm）迁出核心库，核心库的跳过面只剩确需异步运行时的三组（`engine::tests::`、`classify::tests::`、`file_writer_persists_lines_into_daily_file`）；配方追加传输分包的第二段，只跑流式解码纯逻辑组（`openai::sse::tests`，按名过滤）——上一步挣到的纯字节解码未定义行为检查随文件迁出核心库后，在这里保住同等的覆盖面。
- 2026-11-11 跳过面收窄（重构方案 C3 第一步）：`--skip cache::` 删除——任务缓存站点已迁 gloss-app、核心库无 `cache` 模块，该过滤在测试集匹配零条目（moka/crossbeam-epoch 的原始动机随之失效）；`--skip engine::` 整组收窄为真正触及网络或运行时的三个组——`engine::llm::`（传输适配器组：tokio 运行时加 reqwest 类型，构建 `reqwest::Client` 的真机用例亦在此组）、`engine::tests::`（编排组）、`classify::tests::`（分类组），纯字节处理的 `engine::sse::`（17 例）由此进入 Miri，这是本步的收益。
- 2026-11-11 收窄依据的实测新事实：tokio 1.54 的 `#[tokio::test]` 建 current-thread 运行时即急切创建 IO 驱动，mio 调 `kqueue`，而 Miri 无 macOS 的 kqueue shim（Linux 的 `epoll` 有）——凡 `#[tokio::test]` 组在本机（macOS）Miri 下必报 "can't call foreign function kqueue"。classify 组从未被旧配方跳过，故旧配方长期是 CI（Linux）绿、本地 macOS 红（在 classify 首个用例处中止），本次实跑复现后按运行时组统一收窄，配方在两个平台判定一致。
- 2026-11-11 配方加 `--lib` 限定库目标：集成目标 stubs_behavior 的 6 个 tokio 用例是顶层裸名（libtest 不带目标名前缀），无法按组过滤，该目标整体退出 Miri 面——其中 2 个纯测试是测试支撑桩（MemoryConfigStore）的验收，生产面 UB 检查集中在库目标，此代价随收窄一并接受；库目标内新增运行时用例落入既有组则自动被组级过滤覆盖。CI（Linux）侧 classify 组与 stubs 目标退出 Miri 面（此前在 epoll shim 下在跑），常规测试（非 Miri）覆盖不变，UB 检查面的这一收窄随 C3 第二步（gloss-llm 分包迁配方）再评估。
- 2026-12-04 跳过面再加两处（轻量形式化方法方案 P2）：核心库性质组 `schema::prop::` 与 `guard::prop::`——proptest 在解释执行下逐样例放大约三个量级，256 例样组实测近 6 分钟（`PROPTEST_CASES=4` 实测 353 秒），超出整个 Miri 段的既有预算，按“上游组件在 Miri 下不可靠或超预算即裁剪并记录”的先例跳过；性质组的内存安全面与生产实现同源、由传输分包段（其按名过滤不含性质组——传输侧性质组本就不在过滤面）与常规测试覆盖。传输分包段按名过滤 `openai::sse::tests`，性质组天然不在面内，配方未改。

## prop（2026-12-04，轻量形式化方法方案 P2；评审整改同日）

- 性质测试快速入口：只跑承载性质组的纯逻辑分包库目标
  （`cargo test -p gloss-core -p gloss-llm --lib -- prop::`），不跑全工作区——
  全工作区面在无界面系统（Linux 夜间作业）不可编译（`gloss-platform::bootstrap`
  门控在 macOS/Windows），且根包两个 `harness = false` 自检目标（overlay/startup）
  不带运行器的名称过滤，传 `prop::` 也会整场运行第三层图形自检；后续其他纯逻辑
  分包新增性质组时在此追加 `-p`。
- 样例数经配方参数透传给环境变量 `PROPTEST_CASES`，缺省取定标变量
  （`prop cases=prop_cases:`，参数缺省值引用变量不加引号）——评审发现的插值坑：
  `{{prop_cases}}` 写在 `if` 表达式的字符串字面量里或参数缺省的引号里都不插值，
  只是普通文本，会以非法环境变量值一路传给 proptest 并被静默回退到内置缺省；
  字面量处必须用 `+` 拼接（见 `test` 配方）。缺省 256 与 `test`/`test-shared`
  配方同源，全仓只有一处定标数字；夜间扩样以参数传 20000，持续集成（CI）不另设
  独立性质作业，性质随 `just test` 进测试矩阵。
- 失败样例由 proptest 自动持久化到各包 `proptest-regressions/`，入库即回放路径；落点
  按“从源文件向上找到包根（`lib.rs`/`main.rs` 所在目录）再平行展开”推导，实测为
  `crates/<包>/proptest-regressions/<相对路径>.txt`。

## fuzz（2026-12-04，轻量形式化方法方案 P2）

- 模糊测试入口走独立工作区 `fuzz/`（cargo-fuzz 体例，`[workspace]` 自挂防误并入主
  工作区，`[package.metadata]` 的 `cargo-fuzz = true` 是工具的识别标记，缺它拒绝运行）；
  正常构建、静态检查与完整质量门禁（`just check`）都不触及，依赖只在该清单。
- 语料逐字节保真：仓库换行归一会剥掉种子里的回车字节，`.gitattributes` 对
  `fuzz/corpus/**` 关闭文本处理（`-text`）；种子带 `seed_` 前缀随仓跟踪，覆盖
  `\r\n` 剥离、未终结尾巴丢弃与“完整无换行末行在 `finish()` 吐出增量”三支。
- 每目标固定时长预算经参数透传给 libFuzzer 的 `--max_total_time`，缺省 600 秒；崩溃
  工件目录（`fuzz/artifacts`、`fuzz/coverage`、`fuzz/target`）与语料目录的运行新增样本
  （哈希名）已忽略，种子（`seed_` 前缀）随仓跟踪，最小化后的崩溃沉淀为常规第一层（L1）
  单元测试随仓提交。工具自装：`cargo install cargo-fuzz`，运行需夜间工具链（清理器与
  覆盖率旗标都是 `-Z` 面）；夜间作业跑系统（Linux）运行器。本机（macOS）实测：插桩
  目标在开发档（`--dev`）正常链接并跑通（语料有新增样本为证），发布档链接崩溃——
  旧版苹果链接器（ld64-609）在死代码消除（`-dead_strip`）路径报
  `_mode == modeFinalAddress` 断言，属本机链接器缺陷非目标缺陷；本机长期运行加 `--dev`，
  发布档插桩以夜间作业为准。
- 目标源以路径属性并入传输分包生产源文件（与基准、共享测试桩同源机制，`#[path]`
  相对目标文件所在目录），测到的与线上跑的是同一份源码。

## model（2026-12-04，轻量形式化方法方案 P3）

- 序列穷举快速入口只跑应用包单一集成目标（`cargo test -p gloss-app --test
  model_conformance`）：穷举驱动器与不变量判据都在该目标内，纯进程内逻辑不涉其他
  分包；不用 `-p gloss-app` 全量以免连带该包其余目标。持续集成（CI）不另设独立
  作业——该目标随 `just test` 与 `just test-shared` 的全工作区面进测试矩阵，配方
  只是本地快速入口（与 `prop` 同口径）。
- 停损与降级口径落在配方头注释（状态数或墙钟超阈值即自动降级为深度 6 加固定种子
  深游走）：这是配方的运行行为而非测试的验收语义，改口径即改配方；判据对应的
  不变量陈述与注入检出验收归测试记录文件与书面证据记录，两处不同源。
- 深度 8 全枚举墙钟低于 60 秒是开发与评审期的度量口径，不进测试断言（计时断言
  不进普通测试），配方本身不判罚墙钟。

## precommit

- 2026-09-18 不含 test：测试由 CI 跑，本地提交不必等编译测试。
- 2026-10-25 重组为 `text-gates + lint`（PR-S2）：依赖经中间配方垒叠，不再平铺手抄十二个配方名；集合与旧清单相同（约束、文档引用、行为清单、文案表、注释纪律、五条格式检查、Clippy、密钥扫描），只把成本最低的密钥扫描提到最前——密钥问题不再等全量跑完才暴露。

## text-gates（2026-10-25，PR-S2）

- 纯文本门禁组合：六条纯文本配方（secrets、agents-doc、test-bdd、constraints、i18n、comments）加五条工具格式配方（fmt、fmt-py、lint-py、fmt-toml、lint-toml），密钥扫描前置。
- `fmt` 归文本层的缘由：cargo fmt 只解析语法树不编译、秒级——把它留在编译层会让无源码提交走全套编译链；归入文本层保 precommit 组合对现状只增不减（旧 precommit 本就含 fmt）。
- just 依赖按声明序串行执行，配方的先后即成本序；此配方是内部中间层，不进 AGENTS.md 常用命令节。

## hooks-test（2026-10-25，PR-S2）

- 检查器单测入口：`{{py}} -m pytest scripts/hooks .zcode/hooks -q` 目录发现——比 CI 逐作业点名单文件更能防新测试文件漏跑；`.zcode/hooks` 现无测试文件，pytest 目录发现对空目录收零条不报错。
- 进 `check` 不进 `precommit`：单测非秒级，提交钩子不加这份等待。
- 2026-11-28 发现面收口为全树（脚本重构 PR-1）：配方改为 `{{py}} -m pytest scripts .zcode/hooks -q`，版本库跟踪的 36 份 `*_test.py` 全数自动进发现面，含 release 桶三份 28 例——其中 `package_zip_test.py` 在此之前未进任何持续集成；发布工作流两处逐文件枚举同步替换为本配方，本地、纯文本门禁作业与发布腿共用同一入口，新测试文件零登记动作。2026-10-25 条目的两处表述随之过期：其一，“比 CI 逐作业点名单文件更能防漏跑”的对比基础消失，防漏跑改由全树发现面本身承载；其二，“`.zcode/hooks` 现无测试文件”不再成立，`check_pr_title_test.py` 在册。

## check

- 2026-10-25 重组为 `precommit + hooks-test + test`（PR-S2）：比旧清单净增检查器单测，其余集合不变；AGENTS.md 常用命令节描述同步。

## py 变量（2026-10-25，PR-S2）

- `py := "python3"`：全部脚本配方经此变量调用，统一“./x.py 直调”与“python3 x.py”两种形态；解释器升级（本地 3.8 → 3.12）时只翻这一处。连带效果：justfile 不再按路径直调任何脚本，install_hooks.py 的执行位清单随之缩到仍被按路径直调的文件（钩子两件＋工作流直调的提交信息与发布、性能脚本）。
- 2026-10-25 翻到 `python3.12`（PR-P2）：消除本地系统 3.8 与远端 3.12 的判定分叉，注释门禁实测提速约四成；入口名与版本清单的解释器下限同值，环境初始化按下限同名派生校验（见 setup_dev_comment.md）。`.zcode/config.json` 的钩子解释器调用随同翻名，避免第三处分叉。

## selftest-report

- 2026-09-21 commit 由配方注入（`git rev-parse`）而不是测试进程自己 spawn git 的原因：测试保持“只读环境变量”契约，也避免非 git 环境里测试行为分叉；out 落 target/perf/ 缺省值，随 cargo clean 一起清掉，长期趋势文件应由使用方指定仓库外路径保存。
- 2026-10-07 改造为 wrapper（T3）：GLOSS_PERF_OUT 文件导出废除，配方改为调 scripts/perf/selftest_wrapper.py 跑双自检（overlay + startup）、从 stderr 提取结构化信号行并外部轮询完整 RSS 曲线，落 target/perf/selftest.jsonl（决策细节见 selftest_wrapper.py_comment.md）。commit 注入改由 wrapper 执行，2026-09-21 的“测试只读环境变量”契约不变；out 缺省值随 cargo clean 清掉的口径不变。

## package-macos

- 2026-09-18 ad-hoc 签名免费可跑，用户首次打开需右键 → 打开；上 Developer ID 后把 `codesign -` 换成正式身份并接 notarytool。

## agents-doc

- 2026-09-18 为什么有这道门禁：指令文件是唯一会被逐次加载的文档，它描述的世界一旦过期，代理就照着错的信息干活。

## bench

- 2026-09-19 按名选取（cargo bench --bench core）的缘由：根包将来若有第二个 bench 目标（如自检类迁入），按名选取保证 just bench 恒等于“量化热点”这一件事；本地量化配方，不进任何 CI workflow（2026-09-20 按评审核实全部 workflow 后修正：先前误写“CI 上只跑不判趋势”）。
- 2026-09-21 基线工作流：bench 每次存滚动基线 last（--save-baseline），criterion 默认行为保持“对照上一次运行”；命名基线作审计锚点（bench-save，如在干净 main 上存 main），bench-check 用 --baseline 指名对照。基线只落在本机 target/，不进 git 也不进 CI——跨机器与跨负载的数字会互相污染，趋势对照只认同机同环境的历史数据（AGENTS.md 测试节）。
- 2026-09-21 对照判定不设退出码：bench-check 与 bench-summary 的“回归/改善”只作量化参考，判定列口径见 bench-summary.py_comment.md；不把它接进 precommit/CI，与“基准是量化工具不是门禁”同一口径。
- 2026-11-20 六个热点基准回迁根包 benches/ 目录后配方收敛：bench/bench-save/bench-check 从三包各一条收敛为 `-p gloss` 单条，显式 `--bench` 清单保留五个墙钟目标（与原三包合计覆盖一致，按名选取的缘由沿用 2026-09-19 条），clone-bench 改 `-p gloss --bench clone`。

## clone-stats / clone-baseline / clone-check

- 2026-10-05 放 dev 桶 bench-summary 旁：同为度量/审计类配方；统计口径与判定细节见 clone-stats.py_comment.md。
- 2026-10-05 与 bench 基线分居两处的缘由：基准数字跨机器不可比，基线只落本机 target/；clone 计数是文本确定值，跨机器可比，基线随 git 走（scripts/baselines/），变更走 PR 审查。
- 2026-10-05 clone-check 有退出码（上升即 1）但不进 precommit/CI：退出码供改动者自查与将来按需接线，是否收紧留给后续决定。

## 删除 changelog / changelog-preview 配方（2026-09-30）

- 缘由：发版说明改以 GitHub Releases 页为**唯一来源**（用户决定），仓库不再
  维护 CHANGELOG.md 文件——本地再生成一份与 Release 页构成双源，必然漂移。
  cliff.toml 保留（它只是渲染模板，CI 打 tag 后以 `git cliff --latest` 渲染
  当前 tag 的一节作 Release 正文，见 release_comment.md）。
- 2026-10-05 `clone-bench` 与 `bench` 分立而机制同源：两个 bench 目标的测量量不同
  （clone 基准是自定义分配计数，core 基准是墙钟），criterion 的滚动基线 last 按
  基准目录各自独立，互不污染；clone-baseline 的性能段从 criterion 的 new/ 结果
  读取（与 bench-summary.py 同一路径约定），`just clone-bench` 不跑时基线退化为
  纯计数并提示。
- 2026-10-05（归拢）性能脚本与数据集中 `scripts/perf/`，配方随路径调整；
  clone-baseline/clone-chart 两配方折叠为 `perf-baseline`（clone 基线 + core
  快照 + 双图重绘一条链），clone-check 保留专名——它是带判罚语义的入口，
  与“只重建”的 perf-baseline 分开；bench-summary 移位不改名（AGENTS.md
  引用的是配方名）。
- 2026-10-05（PR #109 审查）perf-baseline 注释补“clone 侧需先跑 just
  clone-bench”：链首 write 有降级防护，但前置条件写在入口注释才拦得住人；
  core 侧同款说明先前已有。

## 2026-10-07 新增 profile-run / profile-cpu（P3-1 火焰图配方）

- 采样工具选型：samply 与 cargo-flamegraph 本机都未装（零安装约束），落 macOS
  自带 `/usr/bin/sample`——样本报告即调用树，渲染由 profile_cpu.py 内置 SVG
  输出，不引任何第三方依赖。samply 留作后续可选增强，不进门禁也不进 precommit。
- profile-run 与 profile-cpu 分立：剖析对象必须带符号，而 release
  `strip=true` 采出来全是 `???`；profile-run 负责以 profiling 配置启动带符号
  实例，profile-cpu 只管“采样 + 渲染”，对什么实例在跑保持中立（--pid 可指）。
- `profile-cpu pid="" duration="10"`：pid 空串传给脚本由脚本侧回落 pgrep，
  不在 justfile 里做条件拼接（保持配方单行）。

## 2026-10-06 flame / flame-startup 替代 profile-cpu（P4-1，profile_cpu.py 删除）

- 用户决定换 cargo-flamegraph 全家（inferno 折叠/渲染 + dtrace 采样），
  profile_cpu.py 的 239 行自研解析/SVG 渲染随之删除。crates.io 包名是
  `flamegraph`（装的二进制才叫 cargo-flamegraph），setup-dev 提示按包名写。
- `flame`（attach）与 `flame-startup`（launch）分立：cargo-flamegraph 不支持
  attach 到既有 pid，attach 交给 scripts/perf/flamegraph.py（dtrace 采集 +
  inferno 链），launch 交给 cargo-flamegraph 本体；两者覆盖的采样窗口互补，
  缘由详见 flamegraph.py_comment.md。
- `flame-startup` 带 `--root`：flamegraph 0.6.14 源码确认 macOS 的 dtrace
  只在显式传 `--root` 时才包 sudo——不传则以无权限直接失败；`--root` 只
  提权 dtrace 进程，gloss 本体仍以普通用户运行，AX/TCC 授权不受影响
  （整条命令跑 sudo 会让构建产物变 root 属主，不可取）。cargo-flamegraph
  无 --timeout（--help 实证），launch 采样持续到目标退出，注释写明
  “采完退出 gloss 即出图”。
- dtrace 采样需 root：`flame` 在交互终端跑（sudo 提示输密码），无人值守
  环境走失败分支给指引——这是相对 sample 方案多出的成本，接受（用户决策）。
- 2026-10-07（P3-3）新增 `size-report`：与 profile-run/profile-cpu 同款
  分立思路——节级任何产物都能跑（strip 不影响 size -m），符号级需要未
  strip 产物（profiling/dev），脚本内检测符号表并就地提示，不在配方层分叉。

## 2026-10-08 perf-baseline / perf-chart / app-metrics / clone-check 重配线（T6）

- perf-baseline 三段旧链（clone-stats --write → bench-baseline.py → perf-history.py）收敛为
  perf-collect → perf-chart 两步：按源格式搬运链已随 T2 删除，配方只保留“聚合本地产物为一个
  趋势点 + 重绘派生视图”；入口注释列各源前置配方（clone-bench / bench / selftest-report /
  app-metrics），某源缺席对应指标整体跳过、不判罚（collector 的缺源即缺段语义）。
- 新增 perf-chart 配方：只重绘三张趋势 SVG，不与采集绑死——图表是 history 的确定性派生视图，
  数据修订或脚本修复后可单独重绘，重绘本身不产生数据。
- app-metrics 链尾从 perf-history/perf-chart 换成 perf-collect/perf-chart：app 采样产物是
  target/ 本地 v2 片段不入库，入库路径唯一经 collector（不留绕过采集直写图表的暗道）。
- clone-check 注释改指 history 最新点基线并注明前置（clone-bench + perf-baseline）：旧注释的
  “core 墙钟仅记录不判罚”描述的是已删除的旧对照行为，clone-check 自 T2 起只对照 clone 三项。

## fmt-md / fmt-md-fix / lint-md

- 2026-10-26 新增三条标记语言（Markdown）配方（排版工具 rumdl）：文档结构与排版
  （标题递进、重名标题、围栏闭合、空行、列表、表格）从注释门禁的结构三罚移交工具
  强制，工具侧可自动修复是主因；受检面为版本库跟踪的全部 `.md`（`git ls-files`
  圈定，与 fmt-toml 同构），提示词目录按用户决策一并进排版面。
- 关闭的两条规则（`MD013` 行长、`MD041` 首行一级标题）缘由住 rumdl.toml 注释与
  rumdl_comment.md：中文无空格折行行长无意义；提示词与拉取请求模板首行非标题是
  有意为之。
- text-gates 组合从五条工具格式检查扩到七条（fmt-md、lint-md 入列）：提交钩子与
  CI 钩子工作流经组合配方自动覆盖，不另设旁路。

## text-gates（并轨入口）

- 2026-10-26 成员变更：`fmt-md`、`lint-md` 入列，七条工具格式检查；六条纯文本
  门禁成员不变。
- 2026-11-21 成员变更（克隆治理 G2）：`duplicates` 并入纯文本门禁（经
  `text-gates-merged` 的 GATES 元组），六条改七条；precommit 与提交钩子随组
  合配方自动覆盖，存量经基线登记放行、新增零容忍。

## pr-lint / pr-lint-draft

- 2026-10-31 两配方分立而判罚单点同源（收口计划阶段 4）：都只经
  check_pr_prose.py 判定，与钩子工作流的 PR content check 同一脚本，不复制判
  罚口径；脚本形参正文在前、标题在后，配方签名按计划为标题在前、正文在后，
  参数序翻译落在配方体内。拆两个入口而不给 pr-lint 加开关，是两个入口语义
  各自单一——pr-lint 面向已存在的线上 PR 全量复检（经 gh pr view 取标题与
  正文），pr-lint-draft 面向创建前的草稿文件，互不掺条件。
- 2026-10-31 pr-lint-draft 定位是本地软闸：git 钩子覆盖不到 `gh pr create`
  动作，创建前拦截只能靠流程约定加工具，红灯不拦提交；CI 侧 PR content
  check 已是必需检查，作硬闸兜底。软闸定位写进配方注释，创建流程（起草 →
  预检 → 创建 → 复检）的 AGENTS.md 登记归收口计划阶段 6，不在阶段 4 提前改。
- 2026-10-31 参数序按计划签名标题在前、正文在后，配方体内按脚本形参翻译成
  正文在前；与 CI 同款违规清单的等价性由 check_pr_prose_test.py 的配方契约
  测试锁定（字节级对齐直调输出），防参数序翻转这类无其他测试能暴露的错。

## default（自检速查行，2026-10-31）

- 两档自检分工（precommit 快回路、check 全量）此前只住在文件头注释与桶结构
  里，`just --list` 的平铺输出看不到文件头——agent 与新人最常卡的是“改完代码
  按什么顺序跑哪些命令”。把速查放进默认输出而非另写文档：索引输出即第一
  入口，命令自描述优先。

## coverage / coverage-check / audit / deny / miri（CI 必跑标注，2026-10-31）

- 五条配方注释统一补时机。实跑清单核实：ci.yml 调 `just coverage`、
  `just audit`、`just deny`，sanitizers.yml 调 `just miri`；coverage-check
  不在任何工作流调用清单，只补“本地按需”。
- 缘由：编译门禁桶的桶头“本地与持续集成共用同一配方”说的是配方复用，不
  回答“哪些在提交回路里”；`just --list` 按字母序平铺、桶结构不可见，
  precommit 与 check 的依赖组合才是提交回路的成员清单。注释自带时机让每条
  配方可独立纠偏，agent 不会把慢门禁当成提交前必跑。

## install-hooks（关系注明，2026-10-31）

- setup_dev.py 收尾经 `just install-hooks` 装钩子，setup 即包含本步；配方
  保留供单独补装——chmod 与 git config 均幂等，可重复运行。两条入口并存时
  agent 需要知道该跑哪个，注释写明包含关系消歧，不合并入口（保留最小动作
  单元）。

## profile-run（退出语义，2026-10-31）

- 行尾 `&` 让配方随即以退出码 0 返回，应用是否存活与退出码脱钩；agent 拿到
  绿色退出码易误判“验证完成”。注释补“配方随即返回，应用存活与日志经日志
  跟随（logs）观察”，验证语义交给日志而不是退出码。

## 测试配方按目标分派（2026-11-05，Windows 移植 P1）

- `test` 按目标分派：系统（macOS）保持全量原样；系统（Windows）转 `test-shared`——第三层（L3）双自检在托管系统（Windows）运行器的图形可行性未实测，暂不进必跑面（决策见 ci_comment.md）。
- `test-shared` 两条命令：全工作区排除根包（避开第三层自检目标），再单独补跑根包测试桩（日志目录的系统（Windows）分支只有这里测得到）；根包无库目标，无文档测试可跑。

## 测试配方按有无显示服务分流（2026-12-27，Linux 移植 M0-08）

- `test` 分派从两分支扩为三分支：系统（macOS）与系统（Windows）两臂行为不变
  （前者全量、后者共享面）；系统（Linux）按有无显示服务分流——显示服务环境
  变量（`DISPLAY` 或 `WAYLAND_DISPLAY`）任一在即走全量（第三层（L3）双自检
  经无头软件渲染可行，先行验证已落实），双缺则退共享面，无显示服务的宿主
  不再红在窗口创建。
- 探测住 `test_by_display` 变量：分支选择留给 shell 执行期，配方求值期只选出
  整条探测语句（`--dry-run` 恒打印整句，两分支不可预演）；插值坑沿用 prop 节
  结论——变量进字符串字面量不插值，以 `+` 拼接。
- `test-shared` 注释同步：第三层（L3）双自检暂不进系统（Windows）与系统
  （Linux）的持续集成腿，并入归宿随移植方案的收尾里程碑落定。

## check-win（2026-11-11）

- 本机交叉检查系统（Windows）目标的调研定案落配方：可行性判据是交叉检查工具（cargo-xwin）对 `x86_64-pc-windows-msvc` 跑通 `cargo check -p gloss-platform`，即它承担加密库（ring）的 C 构建——`cc` 的唯一构建期依赖方是 ring（`cargo tree -p gloss-platform --target x86_64-pc-windows-msvc -i cc -e build,normal` 实证）。2026-11-11 实测通过：`cargo xwin check` 全绿（3m21s），ring 的 C 对象与静态库在目标产物目录产出，构建脚本输出确认 `CC=clang-cl`。
- 落**本地开发与构建**桶而非编译门禁桶：配方只作本地自检，不进任何工作流——系统（Windows）作业有真机执行器（lint-windows 与测试矩阵），跨检只是缩短触及 windows/ 改动的本地往返，真机门禁地位不变（配方注释同句注明）。
- 前置：rustup 目标 `x86_64-pc-windows-msvc` 与 cargo-xwin 预装（环境初始化不校验，缺件时配方即报错）；SDK/CRT 缓存约 1.4GiB 落在用户缓存目录（cargo-xwin 自动下载），不进版本库；只检 gloss-platform 及其依赖——平台层收敛的改动面在平台层包内，够用。

## duplicates / dup-report / dup-triage（克隆门禁与观察，2026-11-21）

- 三配方随克隆治理 G1 落地（方案：代码克隆治理方案），G2 起 `duplicates` 判罚模式并进 `text-gates-merged`，提交钩子与持续集成同跑；桶头注释同步（先“后续拉取请求并轨”后“已并轨”，防表述过期）。
- 命名避让：`clone-check`、`clone-bench` 已被内存分配基线占用（见上文 clone-stats 节），判罚配方取 `duplicates`，与质量条目总表的强制方式列同名。
- `duplicates *args` 透传参数：追加 `doctor` 关键词即基线体检（`--fix` 一键清理陈旧条目），判罚与体检共用一个入口；`dup-report` 观察线宽（60）只看数字不判罚，`dup-triage` 按克隆对出判定任务包供代理判定，两者都只本地按需。

## miri（规范分包暂不在册，2026-12-14）

- 3.1 评审轮起规范分包（gloss-plumb）暂不在 Miri 名册：字段族一百六十三条随迁
  入批次扩容后，分包库在解释工具链下的编译与嵌入面装载双双超出持续集成作业
  预算——同一提交的 Miri 作业连续两个批次超三小时无产出，主分支同一作业四十
  五分钟收尾，零伪证信号也零进度（本地对照同一提交同样原地空转，编译产物零
  增长）。恢复在册的归口是规范分包基建批次：查清编译与装载的放大量级，按预
  算重排（分件编译、嵌入面瘦身或差分抽测），再以同口径回填。
- 在册豁免期间规范分包纯逻辑的未定义行为证据不留空位：千条用例的差分语料
  在普通构建下全绿守行为面，纯函数守卫经有界证明配方随夜间作业逐批纳证；
  核心库与传输分包的在册覆盖与跳过口径不变。

## plumb-build

- 2026-12-18 新配方（工作包 6.1）：文本门禁配方开头构建规范引擎二进制（发布版）一次，之后各门禁脚本直调二进制——新鲜度由配方保证，不逐门禁套构建层（设计方案 6.5 实测一次无变化的包装约两秒，五个作业并起来是纯浪费）；构建发布版对齐客户端定位次序（发布版优先），陈旧发布版才不会盖过新鲜开发版；二进制版本随工作区提交，本地与远端判定天然一致，不进工具钉版清单。
- 2026-12-18 语料工具链配方改依赖本配方并改走发布版产物：同一构建单点，两处不再各写一条构建命令；语料脚本经旗标显式透传发布版二进制路径（原先透传开发版——依赖构建配方后开发版不再被该配方构建，路径不同步会在新克隆上找空），生成侧只受更快不受判定影响。
- 2026-12-18 提交前门禁随文本门禁组合多一步构建：缓存命中秒级，未命中首跑付全量编译属正常。
- 2026-12-18 构建时间实测登记（工作包 6.5，批六验收项）：共享增量目标目录上包数据变更后的发布版重建 0.93 秒；无缓存的独立目标目录首次全量构建 3 分 25 秒——缓存命中与否是两态，登记两态各一数，缓存命中态符合秒级设计口径。

## kani 配方增谓词骨架（工作包 7.2）

- 2026-12-20 证明配方与分发增序列重复谓词骨架（predicate）：与区间调度、应
  用回放同形态（无特性开关、无解界参数），夜间矩阵同步加作业；`all` 聚合与
  未知骨架名报错清单同步。

## 删除 plumb-diff / plumb-doc-diff 配方（工作包 10.1，2026-12-21）

- 缘由：迁移收官，语料与文档差分预言（工作包 3.7、7.3 的迁移期配方）随
  脚手架一并退役——脚本与归因清单（`scripts/plumb/` 下六件）删除，规范
  工作区两处差分驱动（等价面所在）删除后工作区归档只读；归因叙述在
  norm_divergence_ledger 记录续存。常驻配方（plumb-build、plumb-corpus、
  facts-compat、facts-variants、basis、prose-fix）不受影响。

## kani 缺省聚合按降级条款收缩（工作包 10.1，2026-12-22）

- 区间调度（schedule）与应用回放（apply-replay）按夜间证明作业的既定降级
  判定（十五分钟预算内连续两次超时即降级为手动配方）移出缺省聚合：两者自
  引入起夜间作业连续四轮（12-15 至 12-18）都在预算整被取消，远超降级线；
  本地限内收缩尝试（条数具体化、定长数组、换解器）亦不收敛，证据随两具骨
  架的记录文件。缺省聚合（all）与夜间矩阵同步收缩为措辞截断、缓存键、序
  列重复谓词三具；两具降级骨架的配方名与单具命令保留作手动恢复入口，与行
  切分（sse）先例同款。

## 火焰图配方注明宿主面（2026-12-27，Linux 移植 M0-09）

- `flame` 与 `flame-startup` 的注释补注采样底座（提权跟踪采样 dtrace）仅系统
  （macOS）在册可用——两条配方的采样链都落在该采样器上，其余宿主不适用；测试配方
  的显示服务分流与共享面注释已随持续集成批次落地，本批只补宿主注记。

## package-linux 与 gen-manifest 注释（2026-12-31，Linux 移植 M3-02）

- 新增 `package-linux`：发布构建出裸可执行文件后压缩成便携压缩包（zip），产物落构建目录
  （构建产物目录经 `CARGO_TARGET_DIR` 缺省回退，与 `plumb-corpus` 同款透传），形态照系统
  （Windows）的平铺载荷——自更新的载荷定位按可执行文件名搜索，包根平铺即最小形态；旁置
  动态库按 `so` 扩展名识别（`--sidecar-ext so`），发布构建零旁置动态库，名单恒空，杂散
  文件显式报错不打包。配方不含冒烟——冒烟按 `package-macos` 先例单列（`smoke-app`）。
- `gen-manifest` 的注释补产物矩阵：系统（Windows）与系统（Linux）只要压缩包，镜像
  （dmg）仅系统（macOS）平台携带；矩阵单点在 `gen_manifest.py` 的发布矩阵（见其记录
  文件），配方注释只同步交产物口径。

## package-linux 配方随包桌面入口图标（2026-12-31，Linux 移植 M3-04）

- `package-linux` 的打包调用补 `--icon assets/icons/gloss-icon-256.png`：图标梯
  最大档随便携压缩包携带（包内名 `gloss.png`），桌面入口指向与可执行文件同目
  录的该位图——便携压缩包即安装形态，图标不随包则入口恒退回主题图标名，用户
  可见的降级。配方注释同步随包口径；发布工作流的系统（Linux）打包步传同一旗
  标（见 release 工作流的记录文件），两调用面同源。
- 系统（Windows）与系统（macOS）的打包调用零旗标不变，载荷面不变。

## test-shared 归宿收口（2026-12-31，Linux 移植 M4-01）

- `test-shared` 注释刷新：第三层（L3）双自检的持续集成归宿收口——暂不进系
  统（Windows）腿；系统（Linux）腿换跑全量配方（工作流在无头显示服务下调
  `test`，显示服务环境变量在即走全量臂），本配方成为其无显示服务环境的全
  量口径。配方体零改动，只同步注释；系统（Windows）腿的归宿仍随托管运行器
  图形可行性实测落定（见 ci 工作流的记录文件）。
