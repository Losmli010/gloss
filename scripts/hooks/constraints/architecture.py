"""约束门禁·架构：依赖方向与评测资产隔离——各包只能依赖允许的边，核心库
（gloss-core）不得引入平台、渲染栈与网络传输栈；评测包（gloss-eval）不被任何
清单依赖，评测资产不被生产代码内嵌；包名必须在项目文档登记过，挡住边表与
文档的单边改动。违规经统一诊断出口带规则标识报告，证据行完整不截断。允许
边表与红线的取舍见记录文件。
"""

from __future__ import annotations

import os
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

ALLOWED_OWN_DEPS = {
    "gloss": "gloss-core gloss-platform gloss-app gloss-llm",
    "gloss-app": "gloss-core",
    "gloss-platform": "gloss-core",
    "gloss-core": "",
    "gloss-llm": "gloss-core",
    "gloss-eval": "gloss-core gloss-llm",
    "gloss-verify": "gloss-core gloss-app",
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
)

EVAL_ASSET_EXPRESSION = r"include_str!\(.*gloss-eval|include_bytes!\(.*gloss-eval"


def core_forbidden(key: str) -> bool:
    return key in CORE_FORBIDDEN_EXACT or key.startswith(CORE_FORBIDDEN_PREFIX)


def run(
    root: str, loader: Any = None, report: manifests.Reporter | None = None
) -> tuple[list[str], list[str]]:
    """执行依赖方向与评测资产隔离约束，返回通过与失败两个清单。"""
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
