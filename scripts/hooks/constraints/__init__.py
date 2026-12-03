"""约束门禁（路由）：聚合九个领域模块的判定，领域按数据源聚批划分——架构
与评测隔离、日志出口、语言规范单源、界面边界、界面样式、清单卫生、源码卫
生、脚本卫生、类型化代数解码单点。聚合保持既有形态：违规随执行流即时经统一诊断出口打到标准错
误，通过项
由命令入口汇总打印，退出码按全脚本统一约定（零为通过、一为发现违规、二为
用法错误、三为无法完成判定）；本地约束配方与持续集成的同名检查作业共用此
包，保证本地与远端判定一致。领域划分、聚合序与单文件报告上限的取舍见记录
文件。
"""

from __future__ import annotations

import os
import sys
from typing import Any

import gate_report

from . import (
    architecture,
    langspec,
    logging,
    manifest_hygiene,
    manifests,
    script_hygiene,
    source_hygiene,
    typed_algebra,
    ui_boundary,
    ui_style,
)

MODULES = (
    architecture,
    logging,
    langspec,
    ui_boundary,
    ui_style,
    manifest_hygiene,
    source_hygiene,
    script_hygiene,
    typed_algebra,
)


def run(
    root: str, loader: Any = None, report: manifests.Reporter | None = None
) -> tuple[list[str], list[str]]:
    """逐模块聚合判定，返回通过与失败两个清单；缺省自建单次扫描的内容缓存
    与违规报告器（清单与文件各只读一次、单文件报告设上限），装入器与报告器
    在场时共享。"""
    rep = report if report is not None else manifests.Reporter()
    scan = loader if loader is not None else manifests.ContentCache(root)
    oks = []
    for module in MODULES:
        module_oks, _module_fails = module.run(root, scan, rep)
        oks.extend(module_oks)
    return oks, rep.lines


def usage_failure(detail: str) -> int:
    print("usage: constraints/__main__.py [repo-root]", file=sys.stderr)
    print("  %s" % detail, file=sys.stderr)
    return gate_report.EXIT_USAGE


def main(loader: Any = None) -> int:
    if len(sys.argv) > 2:
        return usage_failure("too many arguments: expected at most one repo-root")
    root = (
        os.path.abspath(sys.argv[1])
        if len(sys.argv) > 1
        else os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
    )
    if len(sys.argv) > 1 and not os.path.isdir(root):
        return usage_failure("repo-root is not a directory: %s" % root)
    report = manifests.Reporter()
    gate_report.banner("constraint checks", "repo root: %s" % root)
    oks, fails = run(root, loader, report)
    for line in oks:
        print("  ok: %s" % line)
    if fails:
        gate_report.finish(
            report.findings,
            *report.cap_declarations(),
            "  - rule stays: fix the code;",
            "  - rule really changed: update AGENTS.md and related configs first, then"
            " this script; never just one side.",
        )
        return gate_report.EXIT_VIOLATION
    print("ok: constraint checks passed (%d checks)" % len(oks))
    return gate_report.EXIT_PASS
