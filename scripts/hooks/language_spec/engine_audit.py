#!/usr/bin/env python3
"""语言规范·审计批：两区适配器共用的引擎审计单点——待审文本去重成行，收尾
整批送规范包命令行只审计。档案号与目标语言随构造携带，会话两相的守界由适
配器承载，本件只管行的去重登记与一次引擎进程：一个门禁一次引擎进程，逐行
进逐行出按身份回配，行正文须是与原行逐位对齐的等长掩蔽文本；引擎缺席或协
议破损按失败关闭处置。判定的正文与发现不进错误消息，错误只带身份与协议细
节；新鲜度由配方保证，本件直调二进制不逐门禁套构建层。"""

from __future__ import annotations

import os
import sys

_HOOKS = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
if _HOOKS not in sys.path:
    sys.path.insert(0, _HOOKS)

import gate_report  # noqa: E402
import plumb_engine  # noqa: E402


class Audit:
    """一次门禁的引擎审计批：待审文本去重登记成行，整批解析回发现映射；行可
    带整篇标题标记，逐行记录不带。"""

    def __init__(self, profile: str, target: str) -> None:
        self._profile = profile
        self._target = target
        self._row_of_text: dict[tuple, str] = {}
        self._rows: list[dict] = []

    def reset(self) -> None:
        """清空批次：会话开闭时由适配器调用，行身份不跨门禁复用。"""
        self._row_of_text = {}
        self._rows = []

    def row_of(self, text: str, headings: tuple[tuple[int, int, int], ...] = ()) -> str:
        """待审文本去重登记成行：同文同标记共享同行身份，返回身份供发现回配；
        整篇记录的标题标记（起、止、层级三元组）随行携带，逐行记录不带。"""
        known = self._row_of_text.get((text, headings))
        if known is None:
            known = "row-%d" % len(self._rows)
            self._row_of_text[(text, headings)] = known
            row = {"id": known, "text": text, "opaque": [], "target": self._target}
            if headings:
                row["headings"] = [list(mark) for mark in headings]
            self._rows.append(row)
        return known

    def flush(self) -> dict[str, list[dict]]:
        """整批送引擎只审计：返回行身份到发现清单的映射，批次随解析清空；
        空批不起子进程，引擎缺席或协议破损按失败关闭处置。"""
        rows, self._rows, self._row_of_text = self._rows, [], {}
        if not rows:
            return {}
        try:
            binary = plumb_engine.resolve_binary()
            answers = plumb_engine.check(binary, self._profile, rows)
        except plumb_engine.EngineUnavailable as exc:
            gate_report.fail(
                gate_report.infra_failure("the prose engine audit cannot run", evidence=str(exc))
            )
            sys.exit(gate_report.EXIT_INFRA)
        return answers
