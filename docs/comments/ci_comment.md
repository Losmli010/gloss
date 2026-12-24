# ci.yml 决策记录

> 按符号锚定（不写 job/步骤名，不写行号，防漂移）。改到相关配置时同步更新本文件。
> 本文件随仓库跟踪（docs/comments/ 入库），文件内不留指向本文件的指针。

## 顶层 permissions

- 2026-09-18 artifact 上传在 upload-artifact v4 下同样只需 read token，故顶层 contents: read 即可。

## Lint (clippy) job

- 2026-09-18 单独占一个 macOS job 的原因：Clippy 需要编译整个 workspace，目标产物链接平台框架（ApplicationServices / CoreGraphics 等），只能在 macOS 上构建。

## Test job

- 2026-09-18 测试在 macOS 跑的原因：窗口服务、GPU 与辅助功能行为只有目标平台能覆盖。

## Run coverage 步骤

- 2026-09-18 与本地共用 just coverage：避免 CI 与本地两套命令漂移。
- 2026-09-18 关掉 cargo 的着色：避免 ANSI 转义进 job summary。

## 性能信号 artifact（Test job）

- 2026-09-21 只有 Test job 设 GLOSS_PERF_OUT、coverage job 不设的原因：一次 PR 两处都会跑全部测试，设两份只产生重复记录；覆盖率统计不需要性能文件。（该环境变量已于 2026-10-07 废除。）
- 2026-10-07（T3）改为 wrapper 提取物：GLOSS_PERF_OUT 文件导出废除，Test job 在 just test 之后跑 just selftest-report（双自检再跑一遍，构建缓存下成本低）产出 target/perf/selftest.jsonl，上传该文件替代原 overlay.jsonl artifact；决策细节见 selftest_wrapper.py_comment.md。
- `if: always()` + `if-no-files-found: ignore` 语义保留：预算失败运行的数字同样要留证，wrapper 未产出文件时不应让上传步骤报错。
- 保留 90 天、artifact 名带 run id 的原因：CI 数字负载敏感、不进趋势对照，只作事后审计取证，按 run 可追溯即可。

## Upload HTML report 步骤

- 2026-09-18 `if: always()` 的原因：阈值没过时也要拿到报告，否则无从判断是哪个文件把覆盖率拉了下来。

## Windows 冒烟与 lint 分身（2026-11-05，Windows 移植 P0）

- build 冒烟矩阵加 `x86_64-pc-windows-msvc`（windows-latest 原生构建，编译通过即算过）。
- lint 作业加 windows-latest 分身跑同一 `just lint`：占位实现与共享代码过严格检查面；macOS 作业不动（D7——Windows 视角看不到被 cfg 排除的 macOS 代码，macOS 检查面仍由 macOS 作业承担）。
- 分身用新作业名（`lint-windows`）而不是把 lint 作业矩阵化：分支保护按检查名锁必需检查，改名会孤立既有必需检查。

## 测试作业矩阵化（2026-11-05，Windows 移植 P1 · 方案 D7/§5 P1）

- test 作业矩阵化（macos-latest 与 windows-latest 双腿，fail-fast 关闭）：系统（Windows）跑共享面（`just test-shared`）——占位实现面加第一、二层的跨平台部分，锁定“共享代码两平台同绿”基线；系统（macOS）腿全量不变。
- 第三层（L3）双自检暂不进系统（Windows）必跑面：托管系统（Windows）运行器无硬件图形（GPU），图形后端落软件光栅化（WARP）的可行性与预算数字有效性未实测（移植方案 §6 的定案是“先实测后入矩阵”），系统（Windows）的 `test` 配方按目标分派到共享面；归宿随 P2 实测落定。
- 性能信号采集（自检包装与产物上传）仅系统（macOS）腿执行：内存采样依赖 POSIX 工具链，预算数字只在系统（macOS）运行器有效。

## 宿主串行组（2026-12-24）

- 背景：托管运行器（macOS）容量低谷期，并发获取运行器的作业被平台整批判成取消（注解报“运行器未取到”），整个运行记失败——基础设施假失败，非代码回归；2026 年 12 月 16 日至 23 日持续集成十四次失败里十三次属此类，夜间的模糊与证明作业同样中招。
- 决策：持续集成与夜间的全部宿主作业并入同一串行组（组键固定，不设进行中取消）：同刻全仓至多一个宿主作业在取运行器；同组排队作业处于待定态，不进获取流程，不吃获取超时——排队等位即可，容量低谷不再产生整批红运行。矩阵作业（测试与冒烟构建）按宿主腿条件入组，系统（Windows）腿取运行级独占键，不受串行约束。
- 取舍：放弃把宿主面合成单个大作业——按作业复跑的粒度（容量性失败单独复跑失败作业）与必需检查上下文的粒度都会丢失。
- 代价：墙钟从并行约二十分钟升到串行约三十五分钟（按 2026-12-23 作业时长实测估算），换失败模式消失；合并批次的后运行依次排队，单人维护节奏下可接受。
- 后续可再压宿主需求面：静态检查迁系统（Windows）宿主交叉检查 darwin 目标（darwin 依赖图经复核无 C 构建脚本）、冒烟构建并入测试作业尾步，串行链可从四作业收到两作业。
