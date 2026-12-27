"""约束门禁·架构：依赖方向、评测资产隔离、规范分包治理与平台模块面——各
包只能依赖允许的边，核心库（gloss-core）不得引入平台、渲染栈与网络传输栈；
评测包（gloss-eval）不被任何清单依赖，评测资产不被生产代码内嵌；规范分包
（gloss-plumb）的第三方依赖限定在纯度白名单内、包内模块引用按层判方向；
三个平台目录各自在包入口重导出的公开模块名集合必须相等（同名镜像约定）；
包名必须在项目文档登记过，挡住边表与文档的单边改动。违规经统一诊断出口
带规则标识报告，证据行完整不截断。允许边表、纯度白名单、分层方向表、模
块面核对与红线的取舍见记录文件。
"""

from __future__ import annotations

import os
import re
import sys
from typing import Any

import gate_report
import rg_engine

from . import manifests

RULE_DEP_DIRECTION = "DEP-DIRECTION"
RULE_DEP_CORE_REDLINE = "DEP-CORE-REDLINE"
RULE_DEP_UNREGISTERED = "DEP-UNREGISTERED"
RULE_EVAL_DEP = "EVAL-DEP"
RULE_EVAL_ASSET = "EVAL-ASSET"
RULE_PLUMB_DEP = "PLUMB-DEP"
RULE_PLUMB_LAYER = "PLUMB-LAYER"
RULE_PLATFORM_SURFACE = "PLATFORM-SURFACE"

DEP_DIRECTION_REMEDY = (
    "move the dependency to an allowed layer edge; changing the allowed table must"
    " update the project doc and this module together"
)
CORE_REDLINE_REMEDY = (
    "gloss-core stays free of platform, render and network transport stack"
    " dependencies — move the dependency up the layering"
)
DEP_UNREGISTERED_REMEDY = (
    "register the crate name in the dependency direction notes of the project doc"
)
EVAL_DEP_REMEDY = "move the dependency on the eval toolchain to dev-dependencies, or drop it"
EVAL_ASSET_REMEDY = "keep eval assets referenced only from inside the eval crate"
PLUMB_DEP_REMEDY = (
    "keep third-party dependencies of gloss-plumb inside the purity whitelist"
    " (regex, serialization, config parsing)"
)
PLUMB_LAYER_REMEDY = (
    "keep module references on the allowed layer edges; changing the layer table"
    " must update the project doc and this module together"
)
PLATFORM_SURFACE_REMEDY = (
    "keep the public module surface identical across the platform directories —"
    " every platform directory re-exports the same module name set in lib.rs"
)

ALLOWED_OWN_DEPS = {
    "gloss": "gloss-core gloss-platform gloss-app gloss-llm",
    "gloss-app": "gloss-core",
    "gloss-platform": "gloss-core",
    "gloss-core": "gloss-plumb",
    "gloss-llm": "gloss-core",
    "gloss-eval": "gloss-core gloss-llm",
    "gloss-plumb": "",
    "gloss-verify": "gloss-core gloss-app gloss-plumb",
}

CORE_FORBIDDEN_EXACT = {
    "winit",
    "wgpu",
    "egui",
    "epaint",
    "objc2",
    "windows",
    "pollster",
    "rdev",
    "global-hotkey",
    "arboard",
    "font-kit",
    "directories",
    "device_query",
    "enigo",
    "reqwest",
    "hyper",
    "rustls",
    "ring",
    "h2",
    "x11rb",
    "zbus",
    "secret-service",
}
CORE_FORBIDDEN_PREFIX = (
    "winit-",
    "wgpu-",
    "egui-",
    "epaint-",
    "objc2-",
    "windows-",
    "core-graphics",
    "core-text",
    "core-foundation",
    "security-framework",
    "raw-window-handle",
    "hyper-",
    "rustls-",
    "x11-",
    "wayland-",
    "xkbcommon-",
)

PLATFORM_SRC_DIR = os.path.join("crates", "gloss-platform", "src")
PLATFORM_NAMES = ("linux", "macos", "windows")
PLATFORM_REEXPORT_RE = re.compile(r"\bpub use (linux|macos|windows)::([^;]+);")

EVAL_ASSET_EXPRESSION = r"include_str!\(.*gloss-eval|include_bytes!\(.*gloss-eval"

PLUMB_PACKAGE = "gloss-plumb"

# 纯度白名单：规范分包的生产依赖段只许正则、序列化与配置解析三族——正则一
# 族收引擎与解析器两个键名，键面见下方集合；默认特性另由清单卫生门禁全局
# 收口；键面按清单声明的键名登记。
PLUMB_PURITY_ALLOWLIST = frozenset({"regex", "regex-syntax", "serde", "serde_json", "toml"})

# 分层方向表：包内模块引用按层判方向，键是引用方模块，值是它可引用的模块
# 集；同层互引不在判罚面。分层序：纯词汇零依赖，结构依赖纯词汇，匹配与上
# 下文谓词依赖结构，裁决只依赖纯词汇，闭环依赖结构、匹配与裁决，修复件依
# 赖闭环类型，装载边界依赖前四层类型，命令行只依赖闭环与装载边界。库入口
# 是装配点，不进判罚面。
PLUMB_LAYER_EDGES = {
    "core": frozenset(),
    "scan": frozenset({"core"}),
    "context": frozenset({"core", "scan"}),
    "match": frozenset({"core", "scan", "context"}),
    "solve": frozenset({"core"}),
    "engine": frozenset({"core", "scan", "context", "match", "solve"}),
    "repair": frozenset({"core", "scan", "context", "match", "solve", "engine"}),
    "pack": frozenset({"core", "scan", "context", "match", "solve", "engine", "repair"}),
    "bin": frozenset({"engine", "pack"}),
}

PLUMB_SRC_DIR = os.path.join("crates", PLUMB_PACKAGE, "src")

CRATE_PATH_RE = re.compile(r"\bcrate::(r#)?([a-z_][a-z0-9_]*)")

PLUMB_EMPTY_MESSAGE = "the gloss-plumb package is missing: no manifest under crates/gloss-plumb"

PLUMB_EMPTY_REMEDY = (
    "the norm-engine package is a registered workspace member; restore it, then rerun the gate"
)


def core_forbidden(key: str) -> bool:
    return key in CORE_FORBIDDEN_EXACT or key.startswith(CORE_FORBIDDEN_PREFIX)


def plumb_module_of(rel: str) -> str | None:
    """包内源文件到所属模块的映射：目录模块取首段；源根单文件按文件主干归
    属（上下文谓词登记按文件落位），不在分层表的主干（库入口）不在判罚面。"""
    parts = rel.split("/")
    head = parts[0]
    if len(parts) == 1 and head.endswith(".rs"):
        head = head[: -len(".rs")]
    return head if head in PLUMB_LAYER_EDGES else None


def plumb_layer_violations(root: str, loader: Any) -> list[gate_report.Finding]:
    """包内模块引用的分层方向判定：逐源文件摘取包内绝对路径引用，跨层引用
    超出方向表即违规；引用未登记的顶层模块同判，库入口之外的表外源
    文件存在即拦（分层表是登记处，表外模块不得静默存在）。"""
    out = []
    base = os.path.join(root, PLUMB_SRC_DIR)
    for path in manifests.walk_rs(base):
        rel_parts = os.path.relpath(path, base).replace(os.sep, "/").split("/")
        rel = "/".join(rel_parts)
        source = plumb_module_of(rel)
        if source is None:
            if rel == "lib.rs":
                continue
            out.append(
                gate_report.Finding(
                    rule=RULE_PLUMB_LAYER,
                    path=os.path.join(PLUMB_SRC_DIR, *rel_parts),
                    line=0,
                    message="module layer direction: %s is not registered in the layer table" % rel,
                    remedy=PLUMB_LAYER_REMEDY,
                )
            )
            continue
        allowed = PLUMB_LAYER_EDGES[source]
        for line_no, line in enumerate(manifests.read_text(path, loader).split("\n"), 1):
            if line.strip().startswith("//"):
                continue
            for _raw, target in CRATE_PATH_RE.findall(line):
                if target == source:
                    continue
                if target not in PLUMB_LAYER_EDGES:
                    out.append(
                        gate_report.Finding(
                            rule=RULE_PLUMB_LAYER,
                            path=os.path.join(PLUMB_SRC_DIR, *rel_parts),
                            line=line_no,
                            message="module layer direction: %s references unregistered"
                            " top-level module %s" % (source, target),
                            evidence=line.strip(),
                            remedy=PLUMB_LAYER_REMEDY,
                        )
                    )
                elif target not in allowed:
                    out.append(
                        gate_report.Finding(
                            rule=RULE_PLUMB_LAYER,
                            path=os.path.join(PLUMB_SRC_DIR, *rel_parts),
                            line=line_no,
                            message="module layer direction: %s must not reference %s;"
                            " allowed targets: %s"
                            % (source, target, " ".join(sorted(allowed)) or "none"),
                            evidence=line.strip(),
                            remedy=PLUMB_LAYER_REMEDY,
                        )
                    )
    return out


def platform_surface(root: str, loader: Any) -> tuple[list[gate_report.Finding], str | None]:
    """平台模块面核对：三个平台目录各自在包入口重导出的公开模块名集合必须相
    等——同名镜像约定是装配契约只写一份的前提，包内可见的外部函数接口
    （FFI）不在公开面。平台目录全不在场时不设判罚面也不报通过（最小工作
    区）；任一在场即三个目录都须在场，缺席、在场而缺重导出块、块内出现不
    支持的嵌套花括号形态、并集内有模块未被某平台重导出，逐条判违规。"""
    present = [
        name for name in PLATFORM_NAMES if os.path.isdir(os.path.join(root, PLATFORM_SRC_DIR, name))
    ]
    if not present:
        return [], None
    lib_rel = os.path.join(PLATFORM_SRC_DIR, "lib.rs")
    surfaces: dict[str, set[str]] = {name: set() for name in present}
    block_lines: dict[str, int] = {}
    out: list[gate_report.Finding] = []
    for name in PLATFORM_NAMES:
        if name not in present:
            out.append(
                gate_report.Finding(
                    rule=RULE_PLATFORM_SURFACE,
                    path=PLATFORM_SRC_DIR,
                    line=0,
                    message="platform module surface: platform directory %s is missing"
                    " under %s" % (name, PLATFORM_SRC_DIR),
                    remedy=PLATFORM_SURFACE_REMEDY,
                )
            )
    lib_path = os.path.join(root, lib_rel)
    if os.path.isfile(lib_path):
        text = manifests.read_text(lib_path, loader)
        for match in PLATFORM_REEXPORT_RE.finditer(text):
            name, body = match.group(1), match.group(2).strip()
            if name not in surfaces:
                continue
            line = text.count("\n", 0, match.start()) + 1
            if body.startswith("{") and body.endswith("}"):
                body = body[1:-1]
            if "{" in body or "}" in body:
                out.append(
                    gate_report.Finding(
                        rule=RULE_PLATFORM_SURFACE,
                        path=lib_rel,
                        line=line,
                        message="platform module surface: %s re-export block has an"
                        " unsupported shape (nested braces)" % name,
                        remedy=PLATFORM_SURFACE_REMEDY,
                    )
                )
                continue
            surfaces[name].update(item.strip() for item in body.split(",") if item.strip())
            block_lines.setdefault(name, line)
    flagged = {name for name in present if not surfaces[name]}
    for name in present:
        if name not in flagged:
            continue
        out.append(
            gate_report.Finding(
                rule=RULE_PLATFORM_SURFACE,
                path=lib_rel,
                line=0,
                message="platform module surface: %s directory has no public"
                " re-export block in %s" % (name, lib_rel),
                remedy=PLATFORM_SURFACE_REMEDY,
            )
        )
    union = sorted(set().union(*surfaces.values()))
    for name in present:
        if name in flagged:
            continue
        line = block_lines.get(name, 0)
        for module in union:
            if module in surfaces[name]:
                continue
            others = " ".join(p for p in present if p != name and module in surfaces[p])
            out.append(
                gate_report.Finding(
                    rule=RULE_PLATFORM_SURFACE,
                    path=lib_rel,
                    line=line,
                    message="platform module surface: %s does not re-export %s"
                    " (exported by %s)" % (name, module, others),
                    remedy=PLATFORM_SURFACE_REMEDY,
                )
            )
    ok = None
    if not out:
        ok = "platform module surface (%d platform directories, %d public modules each)" % (
            len(present),
            len(union),
        )
    return out, ok


def run(
    root: str, loader: Any = None, report: manifests.Reporter | None = None
) -> tuple[list[str], list[str]]:
    """执行依赖方向、评测资产隔离、规范分包治理与平台模块面约束，返回通过与失败两个清单。"""
    rep = report if report is not None else manifests.Reporter()
    manifest_list = manifests.manifests(root, loader)
    dump = manifests.dep_dump(root, loader)
    oks = []
    edges = 0
    for owner, mrel, _sec, key, start, text in dump:
        if manifests.is_path_dep(manifests.flat_text(text)):
            edges += 1
            allowed = ALLOWED_OWN_DEPS.get(owner, "")
            if key not in allowed.split():
                rep.note(
                    gate_report.Finding(
                        rule=RULE_DEP_DIRECTION,
                        path=mrel,
                        line=start,
                        message="dependency direction: %s must not depend on %s; allowed"
                        " edges: %s" % (os.path.basename(owner), key, allowed or "none"),
                        evidence=manifests.flat_text(text),
                        remedy=DEP_DIRECTION_REMEDY,
                    )
                )
        elif owner == "gloss-core" and core_forbidden(key):
            rep.note(
                gate_report.Finding(
                    rule=RULE_DEP_CORE_REDLINE,
                    path=mrel,
                    line=start,
                    message="dependency direction: gloss-core has a platform/render/transport stack"
                    " dependency %s — red-line, forbidden" % key,
                    evidence=manifests.flat_text(text),
                    remedy=CORE_REDLINE_REMEDY,
                )
            )
    agents_md = os.path.join(root, "AGENTS.md")
    if os.path.isfile(agents_md):
        agents_text = manifests.read_text(agents_md, loader)
        for m in manifest_list:
            name = manifests.pkg_name(m, loader)
            if name and name not in agents_text:
                rep.note(
                    gate_report.Finding(
                        rule=RULE_DEP_UNREGISTERED,
                        path=manifests.rel(root, m),
                        line=0,
                        message="crate %s missing from the dependency direction notes in %s"
                        % (name, manifests.rel(root, agents_md)),
                        remedy=DEP_UNREGISTERED_REMEDY,
                    )
                )
    oks.append(
        "dependency direction (%d in-repo dependency edges + crate names registered)" % edges
    )

    surface_findings, surface_ok = platform_surface(root, loader)
    for finding in surface_findings:
        rep.note(finding)
    if surface_ok is not None:
        oks.append(surface_ok)

    plumb_manifest = os.path.join(root, "crates", PLUMB_PACKAGE, "Cargo.toml")
    if not os.path.isfile(plumb_manifest):
        gate_report.fail(
            gate_report.Finding(
                rule=gate_report.RULE_EMPTY_SURFACE,
                path="",
                line=0,
                message=PLUMB_EMPTY_MESSAGE,
                remedy=PLUMB_EMPTY_REMEDY,
            )
        )
        sys.exit(gate_report.EXIT_INFRA)

    purity_violations = 0
    purity_checked = 0
    for owner, mrel, sec, key, start, text in dump:
        if owner != PLUMB_PACKAGE:
            continue
        if sec.endswith("dev-dependencies]"):
            continue
        flat = manifests.flat_text(text)
        if manifests.is_path_dep(flat):
            continue
        purity_checked += 1
        if key not in PLUMB_PURITY_ALLOWLIST:
            purity_violations += 1
            rep.note(
                gate_report.Finding(
                    rule=RULE_PLUMB_DEP,
                    path=mrel,
                    line=start,
                    message="plumb purity: %s declares %s outside the whitelist"
                    " (regex, serialization, config parsing)" % (PLUMB_PACKAGE, key),
                    evidence=flat,
                    remedy=PLUMB_DEP_REMEDY,
                )
            )
    if purity_violations == 0:
        oks.append(
            "plumb purity whitelist (%d third-party dependency declarations checked)"
            % purity_checked
        )

    layer_violations = plumb_layer_violations(root, loader)
    layer_files = len(list(manifests.walk_rs(os.path.join(root, PLUMB_SRC_DIR))))
    for finding in layer_violations:
        rep.note(finding)
    if not layer_violations:
        oks.append(
            "plumb module layer direction (%d source files on the layer edges)" % layer_files
        )

    eval_dep_violations = 0
    for owner, mrel, _sec, key, start, text in dump:
        if key == "gloss-eval" and owner != "gloss-eval":
            rep.note(
                gate_report.Finding(
                    rule=RULE_EVAL_DEP,
                    path=mrel,
                    line=start,
                    message="eval asset isolation: %s depends on gloss-eval — the eval"
                    " toolchain must stay out of the production dependency graph" % owner,
                    evidence=manifests.flat_text(text),
                    remedy=EVAL_DEP_REMEDY,
                )
            )
            eval_dep_violations += 1
    eval_asset_violations = 0
    rs_files = [
        f
        for f in (
            manifests.rel(root, f)
            for f in manifests.walk_rs(
                os.path.join(root, "crates"),
                os.path.join(root, "src"),
                os.path.join(root, "tests"),
                os.path.join(root, "benches"),
            )
        )
        if not f.startswith("crates/gloss-eval/")
    ]
    try:
        hits = rg_engine.run(root, [EVAL_ASSET_EXPRESSION], rs_files)
    except RuntimeError as exc:
        gate_report.fail(gate_report.infra_failure("cannot complete the eval asset scan: %s" % exc))
        sys.exit(gate_report.EXIT_INFRA)
    for f in rs_files:
        file_hits = hits.get(f)
        if not file_hits:
            continue
        line = min(file_hits)
        eval_asset_violations += 1
        rep.note(
            gate_report.Finding(
                rule=RULE_EVAL_ASSET,
                path=f,
                line=line,
                message="eval asset isolation: this file embeds a gloss-eval asset into"
                " production code",
                evidence=file_hits[line],
                remedy=EVAL_ASSET_REMEDY,
            )
        )
    if eval_dep_violations == 0 and eval_asset_violations == 0:
        oks.append("eval asset isolation (0 dependency refs + 0 include refs)")
    return oks, rep.lines
