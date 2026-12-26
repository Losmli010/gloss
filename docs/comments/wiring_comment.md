# wiring.rs 决策记录

> 按符号锚定（不写行号，防漂移）。改到相关代码时同步更新本文件。
> 组装段助手（通道分发、预检、事件线程装配与后台装配）；`main` 只留启动骨架与配置/服务装配，“拿到唤醒句柄之后才能做的事”都收在这里。

## DOCK_ICON_PNG / install_app_icon

- `DOCK_ICON_PNG`：开发期 Dock 图标——与打包用的 `assets/icons/Gloss.icns` 同一份设计的 PNG 版本（生成方式见 scripts/dev/build_app_icon.py）。内嵌进二进制而非运行时读盘——非 bundle 运行时没有资源目录可信（约 9 KB，值这个体积）。
- `install_app_icon`：装开发期 Dock 图标（非 bundle 运行时才有实际效果）。失败只降级记日志且带因（错误值随日志字段留痕，2026-10-30 端口对齐后 `install` 返回 `Result`）：图标是外观，不该拦住启动——端口契约见 `gloss_core::ports::AppIcon`。

## preflight_accessibility

- 启动期权限预检（启动骨架第 1.5 步）：缺失即弹系统授权引导对话框（内含“打开系统设置”入口）。必须在建 tap 之前调用——授权对话框非阻塞，先弹引导再装配事件源，避免 tap 建立期的日志与事件被引导动作穿插。

## preflight_and_tap

- 启动期预检与事件 tap 建立：先做辅助功能预检与引导（唯一的取材授权项），再建 tap——tap 的建立结果同步可知（等待是通道事件且有界，无用户交互），tap 在这里先建好，事件线程稍后才消费其产物；等待期间的手势事件在通道里有界排队。返回启动时刻的授权状态（密钥预热门控的依据）与 tap 产物。

## resolve_system_locale

- 系统语言只在启动期读一次（改系统语言要重启）：配置里的 `Language::System` 要拿它落定成具体的 `Locale`（prompt 模板语言与界面文案表共用）。适配器对“拿不到偏好语言”按英文兜底，因此没有失败面。

## ChannelHalves / distribute_channels

- `ChannelHalves`：四通道的线程对端——App 持端点（随 `distribute_channels` 一并返回），事件线程与 tokio 消费桥持这些原始句柄，组装回调内经 `Assembly` 启动时消费。
- `distribute_channels`：拆分四通道端点——App 持 ① 收 / ② 发 / ③ 发 / ④ 收；事件线程持 ① 发 / ② 收 / ④ 发（组装进 sink）；tokio 消费循环持 ③ 收 / ④ 发。
- 退出协议不变量（2026-11-17，架构重构 B1/B2 改写为“显式释放顺序”）：事件线程只在通道②的发送端全部释放（Disconnected）后退出，汇合发生在事件宿主（`EventHost`）的 Drop 里。退出顺序由入口代码显式表达——`gloss_app::app::run` 返回即应用壳（连同其 endpoints，通道②的唯一发送端）已释放，`run_event_loop` 此时先收尾后台运行时、再显式 `drop(host)` 汇合；不再依赖应用壳结构体字段的声明顺序（旧口径：endpoints 字段恰好声明在 env 之前，挪动即挂死），汇合只等发送端释放这一件事。锁定测试见平台层 bootstrap 测试记录。

## Assembly

- 组装段的在途资源与后台存活句柄：`Assembly::on_waker` 在 EventLoop 建好后启动 tokio 消费桥与事件线程，把存活句柄记回，事件循环结束后由调用方统一收尾。
- `task_cache`（2026-11-04）：任务产物缓存的共享实例——组装点在 `run_event_loop` 里经 `shared_task_cache` 按配置快照建一次，一份随组装回调进消费桥，一份在 `app::run` 主句柄之外直交给 App（Env）。单实例两持方：桥侧读写在消费循环里，App 侧只读（提交落卡后判“缓存命中免确认”，见 flow/task.rs）。缓存必须先于 EventLoop 存在——app::run 在组装回调之前就要构造 App。
- `runtime_store`：与 App 共享同一份存储实例——预热读密命中引擎的同一份进程内缓存（密钥不经快照，见 gloss-app 的 Env）。
- `clipboard_watch_enabled`：剪贴板图片哨兵的共享开关位——按启动快照初始化，一份交给 App（设置页保存成功时置位，热切换不重启），一份随组装回调与哨兵源同造。
- `accessibility_ready`（2026-11-17，架构重构 B3 随动）：启动预检的授权状态随 `Assembly` 在途，事件线程装配时作为权限观察闭包的武装参数（`watch(!accessibility_ready)`——启动期已授权的会话不再轮询授权）。取材侧的映射逻辑住应用层编排（`gloss_app::flow::acquire`），见其决策记录。

## Assembly::on_waker

- EventLoop 建好后的后台装配：Dock 图标、更新唤醒出口、tokio 消费桥与事件线程。后两者的存活句柄记回 self，事件循环结束后由调用方统一收尾。
- Dock 图标在这里装：macOS 的 NSApplication 单例只允许在 EventLoop 建好之后访问，而本回调是主线程上第一个满足该时机的点（app::run 建完 EventLoop 就回调它，早于任何窗口创建）。
- 更新子系统的唤醒出口：相位迁移时请求设置窗重绘。

## start_bridge

- tokio 消费桥：任务服务、缓存（缓存站点归桥；实例即 `shared_task_cache` 建好的共享份，TTL 在那里取配置快照、手改超出上限的值按上限钳制）与共享密钥存储接进消费循环。回传事件入队时靠 waker 唤醒睡在事件循环里的主线程。
- 消费桥装配失败是启动硬错误：commands_rx 随失败被 drop，通道③没有消费者，用户触发的任务会静默石沉大海。与 build_service 同一失败出口——`?` 上抛，报错退出而非带病运行。

## shared_task_cache（2026-11-04）

- 任务缓存的单例构造点：TTL 取配置快照并按上限钳制，实例在 `run_event_loop` 创建后分两路（消费桥、App Env）。原 TTL 逻辑住在 start_bridge，随“App 侧也要读同一实例”整体上移——钳制与快照读取只有这一处，两持方不会拿到 TTL 不同的两份缓存。

## start_event_thread

- 事件线程装配（2026-11-17，架构重构 B3 改写）：本函数只留装配骨架——经宿主构造取材包（`EventKit`），把端口对象（权限观察闭包、手势源、剪贴板监视、降级标志、文本与图片读取器）交给应用层编排的取材段（`gloss_app::flow::acquire`），把它返回的事件源闭包逐个装箱进事件源清单（平台层 `EventSource` 对 `FnMut() -> Vec<P>` 有统括实现），把命令处理器适配成事件线程形状——`EventSink` 在装配点换成发送闭包（应用层不认识平台类型）。事件源映射、降级一次性闩锁、取材命令分派、日志分流与“先发通道④事件、后还原剪贴板”的时序全在应用层取材段，见 `acquire_comment.md`。
- 剪贴板图片哨兵源与取材读取器在此同造：① 观察记录经共享句柄交给读取器比对竞态；取材轮次抑制闩锁经共享句柄交给文本取材处理器置位（见 clipboard 模块）。

## 装配收敛（2026-11-05，Windows 移植 P1 · 方案 D3）

- 组装段只经装配句柄（`Platform`）取平台能力，本模块成为全入口唯一引用 `gloss_platform::bootstrap` 的地方（P1 验收硬指标：`crates/gloss-app/src` 与 `src/` 各只剩装配契约一处引用）；平台具体类型（鼠标源、组合读取器、剪贴板监视与图片读取、权限、语言、图标、场景探针）的 import 全部移除。
- `connect`／`load_config`／`run_event_loop` 从进程入口迁入本模块：入口只留启动骨架、日志目录与引擎服务装配；平台句柄在日志就绪后构造（只做廉价装配，里程碑序不变），预检与手势监听仍在其既有位置调用（`preflight_and_tap`）。
- `Assembly` 缩为桥与更新装配（服务、任务缓存、运行时密钥存储、更新句柄、预检结果、剪贴板开关、后台运行时）；鼠标源与降级标志、事件线程句柄归平台句柄——事件线程的汇合随句柄释放在应用壳退出路径完成，入口不再显式汇合（线程停止日志不变）。
- `start_event_thread` 取平台句柄可变引用：事件汇点经句柄构造，取材包（`EventKit`）一次构造互连后按值分交给命令处理器与事件源闭包。

## ensure_desktop_shortcut（2026-11-10，Windows 移植 P3b 后续）

- 组装段（`on_waker`）与 `install_app_icon` 并列的桌面入口装配：调 `DesktopShortcut::ensure` 幂等重建桌面快捷方式；失败只降级记日志且带因，不阻断启动——与图标装配同一降级口径，端口契约见 `gloss_core::ports::DesktopShortcut`。

## 装配契约拆分随动（2026-11-17，架构重构 B1/B2）

- 入口只持事件宿主（`EventHost`）：`run_event_loop` 解构装配包装
  （`Platform { ports, mut host }`），端口袋（`PlatformPorts`）按消费方
  一次分发——菜单与剪贴板写入端口随应用环境结构（`AppEnv`，2026-11-17
  方案 B2 由入口在本模块直接构造）交 `gloss_app::app::run`（应用层只收
  端口对象，gloss-app 不再依赖 gloss-platform）；图标、桌面入口与权限
  探针这三个只在入口使用的端口移入 `Assembly`（`install_app_icon`/
  `ensure_desktop_shortcut`/`preflight_and_tap` 改收端口引用）；配置与
  密钥存储在 `load_config`（改收端口袋引用）时取用。事件汇点构造与事件
  线程拉起改经宿主（`EventHost::event_sink`/`spawn_event_thread`/
  `event_kit`）。
- 退出顺序：`run` 返回 → `drop(assembly.command_runtime)` → 显式
  `drop(host)` 汇合事件线程 → 返回结果。行为零变化：新旧口径的汇合时机
  相同，差别只在旧口径依赖应用壳字段声明顺序（隐式），新口径由入口代码
  显式表达（详见 ChannelHalves 节的退出协议不变量）。
- `on_waker` 回调改收唤醒句柄：组装回调闭包（`|waker| assembly.on_waker(
  waker, halves, &mut host)`）自己持有宿主可变引用与通道对端，事件循环
  入口不再认识平台类型。

## 取材流程迁出（2026-11-17，架构重构 B3）

- 事件源映射、监听降级一次性提示、取材命令分派、`AccessibilityDenied`
  与其余错误的日志分流、以及“先发通道④事件、后还原剪贴板”的时序整体
  迁入应用层编排（`crates/gloss-app/src/flow/acquire.rs`），随迁的决策
  与测试记录见 `acquire_comment.md` 与 `acquire_tests_comment.md`（以
  `git mv` 自本文件迁出，沿革保留）。
- 入口文件头“不含业务逻辑”的声明随之兑现：组装段只剩装配骨架——交端
  口对象、装箱事件源闭包、适配发送闭包、拉起线程。

## memory_relief 进应用环境（2026-12-10，macOS 内存驻留治理）

- 端口袋的 `memory_relief` 随 `PlatformPorts` 解构直入 `AppEnv`：应用层在
  浮层收起出口消费，组装段只搬运不调用，与菜单、剪贴板写入两口的同形。

## 单实例认领（2026-12-26，Linux 移植 M0-05）

- `claim_single_instance`：认领流程的收口——认领一次定角色（副实例请求主
  实例现身并报正常退出，主实例继续装配），认领错误按启动硬错误上抛（与
  `build_service` 同一失败出口：报错退出而非带病运行）。现身请求失败只留
  警告痕、照常退出——副实例退出不依赖对方应答，请求是尽力而为。
- 调用时点在进程入口的平台连接之后、配置装配之前（方案 5.11）：认作副实
  例时托盘、事件线程、后台运行时都还没建，退出路径零装配残留。
- `Assembly.instance` 与激活登记：实例守卫随端口袋解构进组装态、活到应用
  壳退出（系统（Linux）下连接随守卫存活，提前释放会让出总线名）；`on_waker`
  的第一件事就是登记激活回调（拿到唤醒句柄的最早时点，缩小副实例在登记
  前现身而扑空的窗），回调只做一次投递（`Waker::open_settings` 送打开设置
  用户事件，主线程消费）。
- 入口的启动骨架只加一行认领分派（副实例提前返回），里程碑序不变。
