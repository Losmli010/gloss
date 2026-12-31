# lib.rs 决策记录

> 按符号锚定（不写行号，防漂移）。改到相关代码时同步更新本文件。

## 按编译目标的模块分派（2026-11-05，Windows 移植 P0 §3.1）

- 平台实现按目录分派：`mod macos` / `mod windows` / `mod linux` 各带 `#[cfg(target_os…)]`，入口再把所选目录的子模块重新导出为平台无关路径（`pub use macos::{appearance, …}`）——消费方 `gloss_platform::<module>` 的 import 面不随目标变化，平台差异只在本文件与各级 mod.rs 的 `#[cfg]` 属性上，业务文件内部零 cfg。
- `ffi` 经 `pub(crate) use` 单独重导出：macos 内部 `pub(crate) mod ffi` 加包内重导出让迁入文件里的 `crate::ffi::…` 路径一字不改（FFI 唯一落点规则不变）。
- `live_test_support`（辅助功能授权快失败）随 macOS 目标门控（`all(test, target_os)`）：消费它的 live 测试全在 macos/ 目录内。
- linux/ 只留空占位且不重导出模块：该目标的可编译面到适配器库为止（见 linux_mod 记录）。

## 装配契约模块（2026-11-05，Windows 移植 P1 · 方案 D3）

- 新增装配契约目录（bootstrap）的声明：只在系统（macOS）与系统（Windows）目标编译，公开为 `gloss_platform::bootstrap`——入口与应用层经它取平台装配句柄，本入口的平台模块再导出面（appearance、clipboard 等）保持不动，供平台内装配与测试引用。

## shortcut 模块随平台分派（2026-11-10，Windows 移植 P3b 后续）

- 新子模块 `shortcut`（桌面入口装配）随两侧平台目录声明并重新导出为平台无关路径，与既有能力模块同一套分派写法；系统（macOS）侧为恒无操作镜像。

## ffi 引用路径统一（2026-11-12，架构重构 A7 P0）

- 系统（Windows）侧两处迁入文件（桌面入口装配与存储密钥半边）由
  `crate::windows::ffi` 改走包内重导出口径（`crate::ffi`），与其余全仓
  一致；重导出形态（`pub(crate) use`）与“FFI 唯一落点”规则不变。

## 平台层桩副本删除（2026-11-12，架构重构 A7 P0）

- `stubs` 模块（`#[path]` 并入的 tests/stubs/ 端口桩副本）删除：平台层
  此前唯一持桩方是这份副本，无任何测试引用，只为漂移门禁的可比对象而
  存在；共享桩语义归核心库与应用层两份（桩漂移门禁的比对对象同步收窄，
  夹具与记录登记表随动），平台层不再持桩。此前“stubs 模块”小节随之
  退役。

## 平台中立共享层（2026-11-14，架构重构 A3）

- 新增共享层目录（common）的声明：与 bootstrap 同以 `any` 目标门控编译，
  公开为 `gloss_platform::common`——两侧零差异的业务逻辑（配置存储）宿主
  于此，平台目录把各自的密钥半边绑定到共享形状上；声明面（目录级门控）
  在本文件，条目文件内部零 cfg。

## 系统（Linux）共享骨架开门（2026-12-25，Linux 移植 M0-01）

- `event_thread` 的门扩到三平台：Linux 的节拍循环宿主（linux/events）以
  函数指针把宿主传给骨架的 `spawn`，骨架零改动。
- `common` 的门按“三平台各一项”落为 Linux 独立声明项，带目标内的
  `allow(dead_code)`：共享层里只经装配契约（bootstrap）消费的条目
  （组合取材、兜底、哨兵、手势脚手架与密钥编排的 pub(crate) 面）在
  Linux 的装配契约开门前没有调用方，判罚会在该目标整层误红。豁免只压
  dead_code 一条 lint、只及 Linux 目标，共享层文件零改动。2026-12-27
  （移植 M0-06 装配开门随动）起两处豁免一移一留：event_thread 随开门
  全部条目有调用方，豁免移除；common 仍留——剩余死面恰为只经取材绑定
  消费的三件（组合通道 acquire、监听脚手架 spawn_listening 及同族、模拟
  复制兜底板，common/fallback.rs、common/composite.rs、common/gesture.rs
  合计 36 项），提供方接线（里程碑 M1/M2）批次移除。2026-12-31（移植
  整体复审修复）豁免移除：M1/M2 的取材绑定与事件选区接线（#459-#471）
  已把剩余死面全部接上调用方，`cargo check`（含测试目标口径）零警告，
  模块级豁免反而会静音共享层未来新增的死代码，三平台 common 门形态
  随之对齐；门仍收在分派点，不改共享文件。
- 装配契约（bootstrap）的门保持两平台：Linux 的同名镜像面（存储、场景、
  语言、菜单、剪贴板、选区等）随后续批次落位，补齐前装配契约会因缺模块
  编不过，开门属后续任务。
- Linux 重导出块当前只含四个已落位模块（appearance、events、memory、
  permissions），与另两个平台的十一个不等：相等性由模块面核对门禁在
  面补齐后判罚。

## 托盘族目录开门（2026-12-26，Linux 移植 M0-04）

- 恰好两平台（系统（Windows）与系统（Linux））同形的托盘菜单按族目录约定
  落位：`tray` 的门落在本文件（`any(target_os = "windows", target_os =
  "linux")`），实现体住托盘族目录，两个平台目录的同名菜单模块各留一行别
  名；日后再现这类功能，照此各建族目录、门只写在本文件。
- 系统（Linux）的重导出块补 `menu` 一项，与另两个平台的模块名集合对齐；
  系统（macOS）的应用菜单不参与上提，模块名照旧。

## instance 重导出（2026-12-26，Linux 移植 M0-05）

- 三个平台重导出块各补 `instance` 一项（单实例认领端口，D4）：模块名集合
  三平台继续相等，装配契约经平台无关路径取用各平台的守卫实现。

## 装配契约门改三平台（2026-12-27，移植 M0-06 装配开门随动）

- `bootstrap` 的目标门由双平台改为三平台各一项（方案 4.2 的 lib.rs 改动清
  单项）：取材链路的触发源与取材器以如实降级形态先落（见 linux_mouse 与
  linux_composite 记录），装配契约自此单一形状编译于三平台；入口与根包自
  此在系统（Linux）可编译。系统（Linux）重导出块补 `selection` 项。
