# gloss-llm Cargo.toml 决策记录

> 按符号锚定（不写行号，防漂移）。改到相关代码时同步更新本文件。
> 本文件随仓库跟踪（docs/comments/ 入库），改名与合并用 git mv 保留历史；文件内不留指向本文件的指针。

## 分包落位（2026-11-18，架构重构方案 §2.3 C3 / K5）

- 本包是方案唯一的新生产分包：大语言模型（LLM）传输适配器实现核心层引擎端口
  （AiEngine），把传输协议（HTTP）客户端（reqwest 经安全传输库（rustls）引入的带
  C 代码加密库（ring））与异步运行时的看门狗/退避从纯逻辑核心库剥离——内存检查
  （Miri）不再整组跳过传输面，系统（Windows）目标可本机交叉检查。
- 依赖随迁移走：reqwest（特性集原样保留，json 特性随原依赖面——请求体已预序列化
  不取其方法面）、bytes（传输字节块）、base64（图像部件编码）、futures-core（流
  trait）；tokio 生产面只留时间特性（空闲看门狗与重试退避）。
- 开发依赖：异步测试宏与虚拟时钟（test-util），futures 供按路径属性并入的共享测试
  桩库（源在核心库 tests/stubs/，K5 定案的单源消费）。

## 传输安全提供方切换（2026-12-23，后量子密钥交换）

- reqwest 特性从 `rustls-tls-native-roots` 换成 `rustls-tls-native-roots-no-provider`，
  并新增 rustls 直接依赖（`aws_lc_rs` + `prefer-post-quantum` + `std` + `tls12`，
  关默认集写法不变）：原特性隐式钉死环后端（ring），而 ring 无 ML-KEM 实现，
  密钥交换只有经典组——对“先截获后解密”（harvest now, decrypt later）无防护。
- aws-lc-rs 后端自带混合组 X25519MLKEM768，“优先后量子”特性（rustls 0.23.27 起
  进默认集）使其在握手中排第一；对只支持经典组的服务端，客户端以混合组内经典半
  （X25519）作第二密钥份额一轮完成协商，无额外往返。
- 此前 2026-09-18 的取舍（选环后端避开 aws-lc-rs 的 cmake/NASM 构建链）按代价
  重估后反转：本机与持续集成都能补齐 cmake（pip wheel 即可，NASM 限 Windows 且
  托管运行器自带），构建链成本一次性；量子对手的截获风险随流量逐日累积。
- 无内建提供方特性下 reqwest 构建客户端时若缺省提供方未就位会直接中止
  （`panic!`，源码实证，不再静默回落），故装配函数见 lib.rs 的 `ensure_tls_provider`。
- 环后端（ring）仍留在锁定文件属正常：按全部目标（含 wasm32）解析时 reqwest 的
  网页汇编变体仍取环后端，锁定条目按全目标并集记录；宿主目标的依赖图已无
  ring（`cargo tree -i ring` 零命中），不会被编译进桌面产物。
