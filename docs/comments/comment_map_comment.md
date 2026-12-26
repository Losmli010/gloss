# comment_map 决策记录

> 按符号锚定（不写行号，防漂移）。改到相关代码时同步更新本文件。
> 本文件随仓库跟踪（docs/comments/ 入库），改名与合并用 git mv 保留历史；文件内不留指向本文件的指针。

## 跟踪清单枚举委托统一出口（2026-11-14，方案 F3）

- `tracked_files` 委托 `gate_report.tracked_files`：`git ls-files -z` 加空字节分割与容错解码此前在多脚本各写一遍，本模块是其中一处且在门禁消费方直调时裸抛 `CalledProcessError`（不经统一退出码）；委托后 git 失败按无法完成判定失败关闭——统一诊断出口打 `error[INFRA]` 条目、退出码三，命令行与门禁消费方看到同一失败形态。
- 命令行入口（main）原先的 try/except 打一行消息返回三随之移除：失败打印与退出码全走统一出口，本模块不再自带第二套基础设施失败形态。
- `detect_root` 的“脱离版本库退回工作目录”是显式降级（探测失败本身不算故障），保留不动；随后的清单枚举在非版本库目录照常失败关闭，两段语义不冲突。
- 本模块迁入门禁桶的注释子包（scripts/hooks/comments/）后，共享模块（gate_report）引入走宿主桶根的标准引导（子包文件上溯一层插桶根），与子包判罚脚本同款；此前的跨桶注入（自开发桶插门禁桶根）随依赖单向化消亡。

## 位置归入门禁子包（2026-11-30）

- 本模块是注释纪律门禁生态的映射单点，被记录名门禁当库导入——住在开发桶（scripts/dev/）造成门禁与工具双向缠绕，桶边界名存实亡；随脚本目录重构迁入注释子包，与记录名门禁（check_record_names）同包，跨桶边清零，依赖方向收敛为单向。脚本依赖规则（SCRIPT-DEP）与路径引导规则（SCRIPT-BOOTSTRAP）的定案形态自此对本模块生效。

## 内存减压端口两侧实现的家族前缀（2026-12-10）

- 登记表新增两行：`crates/gloss-platform/src/macos/memory.rs` → `macos_memory`、
  `crates/gloss-platform/src/windows/memory.rs` → `windows_memory`——两侧平台
  目录的镜像实现同名撞名，与快捷方式装配（macos_shortcut）同策按家族前缀
  消歧，平台实现族各自持一套决策口径。

## 文档适配器的家族前缀（2026-12-20，整篇记录接进文档门禁）

- 语言规范库文档适配器与核心库语言门整篇件撞名（裸名 document 已归语言门
  件），适配器按家族前缀登记（language_spec_document）；文档测试件裸名
  （document_test）无撞名，不登记前缀。

家族登记表随文献批次（8.2）加一行：规范分包著录项目匹配器（match/fields.rs）
与设置字段表、文献字段扫描件三方撞名，匹配器按家族前缀（match_fields）登记，
裸名仍留设置件。

## 系统（Linux）端口批次的家族前缀（2026-12-26，Linux 移植 M0-02）

- 系统（Linux）目录补四个公开模块与协议底座：locale、scene、shortcut、
  storage（含 storage/secret）与 x11/mod 六个源文件，全部与另两个平台的
  同名模块或共享层撞名（裸名归系统（macOS）与共享层），照骨架批次的
  同策按家族前缀登记（linux_locale、linux_scene、linux_shortcut、
  linux_storage_mod、linux_storage_secret、linux_x11_mod），三平台镜像族
  各持一套决策口径。

## 剪贴板图片哨兵批次的家族前缀（2026-12-26，Linux 移植 M0-03）

- 系统（Linux）目录补剪贴板三件（clipboard/mod、clipboard/watch、
  clipboard/image）与协议底座的选区传输件（x11/selection）：前三个与另
  两个平台的剪贴板子模块撞名，选区传输件与核心层选区剪贴板件、系统
  （macOS）选区剪贴板件撞名（裸名 selection 的取用面另有归属），照骨架
  与端口批次的同策按家族前缀登记（linux_clipboard_mod、
  linux_clipboard_watch、linux_clipboard_image、linux_x11_selection）。
  建档命令对未登记的新文件按裸名派生撞名记录，先登记映射再建档。
