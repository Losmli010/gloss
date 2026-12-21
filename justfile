# 应用（Gloss）的命令入口
# 本地开发与持续集成共用同一套命令，保证行为一致；配方按用途分桶组织，
# 与脚本目录及工作流目录同构：本地开发与构建、需要编译的质量门禁、发布链、
# 提交前同款的纯文本检查。列出全部配方看默认目标。

# ---- 全局默认值 ----
set shell := ["bash", "-uc"]

# 默认目标：打印自检速查并列出全部配方
default:
    @echo "自检快回路: just precommit   交付前全量: just check   流程与规则: AGENTS.md"
    @just --list

# 行覆盖率下限：低于即失败（本地与持续集成共用同一判定）
coverage_min := "70"

# 性质测试样例数定标：配方、全量测试与持续集成同值，夜间扩样经配方参数翻倍数
prop_cases := "256"

# 门禁解释器入口：全部脚本配方经此变量调用，解释器升级只翻这一处
py := "python3.12"

# ---- 本地开发与构建 ----

# 运行开发版
run:
    cargo run

# 监听文件变化自动重编译运行，需要文件监听工具（cargo-watch）
watch:
    cargo watch -x run

# 打印日志目录
logs-dir:
    @echo "${HOME}/.gloss/logs"

# 跟随最新日志文件，按键退出
logs *args:
    @{{py}} scripts/dev/gloss-logs.py {{args}}

# 本地预览站点；同源缺更新清单时，页面走发布托管降级路径
site-preview port="8137":
    {{py}} -m http.server {{port}} --directory web

# 调试构建整个工作区
build:
    cargo build --workspace

# 指定目标三元组构建（持续集成构建矩阵用）
build-target target:
    cargo build --workspace --target {{target}}

# 本机交叉检查系统（Windows）目标：交叉检查工具（cargo-xwin）承担加密库（ring）的语言（C）构建并让检查通过，供触及系统（Windows）代码的任务本地自检，持续集成的系统（Windows）作业仍是最终门禁
check-win:
    cargo xwin check -p gloss-platform --target x86_64-pc-windows-msvc

# 发布优化构建
build-release:
    cargo build --release

# 清理构建产物
clean:
    cargo clean

# 列出依赖树
deps:
    cargo tree

# 引文全量核验：规范工作区在册时对着原件逐条核依据并写回核验记录，缺件按取回脚本与人工取回步骤补齐
basis:
    {{py}} scripts/hooks/check_basis.py --full

# 兼容汉字事实表复算：按统一码兼容分解重算入库表并逐字节比对，不一致即红；解释器统一码版本与表钉版本不符即红（表随统一码大版本复核的信号）
facts-compat:
    {{py}} scripts/plumb/facts_compat.py

# 异形词事实表复算：对着在册整理表的文本工作件重算入库表并逐字节比对，不一致即红；原件缺席或摘要不符按取回指引失败
facts-variants:
    {{py}} scripts/plumb/facts_variants.py

# 仓库文档机械修复（可选配方，显式选择，不进门禁）：受检面文档逐行送规范引擎的修复子命令，机械修正按净变更的原文坐标回写，剩余诊断报规则号与动作措辞交编码代理按引导修；干跑旗标只报告不写回，原文改动经版本库差异审阅
prose-fix:
    {{py}} scripts/hooks/prose_fix.py

# 语料工具链：构建规范引擎（复用构建配方的发布版），现生成语料（嵌入与嫁接加引擎复验）过覆盖、纯净、自洽三道门并产机械改写样例集，成品落在被忽略的构建目录；构建产物经旗标显式透传，新鲜度由配方保证
plumb-corpus: plumb-build
    {{py}} scripts/plumb/corpus_generate.py --bin "${CARGO_TARGET_DIR:-$PWD/target}/release/plumb"
    {{py}} scripts/plumb/corpus_validate.py --bin "${CARGO_TARGET_DIR:-$PWD/target}/release/plumb"

# 语料差分预言（迁移期配方，工作包 3.7）：构建住规范工作区的全集差分驱动，语料成品五集取期望只涉已迁规则的样本，按等价档案跑闭环并比对终稿与诊断集合；验收是差异清零或全部归因（归因清单在库，叙述随差异归因记录）；规范工作区缺席按用法错退出
plumb-diff:
    cargo build --release --manifest-path "${PLUMB_WORKSPACE:?PLUMB_WORKSPACE 未设置}/wp-3-7-diff/diff_driver/Cargo.toml"
    {{py}} scripts/plumb/corpus_diff.py --driver "${PLUMB_WORKSPACE}/wp-3-7-diff/diff_driver/target/release/diff_driver"

# 文档差分预言（迁移期配方，工作包 7.3）：构建住规范工作区的文档差分驱动，语料成品五集全量样本与仓库标记语言文档整篇（经适配层取散文流）上，原解释器引擎对规范引擎的文档作用面规则按计数多重集整篇对跑；验收是差异清零或全部归因（归因清单在库，叙述随差异归因记录）；规范工作区缺席按无法判定退出
plumb-doc-diff:
    cargo build --release --manifest-path "${PLUMB_WORKSPACE:?PLUMB_WORKSPACE 未设置}/wp-7-3-diff/doc_driver/Cargo.toml"
    {{py}} scripts/plumb/document_diff.py --driver "${CARGO_TARGET_DIR:-$PWD/target}/release/doc_driver"

# 克隆后一键环境初始化：工具链校验加可选工具清点加仓库钩子安装（幂等）
setup:
    {{py}} scripts/dev/setup_dev.py

# 重建应用图标产物：图标包与程序坞（Dock）图标图像（PNG）
icons:
    {{py}} scripts/dev/build_app_icon.py

# 跑根包墙钟热点基准（criterion）：语言门与提示词、缓存键与完成态解析与任务缓存、流式解码，自动对照上一次运行，并把结果存为本机滚动基线
bench:
    cargo bench -p gloss --bench prompt --bench lang_gate --bench cache --bench finalize --bench sse -- --save-baseline last

# 把根包墙钟基准结果另存为命名基线（审计锚点，如在干净主分支上存同名基线），数据落在各基准目录下
bench-save name:
    cargo bench -p gloss --bench prompt --bench lang_gate --bench cache --bench finalize --bench sse -- --save-baseline {{name}}

# 以命名基线为对照重跑根包墙钟基准（缺省取上一次运行；供汇总配方呈现对照数字，退出码不是门禁）
bench-check name="last":
    cargo bench -p gloss --bench prompt --bench lang_gate --bench cache --bench finalize --bench sse -- --baseline {{name}}

# 汇总最近一次基准运行为标记语言（Markdown）表格（均值、95%区间、对照变化），标签仅用于展示
bench-summary baseline="last run":
    {{py}} scripts/perf/bench-summary.py "{{baseline}}"

# 跑克隆热点基准，基准框架（criterion）自定义测量：分配次数与字节，结果存滚动基线
clone-bench:
    cargo bench -p gloss --bench clone -- --save-baseline last

# 打印克隆分布与热点分配（口径见脚本说明）
clone-stats:
    {{py}} scripts/perf/clone-stats.py

# 采集性能趋势点并重绘趋势图：聚合脚本折算本地产物为历史点（源缺席则对应指标跳过），重绘脚本出三张趋势图
perf-baseline:
    {{py}} scripts/perf/perf-collect.py
    {{py}} scripts/perf/perf-chart.py

# 仅重绘三张趋势图（SVG）：历史数据的派生视图，不采集不判罚
perf-chart:
    {{py}} scripts/perf/perf-chart.py

# 对照历史最新点的克隆门禁基线报告变化（克隆计数或热点分配上升即失败），需先跑克隆基准与趋势采集
clone-check:
    {{py}} scripts/perf/clone-stats.py --check

# 量化应用运行时资源并采集趋势点：构建后拉起实例采启动里程碑、常驻内存（RSS）、处理器（CPU）与体积，三张趋势图随之更新
app-metrics:
    cargo build --release
    {{py}} scripts/perf/app-metrics.py
    {{py}} scripts/perf/perf-collect.py
    {{py}} scripts/perf/perf-chart.py

# 性能总览与对比报告（标记语言，打到标准输出，判定仅参考非门禁）：缺省输出最新点总览，给两期锚点则输出对比
perf-report *args:
    {{py}} scripts/perf/perf-report.py {{args}}

# 以剖析配置构建并启动带符号实例（发布同级优化但保留符号表；先退出在跑的应用），配方随即返回，应用存活与日志经日志跟随（logs）观察
profile-run:
    cargo build --profile profiling
    ./target/profiling/gloss &

# 采运行中实例的处理器（CPU）火焰图（SVG）：提权跟踪采样（dtrace）加折叠渲染（inferno），采样需管理员权限
flame pid="" duration="10":
    {{py}} scripts/perf/flamegraph.py --pid "{{pid}}" --duration {{duration}}

# 从启动起采样出启动路径火焰图（只让采样器提权，采样到应用退出为止，采完退出应用即出图）
flame-startup:
    mkdir -p target/profile
    cargo flamegraph --root --profile profiling --bin gloss --output target/profile/flamegraph-startup.svg

# 二进制体积归因（记录性不判罚）：节级尺寸统计加符号级地址差分，剥过符号的产物只做节级
size-report bin="target/release/gloss" top="30":
    {{py}} scripts/perf/size_report.py --bin {{bin}} --top {{top}}

# 提示词评测迭代实跑：对精选集逐条跑生产循环并完成三层结算，参数透传（--no-judge、--limit N），需专用凭据（GLOSS_LIVE_*）且显式选择参与，仅人工明确要求时运行
eval-iterate *args:
    cargo run -p gloss-eval --bin eval -- iterate {{args}}

# 把最近一次评测报告渲染为标记语言（Markdown）表格（参数可换目录）
eval-report *args:
    cargo run -p gloss-eval --bin eval -- report {{args}}

# ---- 需要编译的质量门禁（本地与持续集成共用同一配方）----

# 格式化检查
fmt:
    cargo fmt --all -- --check

# 自动格式化
fmt-fix:
    cargo fmt --all

# 配置格式（TOML）检查，检查工具（tombi）只检查不落盘
fmt-toml:
    tombi format --check $(git ls-files '*.toml')

# 配置格式（TOML）自动格式化，落盘
fmt-toml-fix:
    tombi format $(git ls-files '*.toml')

# 配置格式（TOML）语法与结构检查，错误级仍会失败
lint-toml:
    tombi lint $(git ls-files '*.toml')

# 标记语言（Markdown）格式化检查，排版工具（rumdl）只检查不落盘
fmt-md:
    rumdl fmt --check $(git ls-files '*.md')

# 标记语言（Markdown）自动格式化，落盘
fmt-md-fix:
    rumdl fmt $(git ls-files '*.md')

# 标记语言（Markdown）排版检查（rumdl），规则见配置文件，零违规
lint-md:
    rumdl check $(git ls-files '*.md')

# 脚本语言（Python）格式化检查，检查工具（ruff）只检查不落盘；显式传路径，点目录不被默认发现
fmt-py:
    ruff format --check scripts .githooks .zcode/hooks

# 脚本语言（Python）自动格式化，落盘
fmt-py-fix:
    ruff format scripts .githooks .zcode/hooks

# 脚本语言（Python）静态检查（ruff），规则见检查配置，零告警
lint-py:
    ruff check scripts .githooks .zcode/hooks

# 静态检查（Clippy）严格模式，警告即失败
lint:
    cargo clippy --workspace --all-targets --all-features -- -D warnings

# 自动修复部分静态检查（Clippy）建议
lint-fix:
    cargo clippy --workspace --all-targets --all-features --fix --allow-dirty

# 运行全部测试：第三层（L3）双自检只在系统（macOS）全量必跑，系统（Windows）跑共享面
test:
    {{ if os() == "windows" { "just test-shared" } else { "PROPTEST_CASES=" + prop_cases + " cargo test --workspace --all-features" } }}

# 共享面测试：全工作区目标，根包的测试桩单独补跑，第三层（L3）双自检暂不进系统（Windows）
test-shared:
    PROPTEST_CASES={{prop_cases}} cargo test --workspace --all-features --exclude gloss
    PROPTEST_CASES={{prop_cases}} cargo test -p gloss --all-features --bin gloss

# 性质测试快速入口：只跑承载性质组的纯逻辑分包库目标，样例数走统一变量（缺省 256），夜间扩样以参数传 20000，失败样例自动落各包性质回归目录回放
prop cases=prop_cases:
    PROPTEST_CASES={{cases}} cargo test -p gloss-core -p gloss-llm -p gloss-plumb --all-features --lib -- prop::

# 序列穷举快速入口：动作序列穷举与不变量判据（深度 8 全枚举，状态数或墙钟超停损自动降级为深度 6 加固定种子深游走）
model:
    cargo test -p gloss-app --test model_conformance

# 模糊测试（cargo-fuzz）：流式事件解码目标的覆盖率制导入口，固定时长预算，不进完整质量门禁，崩溃最小化后沉淀为常规单元测试（工具自装，另需夜间工具链）；目标三元组显式钉定为工具链宿主——新版工具缺省目标在系统（Linux）与转译（Rosetta）环境漂移；预算旗标沿模糊器单横线语法，双横线被工具忽略并告警
fuzz target="sse_decode" seconds="600":
    cargo +nightly fuzz run {{target}} --fuzz-dir fuzz --target "$(rustc +nightly -vV | sed -n 's/^host: //p')" -- -max_total_time={{seconds}}

# 四个证明骨架（harness）的运行命令：证明配方与夜间证明作业引用同一份命令，
# 各骨架运行配置不同故逐个运行——行切分骨架走不稳定特性开关（stubbing），
# 另以逐循环解界（unwindset）压内存模型代价，解界里的循环标识随证明分包的
# 编译元数据与证明工具链、宿主变化，包名、版本或宿主变更后以证明日志里的循环名为准更新
cap_slice_proof := "cargo kani -Z stubbing -p gloss-verify --harness capped_push_never_slices_off_a_char_boundary_and_respects_the_budget"
cache_key_proof := "cargo kani -p gloss-verify --harness cache_key_is_total_and_agrees_for_identical_inputs"
schedule_proof := "cargo kani -p gloss-verify --harness scheduled_selection_total_weight_is_never_below_any_disjoint_subset"
apply_replay_proof := "cargo kani -p gloss-verify --harness replay_of_proven_disjoint_edits_restores_the_final_text"
predicate_proof := "cargo kani -p gloss-verify --harness every_element_reported_as_repeat_carries_an_earlier_identical_number_vector"
sse_proof := "cargo kani -Z stubbing -Z unstable-options -p gloss-verify --harness any_two_way_split_of_a_short_feed_decodes_like_the_whole_feed --cbmc-args --unwindset '_RNvMNtNtCsleHfHLmn2PK_12gloss_verify11sse_harness3sseNtB2_10SseDecoder4push.0:2,_RNvNtNtCsjpISKbLQvZs_4core3str11validations19run_utf8_validation.0:4,_RNvNtNtCsjpISKbLQvZs_4core3str11validations19run_utf8_validation.1:4,_RNvNtNtCsjpISKbLQvZs_4core3str11validations19run_utf8_validation.2:4'"

# 选择性证明（Kani）：缺省逐个运行夜间在册的证明骨架（harness），不进完整质量门禁；证明对象是生产函数本身（工具链自装且钉版，版本与安装见夜间工作流的证明作业）；带骨架名只运行其一——措辞截断（cap-slice）、缓存键（cache-key）、区间调度（schedule）、应用回放（apply-replay）、序列重复谓词（predicate）、行切分（sse）——行切分已按降级判定移出夜间，命令保留作手动恢复入口；夜间证明作业按骨架分作业复跑；单次超预算按方案降级为手动配方
kani harness='all':
    {{ if harness == 'cap-slice' { cap_slice_proof } else if harness == 'cache-key' { cache_key_proof } else if harness == 'schedule' { schedule_proof } else if harness == 'apply-replay' { apply_replay_proof } else if harness == 'predicate' { predicate_proof } else if harness == 'sse' { sse_proof } else if harness == 'all' { cap_slice_proof + " && " + cache_key_proof + " && " + schedule_proof + " && " + apply_replay_proof + " && " + predicate_proof } else { error("未知证明骨架名：" + harness + "，可用：cap-slice / cache-key / schedule / apply-replay / predicate / sse") } }}

# 检查器单测：脚本目录与客户端钩子目录的测试，全树发现
hooks-test:
    {{py}} -m pytest scripts .zcode/hooks -q

# 第三层显隐自检（L3）：一百轮浮层显隐与首帧预算，需窗口服务与图形硬件（GPU）
selftest:
    cargo test -p gloss --test overlay

# 第三层启动预算自检（L3）：渲染栈初始化墙钟对预算常量，需窗口服务与图形硬件（GPU）
startup-selftest:
    cargo test -p gloss --test startup

# 第三层双自检包装（L3）：跑显隐与启动自检，提取结构化信号行并外部轮询完整常驻内存（RSS）曲线落到指定输出
selftest-report out="target/perf/selftest.jsonl":
    {{py}} scripts/perf/selftest_wrapper.py --out {{out}}

# 测试覆盖率：摘要加网页（HTML）报告，低于行覆盖下限即失败；持续集成（CI）必跑，本地按需
coverage:
    cargo llvm-cov clean --workspace
    cargo llvm-cov --no-report --workspace --all-features
    cargo llvm-cov report --workspace --html
    cargo llvm-cov report --workspace --fail-under-lines {{coverage_min}}

# 测试覆盖率（仅终端摘要），按同一阈值判定；本地按需
coverage-check:
    cargo llvm-cov --workspace --all-features --fail-under-lines {{coverage_min}}

# 安全审计，查已知漏洞库（RustSec）收录项；持续集成（CI）必跑，本地按需
audit:
    cargo audit

# 依赖合规检查（许可证、重复依赖、来源）；持续集成（CI）必跑，本地按需
deny:
    cargo deny check

# 内存未定义行为检测（Miri）：每夜工具链，覆盖核心库与传输分包的纯逻辑层（确需异步运行时的测试组跳过；性质组在解释执行下逐样例放大约三个量级，同口径跳过；驱动规范引擎的语言门适配层测试组跳过——引擎在解释执行下不可承受，与规范分包不在册同一边界）；规范分包暂不在册，缘由随记录文件同源；持续集成（CI）必跑，本地按需
miri:
    MIRIFLAGS="-Zmiri-disable-isolation" cargo +nightly miri test -p gloss-core --all-features --lib -- --skip engine::tests:: --skip lang_gate::tests:: --skip classify::tests:: --skip file_writer_persists_lines_into_daily_file --skip schema::prop:: --skip guard::prop::
    MIRIFLAGS="-Zmiri-disable-isolation" cargo +nightly miri test -p gloss-llm --lib -- openai::sse::tests

# 完整质量门禁：提交前门禁加检查器单测与全量测试
check: precommit hooks-test test
    @echo "ok: all quality gates passed"

# 提交前门禁：纯文本门禁组合加静态检查（Clippy）
precommit: text-gates lint
    @echo "ok: precommit checks passed (tests left to CI)"

# ---- 发布链：持续集成（CI）的发布工作流用同一批脚本 ----

# 发布打包：发布构建、打包出应用包、临时签名、压缩为分发镜像
package-macos: build-release
    #!/usr/bin/env bash
    set -euo pipefail
    cargo bundle --release --format osx
    app="target/release/bundle/osx/Gloss.app"
    codesign --force --deep --sign - "$app"
    codesign --verify --deep --strict "$app"
    {{py}} scripts/release/bundle_dmg.py "$app"
    echo "artifacts: $app and ${app%.app}.dmg"

# 发布冒烟：启动应用包，验证能启动、活得住、日志无崩溃
smoke-app app:
    {{py}} scripts/release/smoke_app.py {{app}}

# 校验发布标签与版本单点一致
release-check tag:
    {{py}} scripts/release/check_release_tag.py {{tag}}

# 本地生成站点更新清单打到标准输出（产物目录按发布矩阵交产物：系统（macOS）要压缩包与镜像，系统（Windows）只要压缩包）
gen-manifest tag artifacts-dir:
    {{py}} scripts/release/gen_manifest.py {{tag}} {{artifacts-dir}}

# ---- 纯文本快速检查（提交前门禁同款，秒级；持续集成的钩子工作流也跑）----

# 规范引擎二进制构建（plumb）：文本门禁配方开头构建发布版一次，其后门禁脚本直调二进制——新鲜度由配方保证，不逐门禁套构建层；构建发布版对齐客户端的定位次序（发布版优先），版本随工作区提交，本地与远端判定天然一致，不进工具钉版清单
plumb-build:
    cargo build --release -p gloss-plumb --bin plumb

# 纯文本门禁组合：开头构建规范引擎二进制一次，八条纯文本门禁并轨单进程执行，评审结果模板核对，再跑七条工具格式检查；本语言格式化只解析不编译，归文本层
text-gates: plumb-build text-gates-merged review-template fmt fmt-py lint-py fmt-toml lint-toml fmt-md lint-md

# 八条纯文本门禁（密钥、文档引用、行为清单、约束、文案、依据记录核对、注释、克隆）的并轨入口：单进程依序执行，任一违规整体非零且报告保持完整
text-gates-merged:
    {{py}} scripts/hooks/run_text_gates.py

# 依据记录核对单条门禁：规则依据与核验记录、标准登记表三方核对，四个条件任一不过即红；全量核验走全量旗标配方
basis-check:
    {{py}} scripts/hooks/check_basis.py

# 硬编码密钥扫描（命中即失败）
secrets:
    {{py}} scripts/hooks/check_secrets.py

# 校验项目文档引用的配方、路径、测试目标与质量条目名真实存在
agents-doc:
    {{py}} scripts/hooks/check_agents_doc.py

# 评审结果模板门禁：五段骨架在场，声明核对与正文模板必需小节同源
review-template:
    {{py}} scripts/hooks/check_review_template.py

# 测试行为清单与测试源码双向核对，含结构检查与总览新鲜度（缺登记或失同步即失败）
test-bdd:
    {{py}} scripts/hooks/check_test_bdd.py

# 测试行为清单总览再生成：根总纲（bdd.md）的总览节（类别×包计数矩阵加登记文件行数），登记文件变更后运行
test-index:
    {{py}} scripts/hooks/test_index.py

# 自动化门禁：依赖方向、日志、界面库（egui）上下文装入点、版本单点、依赖特性、残留标记
constraints:
    {{py}} scripts/hooks/constraints/__main__.py

# 界面文案统一进文案表（文案字面量、装入点、词条表唯一、词条语言规范）
i18n:
    {{py}} scripts/hooks/i18n/__main__.py

# 注释纪律：源码（Rust）只留中文文件头注释，注释主体全中文，专名只进全角括号注记，不变量注释纯英文
comments:
    {{py}} scripts/hooks/comments/check_comments.py

# 注释纪律规则速查：按类别打印脚本路径与文件头（规则唯一出处），不另存副本
comments-rules *args:
    {{py}} scripts/hooks/comments/comment_rules.py {{args}}

# 记录命名助手：源文件路径到规范记录路径，缺档可按标准前言建档，也能反查源文件
comment-name *args:
    {{py}} scripts/hooks/comments/comment_map.py {{args}}

# 注释记录体检：非法名、撞名与陈旧记录全量扫描，缺省只报告不落盘，显式传参才删除陈旧记录
comments-doctor *args:
    {{py}} scripts/hooks/comments/comment_map.py --doctor {{args}}

# 校验单条提交信息是否符合提交规范
lint-commit file:
    {{py}} scripts/hooks/check_commit_msg.py "{{file}}"

# 拉取请求（PR）描述本地预检：取当前分支的拉取请求（PR）标题与正文，跑与持续集成（CI）同款书写规则与模板小节核对
pr-lint:
    #!/usr/bin/env bash
    set -euo pipefail
    title=$(gh pr view --json title --jq .title)
    body=$(gh pr view --json body --jq .body)
    dir=$(mktemp -d)
    trap 'rm -rf "$dir"' EXIT
    printf '%s\n' "$title" > "$dir/title"
    printf '%s\n' "$body" > "$dir/body"
    {{py}} scripts/hooks/check_pr_prose.py "$dir/body" "$dir/title"

# 拉取请求（PR）描述创建前预检（本地软闸）：对草稿标题与正文两个文件跑与持续集成（CI）同款判罚，绿灯再创建；硬闸由持续集成（CI）的必需检查兜底
pr-lint-draft title-file body-file:
    @{{py}} scripts/hooks/check_pr_prose.py "{{body-file}}" "{{title-file}}"

# 安装本地仓库钩子（克隆后运行一次，可重复运行）；环境初始化（setup）已含此步
install-hooks:
    {{py}} scripts/dev/install_hooks.py

# ---- 克隆门禁与观察（判罚模式已并轨进提交前门禁与持续集成，观察与判定辅助仍本地按需）----

# 克隆检测门禁：门禁线宽判罚存量外新增克隆，存量经基线或就近放行标记放行；追加体检参数即清理陈旧基线条目
duplicates *args:
    {{py}} scripts/hooks/check_duplication.py {{args}}

# 克隆观察报告：观察线宽全量克隆清单加聚合计数，不判罚，本地按需
dup-report:
    {{py}} scripts/hooks/check_duplication.py --report

# 克隆判定任务包：门禁线宽按克隆对逐个出三问判定任务包，可传克隆对标识筛选
dup-triage clone-id="":
    {{py}} scripts/hooks/check_duplication.py --triage={{clone-id}}
