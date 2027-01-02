#!/usr/bin/env python3
"""注释记录命名映射：源文件与注释记录文件名之间双向映射的单一事实源，
命名助手（本脚本命令行）与记录名门禁共用同一函数。映射细则、撞名裁决与
登记表住记录文件，本文件头只留总纲：裸名默认取源文件名去扩展名，汇编模
块文件取父目录名作前缀，跨文件同名按语义家族前缀消歧并在登记表显式登记，
登记表是唯一裁决处，未登记的撞名由体检与门禁判罚；每个源文件对应决策与
测试一对记录名，测试目标与内联测试同规，另有少量自由主题记录（登记表、
豁免留痕、重构记录）不锚定单一源文件，同样在登记表之列。

用法：python3 scripts/hooks/comments/comment_map.py <path>，打印规范记录路径；
python3 scripts/hooks/comments/comment_map.py --ensure <path>，缺档时按标准前言建档；
python3 scripts/hooks/comments/comment_map.py --reverse <record>，反查源文件路径；
python3 scripts/hooks/comments/comment_map.py --doctor --fix，全量体检并删除陈旧记录。

退出码：零通过，一发现待处理项，二用法错误，三无法完成判定。
"""

from __future__ import annotations

import os
import subprocess
import sys

_HOOKS = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
if _HOOKS not in sys.path:
    sys.path.insert(0, _HOOKS)

import gate_report  # noqa: E402

RECORD_DIR = os.path.join("docs", "comments")
RECORD_SUFFIX = "_comment.md"
TESTS_INFIX = "_tests"
MOD_STEM = "mod"

# 语义家族前缀登记表：源文件相对路径到记录裸名的全覆盖映射。
# 撞名组内每个成员都必须在此登记（含暂无记录的成员），未登记的撞名会被
# 体检与门禁判罚；登记即裁决，新增撞名时先补表再建记录。
FAMILY_STEMS: dict[str, str] = {
    # 应用样式设置的字段表与规范分包文献判读的字段扫描件撞名：裸名（fields）
    # 留给应用样式件，文献字段扫描件按家族前缀登记
    "crates/gloss-app/src/ui/settings/fields.rs": "fields",
    "crates/gloss-plumb/src/scan/document/bib/fields.rs": "bib_fields",
    # 规范分包著录项目匹配器与上面两件三方撞名：匹配器按家族前缀登记
    "crates/gloss-plumb/src/match/fields.rs": "match_fields",
    # 根构建脚本与规范分包构建脚本撞名：裸名（build）留给根包
    "build.rs": "build",
    "crates/gloss-plumb/build.rs": "plumb_build",
    # 包指纹件与命令行指纹命令撞名：命令行侧按家族前缀登记
    "crates/gloss-plumb/src/pack/fingerprint.rs": "fingerprint",
    "crates/gloss-plumb/src/bin/plumb/fingerprint.rs": "plumb_fingerprint",
    # 核心库领域防护、规范分包守卫体与裁决层分流守卫三件撞名：按家族前缀消歧
    "crates/gloss-core/src/domain/guard.rs": "guard",
    "crates/gloss-plumb/src/match/guard.rs": "plumb_match_guard",
    # 核心库领域防护与规范分包命名守卫名册撞名：名册按家族前缀登记
    "crates/gloss-plumb/src/match/guards.rs": "plumb_guards",
    # 评测结算件与语言门契约结构件撞名：裸名（contract）留给评测结算件，语
    # 言门契约结构件按家族前缀登记（批六旧件改指新增）
    "crates/gloss-eval/src/contract.rs": "contract",
    "crates/gloss-core/src/pipeline/lang_gate/contract.rs": "lang_gate_contract",
    # 语言门审计件与安全审计侧配置撞名：裸名（audit）留给语言门审计件，审计侧配置按家族前缀登记
    ".cargo/audit.toml": "config_audit",
    # 根清单与各分包清单撞名：裸名（Cargo）留给根包
    "Cargo.toml": "Cargo",
    "crates/gloss-app/Cargo.toml": "gloss-app_Cargo",
    "crates/gloss-core/Cargo.toml": "gloss-core_Cargo",
    "crates/gloss-eval/Cargo.toml": "gloss-eval_Cargo",
    "crates/gloss-llm/Cargo.toml": "gloss-llm_Cargo",
    "crates/gloss-platform/Cargo.toml": "gloss-platform_Cargo",
    "crates/gloss-plumb/Cargo.toml": "gloss-plumb_Cargo",
    "crates/gloss-verify/Cargo.toml": "gloss-verify_Cargo",
    "fuzz/Cargo.toml": "fuzz_Cargo",
    # 根自述与图标资产自述撞名
    "README.md": "README",
    "assets/icons/README.md": "icons_README",
    # 约束门禁、语言规范库与注释门禁子包的包初始化脚本撞名
    "scripts/hooks/language_spec/__init__.py": "language_spec_init",
    "scripts/hooks/comments/__init__.py": "comments_init",
    "scripts/hooks/i18n/__init__.py": "i18n_init",
    # 文案门禁子包与约束门禁子包的命令入口脚本撞名
    "scripts/hooks/constraints/__main__.py": "constraints_main",
    "scripts/hooks/i18n/__main__.py": "i18n_main",
    # 应用入口、评测命令行入口、站点脚本入口与规范引擎命令行入口四方撞名
    "src/main.rs": "main",
    "crates/gloss-plumb/src/bin/plumb/main.rs": "plumb_main",
    "crates/gloss-eval/src/main.rs": "eval_main",
    "web/assets/main.js": "web_main",
    # 站点样式与站点页面按家族前缀登记（应用样式目录化后无撞名）
    "web/assets/style.css": "web_style",
    "web/index.html": "web_index",
    # 应用样式色板与代码高亮色板撞名：语义色板按家族前缀登记
    "crates/gloss-app/src/ui/style/palette.rs": "style_palette",
    "crates/gloss-app/src/ui/code_hl/palette.rs": "code_hl_palette",
    # 核心库语言门整篇件、规范分包结构层文档要素表与闭环层整篇输入面三方撞名：
    # 语言门件保持裸名，新件按家族前缀登记（批七文档场景新增）
    "crates/gloss-core/src/pipeline/lang_gate/document.rs": "document",
    "crates/gloss-plumb/src/scan/document.rs": "scan_document",
    "crates/gloss-plumb/src/engine/document.rs": "engine_document",
    "scripts/hooks/language_spec/document.py": "language_spec_document",
    # 性能指标脚本（评测指标模块已随执行编排收编退役，无撞名）
    "scripts/perf/metrics.py": "metrics",
    # 核心库数据源派生模块与约束门禁语言规范域撞名：约束域带家族前缀
    "crates/gloss-core/src/pipeline/langspec.rs": "langspec",
    "scripts/hooks/constraints/langspec.py": "constraints_langspec",
    # 集成测试目标与运行时管线模块撞名：测试目标带集成前缀
    "crates/gloss-app/tests/pipeline.rs": "pipeline_integration",
    # 剪贴板家族：选区剪贴板、剪贴板子模块与浮层图像卡撞名；图片归一化
    # 上移共享层后入组：共享侧持语义裸名，绑定侧带平台前缀
    "crates/gloss-platform/src/macos/selection/clipboard.rs": "selection_clipboard",
    "crates/gloss-platform/src/common/image.rs": "image",
    "crates/gloss-platform/src/macos/clipboard/image.rs": "macos_clipboard_image",
    "crates/gloss-platform/src/macos/clipboard/mod.rs": "clipboard_mod",
    # 文案门禁的行扫描件与界面数学排印的定界符扫描件撞名：裸名（scan）留给
    # 文案门禁，界面侧按家族前缀登记
    "scripts/hooks/i18n/scan.py": "scan",
    "crates/gloss-app/src/ui/math/scan.rs": "math_scan",
    # 哨兵共享层上移后与平台绑定文件撞名：共享层持语义裸名，绑定侧带平台前缀
    "crates/gloss-platform/src/macos/clipboard/watch.rs": "macos_clipboard_watch",
    "crates/gloss-platform/src/common/clipboard_watch.rs": "clipboard_watch",
    # 代码高亮兜底着色与模拟复制兜底流程撞名：高亮侧按既有代码高亮（code_hl）
    # 家族前缀，平台共享层持语义裸名
    "crates/gloss-app/src/ui/code_hl/fallback.rs": "code_hl_fallback",
    "crates/gloss-platform/src/common/fallback.rs": "fallback",
    # 终类门族与恰两平台同形的托盘族同构：骨架单源住族模块，名单与探针留平台
    "crates/gloss-platform/src/terminal_gate.rs": "terminal_gate",
    # 组合取材上移共享层后与两侧绑定文件撞名：共享层持语义裸名，绑定侧带平台前缀
    "crates/gloss-platform/src/common/composite.rs": "composite",
    "crates/gloss-platform/src/macos/selection/composite.rs": "macos_composite",
    "crates/gloss-platform/src/windows/selection/composite.rs": "windows_composite",
    "crates/gloss-platform/src/linux/selection/composite.rs": "linux_composite",
    "crates/gloss-app/src/ui/popup/image.rs": "popup_image",
    "crates/gloss-app/src/ui/popup/icon.rs": "popup_icon",
    "crates/gloss-app/src/ui/popup/note.rs": "popup_note",
    "crates/gloss-app/src/ui/popup/mod.rs": "ui_popup_mod",
    # 引擎模块与各包测试桩同名：测试桩家族共用一份记录
    "crates/gloss-core/src/pipeline/engine.rs": "engine",
    "crates/gloss-app/tests/stubs/engine.rs": "stubs_engine",
    "crates/gloss-core/tests/stubs/engine.rs": "stubs_engine",
    # 端口契约模块与各包测试桩同名
    "crates/gloss-core/src/contract/ports.rs": "ports",
    "crates/gloss-app/tests/stubs/ports.rs": "stubs_ports",
    "crates/gloss-core/tests/stubs/ports.rs": "stubs_ports",
    # 各包测试桩目录同名模块：多包共用一份记录
    "crates/gloss-app/tests/stubs/mod.rs": "stubs_mod",
    "crates/gloss-core/tests/stubs/mod.rs": "stubs_mod",
    # 修复轮共享骨架与提示词修复区撞名：提示词修复区带家族前缀
    "crates/gloss-core/src/pipeline/repair.rs": "repair",
    "crates/gloss-core/src/pipeline/prompt/repair.rs": "prompt_repair",
    # 标准登记表与文案表装入注册脚本撞名：标准登记表带家族前缀
    "crates/gloss-plumb/pack/standards/registry.toml": "standards_registry",
    "scripts/hooks/i18n/registry.py": "registry",
    # 语言门的文本模块与规范引擎纯词汇层的文本视图撞名：规范侧带分包前缀
    # 应用界面上下文件与规范分包上下文谓词件撞名：家族前缀消歧
    "crates/gloss-app/src/ui/context.rs": "ui_context",
    "crates/gloss-plumb/src/context.rs": "plumb_context",
    # 规范分包修复件的引导表与装载边界的引导覆盖夹具撞名：修复件侧带家族前缀
    "crates/gloss-plumb/src/repair/guide.rs": "repair_guide",
    "crates/gloss-plumb/src/core/text.rs": "plumb_text",
    # 领域防护与规范引擎裁决层的约束分流撞名：规范侧带分包前缀
    "crates/gloss-plumb/src/solve/guard.rs": "plumb_guard",
    # 评测报告与规范引擎闭环层的报告撞名：规范侧带分包前缀
    "crates/gloss-eval/src/report.rs": "report",
    "crates/gloss-plumb/src/engine/report.rs": "plumb_report",
    # 任务模块：核心库任务与界面流任务撞名
    "crates/gloss-core/src/domain/task.rs": "task",
    "crates/gloss-app/src/flow/task.rs": "flow_task",
    # 各包库入口撞名：决策与测试记录锚定在（gloss-platform）；传输分包的库入口
    # 由核心库传输模块迁入，记录沿迁移前的家族名带包前缀
    "crates/gloss-platform/src/lib.rs": "lib",
    "crates/gloss-app/src/lib.rs": "app_lib",
    "crates/gloss-core/src/lib.rs": "core_lib",
    "crates/gloss-llm/src/lib.rs": "llm_lib",
    "crates/gloss-eval/src/lib.rs": "eval_lib",
    "crates/gloss-plumb/src/lib.rs": "plumb_lib",
    "crates/gloss-verify/src/lib.rs": "verify_lib",
    # 适配器层的平台目录镜像：系统（Windows）实现与系统（macOS）实现同名
    # 撞名，平台侧按家族前缀登记（平台实现族各自持一套决策口径）
    "crates/gloss-platform/src/windows/clipboard/mod.rs": "windows_clipboard_mod",
    "crates/gloss-platform/src/windows/clipboard/image.rs": "windows_clipboard_image",
    "crates/gloss-platform/src/windows/clipboard/watch.rs": "windows_clipboard_watch",
    "crates/gloss-platform/src/windows/events/mod.rs": "windows_events_mod",
    "crates/gloss-platform/src/windows/events/mouse.rs": "windows_mouse",
    "crates/gloss-platform/src/linux/events/mouse.rs": "linux_mouse",
    # 系统语言档位映射上移共享层后与系统（macOS）实现裸名撞名：
    # 共享映射带共享前缀，平台读取器（macOS 侧）持语义裸名
    "crates/gloss-platform/src/common/locale.rs": "common_locale",
    "crates/gloss-platform/src/windows/locale.rs": "windows_locale",
    # 托盘菜单随托盘族（tray）上提后三方同名：实现持族前缀，两个平台目录
    # 的别名模块各持平台前缀，系统（macOS）的应用菜单持语义裸名
    "crates/gloss-platform/src/tray/menu.rs": "tray_menu",
    "crates/gloss-platform/src/windows/menu.rs": "windows_menu",
    "crates/gloss-platform/src/linux/menu.rs": "linux_menu",
    "crates/gloss-platform/src/windows/permissions.rs": "windows_permissions",
    "crates/gloss-platform/src/windows/scene.rs": "windows_scene",
    "crates/gloss-platform/src/windows/selection/mod.rs": "windows_selection_mod",
    "crates/gloss-platform/src/linux/selection/mod.rs": "linux_selection_mod",
    "crates/gloss-platform/src/windows/selection/clipboard.rs": "windows_selection_clipboard",
    "crates/gloss-platform/src/windows/selection/uia.rs": "windows_uia",
    "crates/gloss-platform/src/windows/selection/clipboard/snapshot.rs": "windows_snapshot",
    "crates/gloss-platform/src/windows/selection/clipboard/restore.rs": "windows_restore",
    "crates/gloss-platform/src/windows/ffi/mod.rs": "windows_ffi_mod",
    "crates/gloss-platform/src/windows/ffi/cred.rs": "windows_ffi_cred",
    "crates/gloss-platform/src/windows/ffi/shell_link.rs": "windows_shell_link",
    "crates/gloss-platform/src/windows/storage/mod.rs": "windows_storage_mod",
    "crates/gloss-platform/src/windows/storage/cred.rs": "windows_storage_cred",
    "crates/gloss-platform/src/windows/shortcut.rs": "windows_shortcut",
    "crates/gloss-platform/src/macos/shortcut.rs": "macos_shortcut",
    # 内存减压端口的两侧实现同名：平台侧按家族前缀登记（与快捷方式装配同形）
    "crates/gloss-platform/src/macos/memory.rs": "macos_memory",
    "crates/gloss-platform/src/windows/memory.rs": "windows_memory",
    # 单实例认领端口的两侧实现同名：平台侧按家族前缀登记（与内存减压同形）
    "crates/gloss-platform/src/macos/instance.rs": "macos_instance",
    "crates/gloss-platform/src/windows/instance.rs": "windows_instance",
    "crates/gloss-platform/src/windows/appearance/mod.rs": "windows_appearance_mod",
    "crates/gloss-platform/src/windows/appearance/icon.rs": "windows_icon",
    # 系统（Linux）移植的骨架批次与另两个平台的同名模块撞名：系统（Linux）
    # 侧按家族前缀登记（三平台镜像族各持一套决策口径）
    "crates/gloss-platform/src/linux/events/mod.rs": "linux_events_mod",
    "crates/gloss-platform/src/linux/permissions.rs": "linux_permissions",
    "crates/gloss-platform/src/linux/memory.rs": "linux_memory",
    "crates/gloss-platform/src/linux/appearance/mod.rs": "linux_appearance_mod",
    "crates/gloss-platform/src/linux/appearance/icon.rs": "linux_icon",
    # 系统（Linux）移植的端口批次与另两个平台的同名模块撞名：系统（Linux）
    # 侧按家族前缀登记（三平台镜像族各持一套决策口径；协议底座取父目录名）
    "crates/gloss-platform/src/linux/locale.rs": "linux_locale",
    "crates/gloss-platform/src/linux/scene.rs": "linux_scene",
    "crates/gloss-platform/src/linux/shortcut.rs": "linux_shortcut",
    "crates/gloss-platform/src/linux/storage/mod.rs": "linux_storage_mod",
    "crates/gloss-platform/src/linux/storage/secret.rs": "linux_storage_secret",
    "crates/gloss-platform/src/linux/x11/mod.rs": "linux_x11_mod",
    # 无障碍开关批次新增会话总线协议底座目录：总线名无跨平台同名，记录取
    # 机械名（目录名与文件名各自成记录）
    "crates/gloss-platform/src/linux/dbus/mod.rs": "dbus_mod",
    "crates/gloss-platform/src/linux/dbus/a11y.rs": "a11y",
    # 取词主路批次的无障碍协议底座与取材绑定同名（atspi）：绑定侧持语义裸
    # 名，协议底座按目录家族前缀登记（各持一套决策口径）
    "crates/gloss-platform/src/linux/selection/atspi.rs": "atspi",
    "crates/gloss-platform/src/linux/dbus/atspi.rs": "dbus_atspi",
    # 单实例认领端口批次与另两个平台的同名模块撞名：系统（Linux）侧按家族
    # 前缀登记（三平台镜像族各持一套决策口径）
    "crates/gloss-platform/src/linux/instance.rs": "linux_instance",
    # 剪贴板图片哨兵批次与另两个平台的剪贴板子模块撞名：系统（Linux）侧按
    # 家族前缀登记（三平台镜像族各持一套决策口径）
    "crates/gloss-platform/src/linux/clipboard/mod.rs": "linux_clipboard_mod",
    "crates/gloss-platform/src/linux/clipboard/watch.rs": "linux_clipboard_watch",
    "crates/gloss-platform/src/linux/clipboard/image.rs": "linux_clipboard_image",
    # 取材链路如实降级批次与共享层剪贴板写入及平台目录内两份选区模块撞名：
    # 系统（Linux）侧按家族前缀登记（裸名留给共享层写入与平台目录其余成员）
    "crates/gloss-platform/src/linux/selection/clipboard.rs": "linux_selection_clipboard",
    "crates/gloss-platform/src/linux/selection/primary.rs": "linux_selection_primary",
    # 选区宿主拆目录后传输面成子模块：与宿主状态记录按文件家族前缀分开
    "crates/gloss-platform/src/linux/x11/selection/mod.rs": "linux_x11_selection",
    "crates/gloss-platform/src/linux/x11/selection/transfer.rs": "linux_x11_selection_transfer",
    "crates/gloss-platform/src/linux/events/selection.rs": "linux_events_selection",
    # 会话画像与任务会话的壳侧管线状态撞名：壳侧持语义裸名，平台侧按家族
    # 前缀登记
    "crates/gloss-app/src/flow/session.rs": "session",
    "crates/gloss-platform/src/linux/session.rs": "linux_session",
    # 根包基准目标与被测的源模块同名撞名：基准侧带基准前缀，源模块持语义裸名
    "crates/gloss-core/src/pipeline/prompt.rs": "prompt",
    "benches/prompt.rs": "bench_prompt",
    "crates/gloss-core/src/pipeline/lang_gate.rs": "lang_gate",
    "benches/lang_gate.rs": "bench_lang_gate",
    "crates/gloss-app/src/runtime/cache.rs": "cache",
    "benches/cache.rs": "bench_cache",
    "crates/gloss-app/src/runtime/finalize.rs": "finalize",
    "benches/finalize.rs": "bench_finalize",
    "crates/gloss-llm/src/openai/sse.rs": "sse",
    "benches/sse.rs": "bench_sse",
}

# 自由主题记录：不锚定单一源文件的记录裸名（登记表、豁免留痕、重构记录）。
FREE_STANDING_RECORDS = frozenset(
    {
        "gate_rules",
        "waivers",
        "eval",
        "refactor-core-llm-app-layering",
        "refactor_test_coupling",
        "kani_selective_proofs",
        "lookahead_rewrite_ledger",
        "norm_divergence_ledger",
        "c4_style_migration_ledger",
    }
)

# 承载记录的文件面：这些扩展名与特例文件可拥有记录；数据资产
# （提示词、数据集、基线）不在内，为其建档前先在此扩面。
RECORD_SUFFIXES = (".rs", ".py", ".toml", ".yml", ".yaml", ".js", ".css", ".html", ".md")
RECORD_BASENAMES = ("justfile",)
RECORD_PATH_PREFIXES = (".githooks/", ".zcode/hooks/")
EXCLUDED_PREFIXES = ("docs/comments/",)
EXCLUDED_SEGMENTS = ("prompts",)


def carries_records(rel: str) -> bool:
    """源文件是否在记录承载面：按扩展名与特例清单，排除提示词与记录目录。

    助手会话钩子目录（.zcode/hooks/）随仓库跟踪，同样承载记录；其会话
    状态与其余提示词、数据资产不在内。"""
    normal = rel.replace(os.sep, "/")
    if normal.startswith(EXCLUDED_PREFIXES):
        return False
    parts = normal.split("/")
    if any(segment in EXCLUDED_SEGMENTS for segment in parts):
        return False
    if normal.startswith(".zcode/"):
        return normal.startswith(RECORD_PATH_PREFIXES)
    name = os.path.basename(normal)
    if name.endswith(RECORD_SUFFIXES):
        return True
    return name in RECORD_BASENAMES or normal.startswith(RECORD_PATH_PREFIXES)


RECORD_PREAMBLE = (
    "> 按符号锚定（不写行号，防漂移）。改到相关代码时同步更新本文件。\n"
    "> 本文件随仓库跟踪（docs/comments/ 入库），改名与合并用 git mv 保留历史；"
    "文件内不留指向本文件的指针。\n"
)

EXIT_PASS = 0
EXIT_FINDINGS = 1
EXIT_USAGE = 2
EXIT_INFRA = 3


def split_record_name(file_name: str) -> str | None:
    """记录文件名到裸名：不含（_comment.md）后缀的形态返回空，交由调用方判
    非法名。"""
    if not file_name.endswith(RECORD_SUFFIX):
        return None
    return file_name[: -len(RECORD_SUFFIX)]


def is_legal_bare_name(bare: str) -> bool:
    """裸名合法性：非空且不含点（后缀残留）。伪装后缀由对照反向索引（residue_stem）判定，主干本身合法地以下划线扩展名形态结尾的源文件不
    受牵连。"""
    return bool(bare) and "." not in bare


# 伪装后缀对照表：下划线形态到源文件扩展名，残留在反向索引里须解析到同扩
# 展名的源文件才算（主干真以该形态结尾的合法名字不判）。
DISGUISED_SUFFIXES = {
    "_rs": ".rs",
    "_py": ".py",
    "_js": ".js",
    "_css": ".css",
    "_html": ".html",
    "_toml": ".toml",
    "_yml": ".yml",
    "_yaml": ".yaml",
    "_md": ".md",
    "_json": ".json",
}


def residue_stem(bare: str, index: dict[str, list[str]]) -> str | None:
    """伪装后缀残留的判定：裸名本身解析得到源文件即合法名字，不做剥除——
    残留只对解析不回任何源的名字有意义（同主干双扩展名源并存时，后者的规
    范名不受前者牵连）。剥掉疑似后缀后解析到同扩展名源文件才算残留，返回
    剥掉后的主干；否则视为合法名字本身。"""
    if bare in index:
        return None
    for suffix, ext in DISGUISED_SUFFIXES.items():
        if not bare.endswith(suffix):
            continue
        stem = bare[: -len(suffix)]
        if any(rel.endswith(ext) for rel in index.get(stem, ())):
            return stem
    return None


def base_stem(rel: str) -> str:
    """默认裸名：去扩展名；文件（mod.rs）取父目录名加（_mod）后缀。"""
    stem = os.path.splitext(os.path.basename(rel))[0]
    if stem == MOD_STEM:
        parent = os.path.basename(os.path.dirname(rel))
        stem = parent + "_mod"
    return stem


def record_stem(rel: str) -> str:
    """最终裸名：家族前缀表优先，缺省走默认规则。"""
    normal = rel.replace(os.sep, "/")
    return FAMILY_STEMS.get(normal) or base_stem(normal)


def record_names(rel: str) -> tuple[str, str]:
    """源文件的一对记录文件名：决策记录与测试记录各一份。"""
    stem = record_stem(rel)
    return stem + RECORD_SUFFIX, stem + TESTS_INFIX + RECORD_SUFFIX


def tracked_files(root: str) -> list[str]:
    """版本库跟踪清单：枚举委托统一诊断出口的收口函数，版本库（git）失败按
    无法完成判定失败关闭（统一退出码与统一打印），不在调用方原地抛异常。"""
    return gate_report.tracked_files(root)


def build_index(tracked: list[str]) -> dict[str, list[str]]:
    """裸名到源文件路径的反向索引：一对裸名（决策与测试）覆盖同一（stem）
    家族全部成员。"""
    index: dict[str, list[str]] = {}
    for rel in tracked:
        if not carries_records(rel):
            continue
        stem = record_stem(rel)
        index.setdefault(stem, []).append(rel)
        index.setdefault(stem + TESTS_INFIX, []).append(rel)
    return index


def stem_groups(tracked: list[str]) -> dict[str, list[str]]:
    """最终裸名到源文件的分组：撞名判罚看组内成员是否已登记消歧。"""
    groups: dict[str, list[str]] = {}
    for rel in tracked:
        if not carries_records(rel):
            continue
        groups.setdefault(record_stem(rel), []).append(rel)
    return groups


def unregistered_collisions(tracked: list[str]) -> list[tuple[str, list[str]]]:
    """未登记的裸名撞名组：同一（stem）多成员且存在未登记成员。登记表的不变量
    是撞名组每个成员都须登记——部分登记的组里，未登记成员的规范记录名与
    已登记成员相同，映射与判罚都会落错文件，同样判罚。"""
    out = []
    for stem, members in sorted(stem_groups(tracked).items()):
        if len(members) < 2:
            continue
        if all(rel.replace(os.sep, "/") in FAMILY_STEMS for rel in members):
            continue
        out.append((stem, sorted(members)))
    return out


def free_standing_shadowing(tracked: list[str]) -> list[str]:
    """自由主题裸名与源文件裸名互相遮蔽的组：登记表成员撞上源文件词干（stem）。"""
    stems = stem_groups(tracked)
    return [stem for stem in sorted(FREE_STANDING_RECORDS) if stem in stems]


def collision_findings(tracked: list[str]) -> list[str]:
    """撞名问题的文本清单（doctor 用）：判定住两个结构化入口。"""
    problems = [
        "stem collision on %r without family prefixes: %s" % (stem, ", ".join(members))
        for stem, members in unregistered_collisions(tracked)
    ]
    problems.extend(
        "free-standing record name %r is also a source stem; register family prefixes" % stem
        for stem in free_standing_shadowing(tracked)
    )
    return problems


def record_paths(tracked: list[str], root: str | None = None) -> list[str]:
    """记录清单：跟踪清单里的记录，加上磁盘上的记录，入库前体检（doctor）用。"""
    found = {rel for rel in tracked if rel.startswith(RECORD_DIR + "/")}
    if root is not None:
        disk = os.path.join(root, RECORD_DIR)
        if os.path.isdir(disk):
            for name in sorted(os.listdir(disk)):
                if name.endswith(".md"):
                    found.add(RECORD_DIR + "/" + name)
    return sorted(found)


def doctor(tracked: list[str], root: str | None = None) -> tuple[list[str], list[str]]:
    """全量体检：返回（非法名、陈旧记录）两类问题清单，撞名单列。
    非法名条目带记录路径，陈旧条目带记录路径与补救。"""
    illegal = []
    stale = []
    index = build_index(tracked)
    for rel in record_paths(tracked, root):
        bare = split_record_name(os.path.basename(rel))
        if bare is None or not is_legal_bare_name(bare) or residue_stem(bare, index):
            illegal.append(rel)
            continue
        if bare not in index and bare not in FREE_STANDING_RECORDS:
            stale.append(rel)
    return illegal, stale


def detect_root() -> str:
    """仓库根探测：取调用方工作目录的版本库顶层，脱离版本库时退回工作目录。"""
    try:
        out = subprocess.run(
            ["git", "rev-parse", "--show-toplevel"], capture_output=True, check=True
        ).stdout
        return out.decode("utf-8", "replace").strip() or os.getcwd()
    except (OSError, subprocess.CalledProcessError):
        return os.getcwd()


def main(argv: list[str]) -> int:
    root = detect_root()
    args = list(argv)
    fix = "--fix" in args
    args = [a for a in args if a != "--fix"]
    ensure = "--ensure" in args
    args = [a for a in args if a != "--ensure"]
    reverse = "--reverse" in args
    args = [a for a in args if a != "--reverse"]
    doctor_mode = "--doctor" in args
    args = [a for a in args if a != "--doctor"]

    tracked = tracked_files(root)

    if doctor_mode:
        if args:
            print("usage: comment_map.py --doctor [--fix]", file=sys.stderr)
            return EXIT_USAGE
        return run_doctor(root, tracked, fix)
    if reverse:
        if len(args) != 1:
            print("usage: comment_map.py --reverse <记录名>", file=sys.stderr)
            return EXIT_USAGE
        return run_reverse(tracked, args[0])
    if len(args) != 1:
        print(
            "usage: comment_map.py [--ensure] <源文件路径> | --reverse <记录名> | --doctor [--fix]",
            file=sys.stderr,
        )
        return EXIT_USAGE
    return run_name(root, tracked, args[0], ensure)


def run_name(root: str, tracked: list[str], source: str, ensure: bool) -> int:
    rel = os.path.relpath(os.path.abspath(source), root).replace(os.sep, "/")
    if rel not in tracked:
        print("not a tracked source file: %s" % rel, file=sys.stderr)
        return EXIT_FINDINGS
    if not carries_records(rel):
        print("file type carries no comment records: %s" % rel, file=sys.stderr)
        return EXIT_FINDINGS
    decision, tests = record_names(rel)
    primary = tests if rel.startswith("tests/") or "/tests/" in rel else decision
    target = os.path.join(RECORD_DIR, primary)
    print(target)
    if ensure and not os.path.exists(os.path.join(root, target)):
        header = "# %s 决策记录\n\n" % record_stem(rel)
        with open(os.path.join(root, target), "w", encoding="utf-8") as fh:
            fh.write(header + RECORD_PREAMBLE)
        print("created: %s" % target)
    return EXIT_PASS


def run_reverse(tracked: list[str], record_name: str) -> int:
    bare = split_record_name(os.path.basename(record_name))
    if bare is None:
        bare = record_name
    index = build_index(tracked)
    if not is_legal_bare_name(bare) or residue_stem(bare, index):
        print("illegal record name: %s" % record_name, file=sys.stderr)
        return EXIT_FINDINGS
    sources = index.get(bare, [])
    if not sources:
        hint = " (free-standing topic record)" if bare in FREE_STANDING_RECORDS else ""
        print("no source file maps to %s%s" % (record_name, hint), file=sys.stderr)
        return EXIT_FINDINGS
    for rel in sorted(sources):
        print(rel)
    return EXIT_PASS


def run_doctor(root: str, tracked: list[str], fix: bool) -> int:
    illegal, stale = doctor(tracked, root)
    collisions = collision_findings(tracked)
    for rel in illegal:
        print("illegal record name: %s" % rel)
    for rel in stale:
        print("stale record (no source file): %s" % rel)
    for item in collisions:
        print("collision: %s" % item)
    total = len(illegal) + len(stale) + len(collisions)
    if not total:
        print("ok: record naming clean (%d records)" % len(record_paths(tracked, root)))
        return EXIT_PASS
    if fix:
        for rel in stale:
            os.remove(os.path.join(root, rel))
            print("deleted stale record: %s" % rel)
        remaining = len(illegal) + len(collisions)
        if remaining:
            print(
                "fix deleted %d stale records; %d items need manual work" % (len(stale), remaining)
            )
            return EXIT_FINDINGS
        print("ok: stale records deleted")
        return EXIT_PASS
    print("%d items found (dry run; rerun with --fix to delete stale records)" % total)
    return EXIT_FINDINGS


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
