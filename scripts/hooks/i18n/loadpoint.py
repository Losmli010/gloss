"""文案域检查二·装入点集中：文案文件是编译期资源，装入与解析只允许发生在
统一装入点一处，别处编译期引入就绕开了类型化文案表与双语键一致性测试；内
容检索委托共享引擎，逐行全量报告。"""

from __future__ import annotations

import os
import sys
from typing import Any

import gate_report
import rg_engine

from . import scan

RULE_I18N_LOADPOINT = "I18N-LOADPOINT"

OWNER = "crates/gloss-app/src/ui/i18n.rs"

LOADPOINT_REMEDY = (
    "move the include into the single load point; read the copy via Text at the use site"
)

INCLUDE_EXPRESSION = r"include_(str|bytes)!\([^)]*i18n"


def loadpoint_findings(root: str, loader: Any = None) -> tuple[int, list[gate_report.Finding]]:
    """检查二：装入点集中——文案文件是编译期资源，装入与解析只允许发生在统
    一装入点一处，别处编译期引入就绕开了类型化文案表与双语键一致性测试；
    内容检索委托共享引擎，逐行全量报告，返回扫描的本语言（rs）文件数与违规条目。"""
    all_rs = [os.path.relpath(f, root).replace(os.sep, "/") for f in scan.scan_all_rs(root)]
    targets = [f for f in all_rs if f != OWNER]
    try:
        hits = rg_engine.run(root, [INCLUDE_EXPRESSION], targets)
    except RuntimeError as exc:
        gate_report.fail(
            gate_report.infra_failure("cannot complete the i18n load point scan: %s" % exc)
        )
        sys.exit(gate_report.EXIT_INFRA)
    out = []
    for rel in targets:
        file_hits = hits.get(rel, {})
        for no in sorted(file_hits):
            out.append(
                gate_report.Finding(
                    rule=RULE_I18N_LOADPOINT,
                    path=rel,
                    line=no,
                    message="%s line %d references the i18n resource outside the load"
                    " point — only %s may include it" % (rel, no, OWNER),
                    evidence=file_hits[no],
                    remedy=LOADPOINT_REMEDY,
                )
            )
    return len(all_rs), out
