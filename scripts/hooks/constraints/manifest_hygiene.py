"""约束门禁·清单卫生：版本单点维护、依赖只开需要的特性、依赖无死条目、
受监视依赖在锁文件里单一版本——子包的版本与语言版本继承工作区，字面量只在
根清单的工作区段；第三方依赖声明必须关闭默认特性，且必须在源码面有使用证据；
受监视依赖的版本在锁文件里只允许一个（依赖方案把键值总线等关键栈钉在单一
版本上，依赖合规工具对多版本只告警不判罚）；条目行尾放行标记豁免并须注明
缘由，缺失即判罚。违规经统一诊断出口带规则标识报告，证据为完整条目不截断。
判定口径与取舍见记录文件。
"""

from __future__ import annotations

import os
import re
from typing import Any

import gate_report

from . import manifests

RULE_VERSION_SINGLE = "VERSION-SINGLE"
RULE_DEFAULT_FEATURES = "DEFAULT-FEATURES"
RULE_DEAD_DEP = "DEAD-DEP"
RULE_LOCK_SINGLE = "LOCK-SINGLE"

VERSION_SINGLE_REMEDY = (
    "keep the version and edition literals only in the root [workspace.package] section"
    " and inherit them everywhere else"
)
DEFAULT_FEATURES_REMEDY = "add default-features = false to the dependency declaration"
DEAD_DEP_REMEDY = (
    "use it, drop it, or add a deps:allow marker with a reason at the end of the entry line"
)
LOCK_SINGLE_REMEDY = "keep exactly one version of the crate across the dependency tree"

# 锁文件单一版本的受监视依赖：依赖方案把键值总线（zbus）钉在全依赖树单一
# 版本上（目标条件编译的绑定栈经托盘与密钥两条入口汇于同一版本），依赖合规
# 工具对多版本只告警，判罚收在本检查。
SINGLE_VERSION_CRATES = ("zbus",)

INHERITED_FIELDS = ("version", "edition")

FIELD_LITERAL_RES = {field: re.compile(r"^%s\s*=\s*\"" % field) for field in INHERITED_FIELDS}

FIELD_INHERIT_RES = {
    field: re.compile(r"^%s\.workspace\s*=\s*true" % field) for field in INHERITED_FIELDS
}


def run(
    root: str, loader: Any = None, report: manifests.Reporter | None = None
) -> tuple[list[str], list[str]]:
    """执行版本单点、依赖特性与死条目约束，返回通过与失败两个清单。"""
    rep = report if report is not None else manifests.Reporter()
    dump = manifests.dep_dump(root, loader)
    oks = []

    root_manifest = os.path.join(root, "Cargo.toml")
    ws_body = (
        manifests.section_body(root_manifest, "[workspace.package]", loader)
        if os.path.isfile(root_manifest)
        else []
    )
    for field in INHERITED_FIELDS:
        if not any(FIELD_LITERAL_RES[field].match(line) for line in ws_body):
            rep.note(
                gate_report.Finding(
                    rule=RULE_VERSION_SINGLE,
                    path=manifests.rel(root, root_manifest),
                    line=0,
                    message="single version source: [workspace.package] has no %s literal"
                    " (the single source lives here)" % field,
                    remedy=VERSION_SINGLE_REMEDY,
                )
            )
    for m in manifests.manifests(root, loader):
        pkg = manifests.section_body(m, "[package]", loader)
        for field in INHERITED_FIELDS:
            if not any(FIELD_INHERIT_RES[field].match(line) for line in pkg):
                rep.note(
                    gate_report.Finding(
                        rule=RULE_VERSION_SINGLE,
                        path=manifests.rel(root, m),
                        line=0,
                        message="single version source: [package] misses %s.workspace ="
                        " true (do not hardcode the literal)" % field,
                        remedy=VERSION_SINGLE_REMEDY,
                    )
                )
    oks.append("single version source (root [workspace.package] + per-crate *.workspace = true)")

    deps_checked = 0
    for _owner, mrel, _sec, key, start, text in dump:
        flat = manifests.flat_text(text)
        if manifests.is_path_dep(flat) and "version" not in flat:
            continue
        if "workspace = true" in flat:
            continue
        deps_checked += 1
        if "default-features = false" not in flat:
            rep.note(
                gate_report.Finding(
                    rule=RULE_DEFAULT_FEATURES,
                    path=mrel,
                    line=start,
                    message="default features off: %s lacks default-features = false" % key,
                    evidence=flat,
                    remedy=DEFAULT_FEATURES_REMEDY,
                )
            )
    oks.append(
        "default features off (%d third-party dependency declarations checked)" % deps_checked
    )

    dead_count = 0
    dead_scanned = 0
    dead_allowed = 0
    for owner, mrel, _sec, key, start, text in dump:
        flat = manifests.flat_text(text)
        if manifests.is_path_dep(flat) or "workspace = true" in flat:
            continue
        dead_scanned += 1
        if "deps:allow" in flat:
            dead_allowed += 1
            for offset, entry_line in enumerate(text.split("\n")):
                if "deps:allow" in entry_line and gate_report.allow_reason_missing(
                    "deps:allow", entry_line
                ):
                    rep.note(
                        gate_report.allow_reason_finding(
                            "deps:allow", mrel, start + offset, entry_line
                        )
                    )
            continue
        crate_dir = root if mrel == "Cargo.toml" else os.path.join(root, os.path.dirname(mrel))
        import_name = key.replace("-", "_")
        evidence = re.compile(
            r"(?:^|[^A-Za-z0-9_])%s(?:::|!)|^\s*(?:pub\s+)?use\s+%s\s*(?:;|as)"
            % (import_name, import_name)
        )
        found = False
        for base in ("src", "tests", "benches"):
            base_dir = os.path.join(crate_dir, base)
            if not os.path.isdir(base_dir):
                continue
            for dirpath, _, filenames in os.walk(base_dir):
                for name in filenames:
                    path = os.path.join(dirpath, name)
                    for line in manifests.read_text(path, loader).split("\n"):
                        if evidence.search(line):
                            found = True
                            break
                    if found:
                        break
                if found:
                    break
            if found:
                break
        if found:
            continue
        dead_count += 1
        rep.note(
            gate_report.Finding(
                rule=RULE_DEAD_DEP,
                path=mrel,
                line=start,
                message="no dead dependencies: %s declares %s with no usage evidence in"
                " src/tests/benches" % (os.path.basename(owner), key),
                evidence=manifests.flat_text(text),
                remedy=DEAD_DEP_REMEDY,
            )
        )
    if dead_count == 0:
        oks.append(
            "no dead dependencies (%d third-party declarations scanned, %d deps:allow)"
            % (dead_scanned, dead_allowed)
        )

    lock_path = os.path.join(root, "Cargo.lock")
    if not os.path.isfile(lock_path):
        oks.append("single dependency-tree version (no lockfile, nothing checked)")
    else:
        versions: dict[str, set[str]] = {}
        crate = None
        in_package = False
        for line in manifests.read_text(lock_path, loader).split("\n"):
            stripped = line.strip()
            if stripped == "[[package]]":
                in_package = True
                crate = None
            elif stripped.startswith("["):
                in_package = False
            elif in_package and stripped.startswith('name = "'):
                crate = stripped[len('name = "') : -1]
            elif (
                in_package and crate in SINGLE_VERSION_CRATES and stripped.startswith('version = "')
            ):
                versions.setdefault(crate, set()).add(stripped[len('version = "') : -1])
        watched_dirty = False
        for crate_name in SINGLE_VERSION_CRATES:
            found = sorted(versions.get(crate_name, ()))
            if len(found) <= 1:
                continue
            watched_dirty = True
            rep.note(
                gate_report.Finding(
                    rule=RULE_LOCK_SINGLE,
                    path=manifests.rel(root, lock_path),
                    line=0,
                    message="single dependency-tree version: lockfile holds %s %s"
                    % (crate_name, " and ".join(found)),
                    remedy=LOCK_SINGLE_REMEDY,
                )
            )
        if not watched_dirty:
            detail = ", ".join(
                "%s at %d version(s)" % (n, len(versions.get(n, ()))) for n in SINGLE_VERSION_CRATES
            )
            oks.append("single dependency-tree version (%s)" % detail)
    return oks, rep.lines
