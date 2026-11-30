"""文案域检查三·词条表文件唯一：词条键统一为“模块加词条”的前缀形态且顶
层扁平，声明词条前缀键的配置文件只允许在文案目录下——出现第二张表就会分
叉出不受键一致性测试管辖的文案面；逐行全量报告。文案目录两份词条表任一缺
失按失败关闭退出——词条表缺席若静默跳过，语言规范检查悄然落空，等于没检
查到却放行。"""

from __future__ import annotations

import os
import re
import sys
from typing import Any

import gate_report

from . import scan

RULE_I18N_CATALOG = "I18N-CATALOG"

CATALOG_DIR = "crates/gloss-app/i18n"
CATALOG_FILES = ("zh.toml", "en.toml")

CATALOG_REMEDY = "move the entry table into %s/" % CATALOG_DIR

CATALOG_KEY_RE = re.compile(r"^\s*gloss_[A-Za-z0-9_]+\s*=")


def catalog_findings(root: str, loader: Any = None) -> tuple[int, list[gate_report.Finding]]:
    """检查三：词条表文件唯一——词条键统一为“模块加词条”的前缀形态且顶层扁
    平，出现第二张表就会分叉出不受键一致性测试管辖的文案面；逐行全量报告，
    返回扫描的清单格式（TOML）文件数与违规条目。"""
    out = []
    scanned = 0
    for f in scan.scan_all_toml(root):
        scanned += 1
        rel = os.path.relpath(f, root).replace(os.sep, "/")
        if rel.startswith(CATALOG_DIR + "/"):
            continue
        for no, line in enumerate(scan.read_lines(f, loader), 1):
            if CATALOG_KEY_RE.match(line):
                out.append(
                    gate_report.Finding(
                        rule=RULE_I18N_CATALOG,
                        path=rel,
                        line=no,
                        message="%s line %d declares an entry key outside %s/"
                        " — the catalog lives in one place only" % (rel, no, CATALOG_DIR),
                        evidence=line,
                        remedy=CATALOG_REMEDY,
                    )
                )
    return scanned, out


def guard_catalog_files(root: str) -> None:
    """词条表守卫：文案目录两份词条表任一缺失即失败关闭退出——词条表缺席
    若静默跳过，语言规范检查悄然落空，等于没检查到却放行。"""
    missing = [
        name for name in CATALOG_FILES if not os.path.isfile(os.path.join(root, CATALOG_DIR, name))
    ]
    if not missing:
        return
    gate_report.fail(
        gate_report.Finding(
            rule=gate_report.RULE_EMPTY_SURFACE,
            path="",
            line=0,
            message="the language scan surface is incomplete: missing catalog files: %s"
            % ", ".join(missing),
            remedy="restore %s/%s; a missing catalog file means the entry language"
            " scan cannot complete" % (CATALOG_DIR, ", ".join(missing)),
        )
    )
    sys.exit(gate_report.EXIT_INFRA)
