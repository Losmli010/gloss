"""界面文案门禁（文案表域）：界面词条只定义在应用分包的文案目录里，只经
统一装入点装入，代码里不内嵌文案字面量，词条本身守语言规范。域内五条检查
按族分模块——文案字面量拦截（literal）、装入点集中（loadpoint）、词条表
文件唯一（catalog）、词条语言规范（language）、措辞注册表（registry）。
聚合保持既有形态：违规随执行流即时经统一诊断出口打到标准错误，通过项由命
令入口汇总打印，退出码按全脚本统一约定（零为通过、一为发现违规、二为用法
错误、三为无法完成判定）；本地提交前门禁与持续集成检查共用此包，保证本地
与远端判定一致。字面量扫描面的四个源码目录与文案目录、注册表两份语言表任
一缺失按失败关闭退出。各判罚面的细则与豁免口径住各模块，族划分与聚合序的
取舍见记录文件。
"""

from __future__ import annotations

import os
import sys
from typing import Any

import gate_report
from language_spec import chinese, english

from . import catalog, language, literal, loadpoint, registry
from .literal import SCAN_DIRS

RULE = "ui copy lives in the i18n catalog"


def render(finding: gate_report.Finding) -> str:
    """违规渲染行：消息加位置，作为运行函数返回清单里的条目。"""
    loc = gate_report.location(finding)
    return "%s (%s)" % (finding.message, loc) if loc else finding.message


def collect(root: str, loader: Any = None) -> tuple[list[str], list[gate_report.Finding]]:
    """执行五条检查，违规随执行流即时经统一诊断出口打到标准错误，返回通过与
    违规条目两个清单；装入器在场时文件读取走共享缓存，缺省自行读取。词条与
    注册表两面的字符级判定经中英两区适配器的整批解析回填，一次门禁各一次会
    话；软约束候选（注记括号连贯与提示级规范诊断）走警告前缀与警告汇总，不
    计违规清单与退出码。
    """
    literal.guard_scan_dirs(root)
    found: list[gate_report.Finding] = []
    advisories: list[gate_report.Finding] = []
    with chinese.engine_session(), english.engine_session():
        found, counts = _checked(root, loader)
        for finding in chinese.flush_pending() + english.flush_pending():
            (advisories if finding.advisory else found).append(finding)
    for finding in found:
        gate_report.fail(finding)
    for finding in advisories:
        gate_report.warn(finding)
    if advisories:
        gate_report.warning_summary(advisories)
    oks = []
    if not found:
        oks.append(
            "%s (%s production literals + %d .rs include sites + %d TOML entry-key files"
            " + %d entries language-checked + %d registry entries key-and-language-checked)"
            % ((RULE, SCAN_DIRS) + counts)
        )
    return oks, found


def _checked(root: str, loader: Any) -> tuple[list[gate_report.Finding], tuple[int, int, int, int]]:
    found: list[gate_report.Finding] = []
    for finding in literal.literal_findings(root, loader):
        found.append(finding)
    include_files, loadpoint_items = loadpoint.loadpoint_findings(root, loader)
    found += loadpoint_items
    toml_files, catalog_items = catalog.catalog_findings(root, loader)
    found += catalog_items
    catalog.guard_catalog_files(root)
    entries, language_items = language.language_findings(root, loader)
    found += language_items
    registry.guard_registry_files(root)
    registry_entries, registry_items = registry.registry_findings(root, loader)
    found += registry_items
    return found, (include_files, toml_files, entries, registry_entries)


def run(root: str, loader: Any = None) -> tuple[list[str], list[str]]:
    """执行五条检查，返回通过与失败两个清单；失败清单收渲染行（消息加位置）
    供调用方取用，装入器在场时文件读取走共享缓存，缺省自行读取。"""
    oks, found = collect(root, loader)
    return oks, [render(finding) for finding in found]


def usage_failure(detail: str) -> int:
    print("usage: python3 scripts/hooks/i18n/__main__.py [repo-root]", file=sys.stderr)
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
    gate_report.banner("i18n catalog gate", "repo root: %s" % root)
    oks, found = collect(root, loader)
    for line in oks:
        print("  ok: %s" % line)
    if found:
        gate_report.finish(found)
        return gate_report.EXIT_VIOLATION
    return gate_report.EXIT_PASS
