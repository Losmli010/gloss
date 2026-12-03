# Rust 轻量形式化方法 · 日常开发 Checklist

> 核心理念：**Rust 的所有权与类型系统本身就是轻量形式化的最大载体——先用尽编译器，再上属性测试，最后才动模型检验。**
>
> 使用方式：
>
> - 🔵 **设计新模块时**：过一遍第 1、3 层（类型建模 + 架构收口）
> - 🟢 **提交 PR 前**：过一遍第 1、2、4 层 + 第 6 层 **[门禁]** 标签项
> - 🟡 **专项/周期性**：第 5 层深水区项 + 第 6 层 **[复盘]** / **[夜间]** / **[发布]** / **[AI]** 标签项
>
> 勾选规则（让清单不说谎）：
>
> - **[门禁]** 未勾选 = **阻断合并**，不允许“下个 PR 再补”；**[夜间]** 未绿 = 阻断发版。
> - 不适用项就地写 `（N/A：<一句话理由>）`，或把该行改成 `- [N/A] 理由`；**留空等于未完成**，禁止为打勾而勾。
> - 条目未标标签时，按所在小节的标签执行；第 6 层“AI 协同闭环”统一为 **[AI]**。

---

## 第 1 层 · 类型系统：让非法状态无法编译

### 状态与语义建模

- [ ] 用代数数据类型（`enum` 结构体变体）建模互斥状态，替代多个 `bool`/`Option` 组合
- [ ] 穷尽模式匹配（`match`）：禁用 `_ =>` 及通配变量兜底，由编译器强制补齐新增变体
- [ ] 用 **newtype** 强类型隔离不同语义的 ID 与量纲
- [ ] 用标准库约束类型表达基础不变量（`NonZero*`、`Duration`/`Instant`）
- [ ] 用独立类型区分“未校验/已校验”数据，通过校验函数完成唯一状态跃迁
- [ ] 用 **Typestate 模式**（泛型状态参数 + `PhantomData` + 所有权消耗）建模编译期状态机
- [ ] 用 **sealed trait**（私有模块中的 `pub` supertrait）封闭对外扩展点，防止下游破坏不变量
- [ ] 对外可扩展枚举使用 `#[non_exhaustive]` 维持 SemVer 兼容；本 crate 内保持穷尽匹配，下游兜底显式返回错误或降级

### 不变量收口（智能构造器）

- [ ] 私有字段 + 智能构造器（`TryFrom` / `new() -> Result<Self, E>`）实现构造期校验（Parse, don't validate）
- [ ] 文档化类型不变量（rustdoc `# Invariants` 小节），并对公共 API 启用 `#![deny(missing_docs)]`
- [ ] 用包装类型编码集合与区间约束（如 `NonEmptyVec<T>`、`SortedVec<T>`、`Range`）
- [ ] 对不可丢弃返回值的类型、函数或 trait 标注 `#[must_use]`

### 编译器与 Lint 门禁

- [ ] 通过 `#![deny(unsafe_code)]` 收口 `unsafe`（纯逻辑 crate 用 `forbid`），集中隔离并在每处附 `// SAFETY:` 论证
- [ ] 在 `Cargo.toml` 的 `[profile.release]` 开启 `overflow-checks = true`，算术显式采用 `checked_*` / `saturating_*` / `wrapping_*`
- [ ] 在 `Cargo.toml` 的 `[lints.clippy]` 启用 `pedantic` 与关键 `restriction` 单项（`unwrap_used`、`expect_used`、`indexing_slicing`、`panic_in_result_fn`、`arithmetic_side_effects`、`undocumented_unsafe_blocks`、`float_cmp`），不整组启用 `restriction`
- [ ] 在 `[lints.clippy]` 中为 lint group 与单项 lint 显式配置 `priority`（如 group `-1`、单项 `1`），满足 `clippy::lint_groups_priority`
- [ ] 规范 lint 豁免范围：仅允许测试/基准模块级豁免与库内白名单场景的最小粒度 `#[allow(...)]`（附理由），禁止库代码全局豁免
- [ ] 限制 `unwrap()`/`expect()` 仅用于已证不变量、常量初始化与测试，并附理由
- [ ] 用类型化错误替代字符串错误：库层使用 `thiserror` 枚举，应用边界使用 `anyhow`
- [ ] 公共错误类型实现 `std::error::Error` 并通过 `#[source]`/`#[from]` 保留错误链
- [ ] 用 `try_into()` 与显式算术方法替代裸 `as` 截断，配合 `clippy::cast_possible_truncation` 门禁

---

## 第 2 层 · 边界契约：Parse, don't validate

### 数据入口解析

- [ ] 所有外部输入在边界一次性解析为领域类型，内部零重复校验：
  - [ ] 网络字节/协议帧：使用 `TryFrom<&[u8]>` 做魔数、版本、长度与白名单前置校验
  - [ ] serde 反序列化：线格式/持久化使用 `#[serde(deny_unknown_fields)]`；用户配置使用显式 `#[serde(default)]` 并收集未知字段告警
  - [ ] 配置文件/环境变量：在入口统一经 `serde`（配合 `figment`/`config` 等）结构化解析，集中收敛 `std::env::var`
  - [ ] FFI 边界：在 `extern` 包装层完成指针、长度与枚举校验并转为错误码；禁用 panic 路径，必要时在内层使用 `std::panic::catch_unwind` 兜底（与 `panic` 策略一致）
  - [ ] 文件/数据库读取：通过 `FromStr`/`TryFrom` 同步执行业务与路径安全校验
- [ ] 解析失败返回带上下文的类型化错误，禁止随手 `unwrap_or_default()` 静默兜底
- [ ] 跨信任边界类型的 `Debug` 实现对敏感字段脱敏（自定义 `Debug` 或 `redact`）

### 数值与索引

- [ ] 外部索引与切片访问统一使用 `.get()` / `split_at_checked()` 返回 `Result`
- [ ] 外部长度在内存分配前执行上界校验，防止 OOM/DoS
- [ ] 外部时间/超时值校验合法区间，整数构造用 `Duration::from_*`，浮点输入用 `Duration::try_from_secs_f64`/`try_from_secs_f32`

### 密码学边界（命中才适用，不命中写 N/A）

- [ ] 秘密值比较采用常量时间实现（`subtle::ConstantTimeEq`），禁用 `==` 与早退比较
- [ ] 密钥与明文使用 `zeroize`（`Zeroizing<T>` / `ZeroizeOnDrop`）清零，禁止派生未脱敏 `Debug`/`Clone`/`Display` 或进入 `tracing` 日志（使用 `#[instrument(skip(...))]`）
- [ ] 随机源限定操作系统 CSPRNG（`OsRng` / `getrandom`）
- [ ] 用类型系统强制 nonce/IV 唯一性（计数器类型或 `NonceSequence`）
- [ ] 消除依赖密钥内容的分支与查表（常量时间选择），防御时序与缓存侧信道
- [ ] 对外返回统一粗粒度密码学错误，避免 oracle 侧信道

---

## 第 3 层 · 架构收口：纯核心 + 所有权状态机

### 纯逻辑内核（Functional Core, Imperative Shell）

- [ ] 采用 `bin`/`lib` 分层，将业务规则抽离为无 IO、无运行时的纯逻辑内核
- [ ] 通过 trait 抽象注入副作用（`Clock`/`Rng`/`Storage`）实现确定性测试；声称 `no_std` 时用 `cargo check --lib --no-default-features` 及裸机 target 验证
- [ ] 库代码所有可预期失败走 `Result`/`Option`，不以 panic 作为错误路径
- [ ] 核心状态跃迁保持同步纯函数，异步执行器（`tokio` 等）仅置于壳层驱动

### 所有权状态机

- [ ] 用 `enum State` + 穷尽 `match` 迁移函数建模运行时状态机；拒收需保留原状态时采用归还所有权签名（`Result<State, (Self, E)>`）或 `&mut self`，失败即终结时消耗 `self`
- [ ] 复杂对象构造使用 Builder + Typestate 模式，在编译期保证必填参数完整
- [ ] 显式建模超时、取消、重试上限、终态再调用等边界事件，并配穷尽分支与拒绝态测试
- [ ] 用 RAII 守卫管理资源释放；需显式关闭时提供消耗所有权的 `close(self)`

### 任务与并发边界

- [ ] `tokio::spawn` 返回的 `JoinHandle` 必须显式 await 或 `abort`，并分别处理 `JoinError::is_panic()`、`is_cancelled()` 与业务错误
- [ ] 显式约定服务级 panic 策略（`panic = "unwind"` 依赖任务边界隔离或 `futures::FutureExt::catch_unwind`，或 `panic = "abort"` 整进程退出），不混用
- [ ] 不在 `Drop` 中执行异步清理，提供显式 `async fn shutdown(self)` 或受管异步登记机制
- [ ] 显式处理 channel 发送错误，为有背压链路设定有界容量与满载策略

### 开发期断言

- [ ] 严格区分错误与缺陷边界：外部非法输入一律返回 `Err`，已解析领域对象违反不变量使用断言失败
- [ ] 按违反后果分层选宏：`assert!` 用于 `unsafe` 前置条件及内部编码/FFI 出站等高危不变量（严禁用于外部解析器与 FFI 入口）；`debug_assert!` 用于纯逻辑一致性检查
- [ ] 断言采用正向语义表达（写“应满足的条件”而非双重否定）
- [ ] `unreachable!()` 仅用于类型系统已排除的防御性分支并附说明

---

## 第 4 层 · 测试升级：属性测试 + 并发穷举

### 属性测试（proptest / quickcheck）

- [ ] 纯核心模块均配置属性测试（`proptest` / `quickcheck`），不局限于示例单测
- [ ] 覆盖往返一致性属性：
  - [ ] `serde` 编解码往返（浮点场景限定有限值或使用位级/`total_cmp` 比较）
  - [ ] `Display`/`FromStr` 往返（从领域类型出发格式化再解析）
  - [ ] 压缩/加密/编码层编解码往返
- [ ] 为核心业务规则建立不变量属性（守恒、单调、幂等、可交换等）
- [ ] 使用边界策略生成器覆盖空值、极值、Unicode 与特殊浮点边界
- [ ] 开启 `proptest` 反例持久化（`proptest-regressions`），将回归文件提交入库
- [ ] 用 `proptest-state-machine` 或参考模型对照法对复杂状态机做 Stateful 模型测试
- [ ] 用历史版本 fixture 或 `insta` 快照做 schema 兼容性回归测试

### 并发与异步穷举

- [ ] 共享内存并发使用 **loom** 做交错与弱内存序模型检验（在 `#[cfg(loom)]` 下将 `std::sync`/`std::thread` 切换为 `loom` 原语）
- [ ] 异步并发使用 **shuttle**（确定性随机调度）或 **madsim**（分布式故障仿真）
- [ ] 针对锁顺序、double-check、check-then-act 与 cancel-safety 编写专项并发测试
- [ ] **[夜间]** 在独立 nightly job 中分别配置 **TSAN**（`-Zsanitizer=thread` + `-Zbuild-std`，检数据竞争）与 **ASAN**（`-Zsanitizer=address`，检内存错误），二者正交、互不替代

### 内存安全深检

- [ ] **[夜间]** 对 `unsafe` 可达路径运行 **Miri**，检测 UB、别名违规与内存泄漏
- [ ] 对解析器与协议解码器接入 **cargo-fuzz**（libFuzzer）
- [ ] 将 fuzz 发现的 crash 最小化后纳入 `fuzz/corpus/<target>/` 语料库，并沉淀为常规单元测试随仓提交

---

## 第 5 层 · 深水区验证（按需，不追求全面覆盖）

> 触发条件：安全关键、并发核心、协议实现、密码学相关模块（PR 中显式声明命中/未命中与理由）。
>
> 完成标准：启动即产出书面结论（ADR 或 PR 固定小节），记录工具版本、已证性质、未覆盖边界与采纳决策。

- [ ] 用 **Kani** 有界模型检验（proof harness）对核心函数证明无越界、无溢出与状态安全
- [ ] 用 **Kani 函数契约**（`#[kani::requires]`/`#[kani::ensures]` + `#[kani::proof_for_contract]`，nightly 独立 job）实现模块化组合验证
- [ ] 按需评估 **Prusti** 演绎验证（deductive verification）检验关键不变量，工具链不可用时记录结论跳过
- [ ] 对高保证模块（密码学/金融核心）专项评估 **Creusot** 或 **Verus** 演绎验证
- [ ] 分布式与共识协议先行使用 **Quint / TLA+** 建抽象模型验证 Safety/Liveness，实现后用确定性仿真对照
- [ ] 为每处 `unsafe` 建立证明义务清单（依赖不变量 + 对应验证手段），纳入 Code Review 必查
- [ ] 夜间持续运行 **libFuzzer / AFL++** 深度 fuzz，配合语料精简与覆盖率反馈

---

## 第 6 层 · 工程流程：CI 门禁 + 复盘闭环 + AI 协同

### CI 门禁

> 标签含义：**[门禁]** 每个 PR 必过 ｜ **[夜间]** nightly 任务 ｜ **[复盘]** 故障复盘/周期触发 ｜ **[发布]** 发版时执行 ｜ **[AI]** AI 协同开发

- [ ] **[门禁]** 代码格式与静态检查：`cargo fmt --check` + `cargo clippy --all-targets --all-features -- -D warnings`
- [ ] **[门禁]** 单元、集成、文档与属性测试：`cargo test --all-targets` + `cargo test --doc`，属性测试统一走 `proptest!` 宏并通过 `PROPTEST_CASES=256` 固定门禁强度
- [ ] **[夜间]** 扩大属性测试抽样规模：`PROPTEST_CASES=20000 cargo test`
- [ ] **[门禁]** feature 矩阵验证：使用 `cargo hack check --feature-powerset --depth 2 --no-dev-deps`（必要时补充 `--all-features --no-dev-deps`）
- [ ] **[门禁]** MSRV 门禁：在 `Cargo.toml` 声明 `rust-version` 并在 CI 中配置对应工具链 job
- [ ] **[门禁]** 跨平台矩阵：在 Linux / macOS / Windows 分别运行 `cargo test --all-targets` 与 `cargo test --doc`
- [ ] **[发布]** 库发布检查：`cargo-semver-checks` 拦截破坏性变更 + `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features`
- [ ] **[门禁]** 供应链合规与漏洞检查：`cargo audit` + `cargo deny check`
- [ ] **[门禁]** 依赖侧 `unsafe` 与审计跟踪：`cargo geiger` 基线对比 + 高风险依赖使用 `cargo vet`
- [ ] **[夜间]** 深检套件：按独立 job 运行 **Miri**、**loom**、**shuttle**、**TSAN/ASAN**、**cargo-fuzz** 与 **Kani**
- [ ] **[门禁]** 工具链与环境隔离：为 Miri / Sanitizer 固定日期版 nightly，Kani / Prusti / Creusot / Verus 各自使用独立工具链与独立 job（不共享 `RUSTFLAGS`）

### Review 与复盘

- [ ] **[门禁]** PR 自查：核对构造器不变量收口、SAFETY 论证、边界解析与并发模型测试用例
- [ ] **[门禁]** 涉及 `unsafe`、并发原语或状态机的 PR，合并前在分支手动触发（`workflow_dispatch`）夜间深检并验证通过
- [ ] **[复盘]** P0/P1 故障复盘除修复缺陷外，至少落地一项机制加固：
  - [ ] 收紧类型（消灭非法状态表示）
  - [ ] 新增智能构造器或边界校验
  - [ ] 新增属性测试或 fuzz 回归语料
- [ ] **[门禁]** 持续保留并提交历史反例（proptest regressions 与 fuzz 语料库）

### AI 协同闭环

- [ ] **[AI]** 规约先行：先由 AI 产出类型定义、trait 签名与属性测试清单，人工确认后再生成实现
- [ ] **[AI]** 分级验证反馈环：快速环用 `cargo check` / `clippy` / `cargo test`，提交前环用 proptest / Miri / Kani，将反例与报错直接反馈修复
- [ ] **[AI]** AI 生成的 `unsafe` 代码默认拒绝，须附完整 SAFETY 论证并经人工逐行评审
- [ ] **[AI]** 人工抽查 AI 生成的属性测试断言，防止弱化规约

---

## 附：提交 PR 前 60 秒速查（浓缩版）

1. ☐ 是否用 `enum` / Typestate / 智能构造器收口了所有新状态与不变量？
2. ☐ 所有新增外部输入是否已在边界解析（`serde` / FFI / 配置/网络）？
3. ☐ 是否已通过 `clippy` 拦截裸 `as`、裸索引、裸 `unwrap` 与裸算术？
4. ☐ 新增 `unsafe` 是否隔离并附带 SAFETY 论证与证明义务？
5. ☐ 新增并发代码是否补齐 `loom` / `shuttle` 用例与锁序验证？
6. ☐ 纯逻辑是否与 IO 壳层解耦并配备属性测试？
7. ☐ 缺陷修复是否同步沉淀为类型收紧、边界校验或回归反例？
8. ☐ 新增依赖是否通过 `cargo audit`、`cargo deny check`、`cargo geiger` 与 MSRV 检查？
9. ☐ 本次 **[门禁]** 项是否已全部勾选或标明 N/A 理由？

---

## 推荐工具链速查表

| 层面 | 工具 | 用途 |
| :--- | :--- | :--- |
| 类型 | newtype / Typestate / `NonZero*` | 语义区分、编译期状态机 |
| Lint | clippy（pedantic + 关键 restriction 逐项） | 拦 `unwrap`/裸索引/`as` 截断/裸算术 |
| 边界 | serde(`deny_unknown_fields`) / `TryFrom` / thiserror | 入口解析、类型化错误 |
| 密码学 | `subtle` / `zeroize` / `getrandom` | 常量时间比较、密钥零化、CSPRNG |
| 属性 | proptest / quickcheck | 往返一致性、不变量、自动 shrink |
| 并发 | loom / shuttle / madsim | 交错穷举、确定性调度、分布式仿真 |
| 内存 | Miri / ASAN / TSAN | UB、别名、数据竞争 |
| Fuzz | cargo-fuzz (libFuzzer) / AFL++ | 解析器鲁棒性、语料回归 |
| 模型检验 | Kani（BMC + 契约）/ Prusti / Creusot / Verus | 有界模型检验、演绎验证（deductive verification） |
| 协议设计 | Quint / TLA+ | 分布式协议建模先行 |
| 供应链 | cargo-audit / cargo-deny / cargo-semver-checks / cargo-geiger / cargo-vet | 漏洞、许可证、SemVer、依赖 unsafe、审计状态 |
