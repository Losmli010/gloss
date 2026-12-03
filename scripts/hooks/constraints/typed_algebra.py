"""约束门禁·类型化代数：决策代数（Generation）与探测编号（ProbeId）的线
格式还原口（from_wire）调用点单点化——只允许出现在放行表登记的通道解码函
数体内，别处经线值现造代数等于绕开“壳的单一收发点”这条编译期事实的运行
时半边。豁免口径：集成测试与基准目录（tests/、benches/）整文件放行，源文
件里测试门控属性（cfg test）标注的块内构造放行——每条用例都从线值起步，
逐条绕道不现实。放行表按（文件，函数名）登记，登记的解码函数缺席即判罚
（表与代码单边漂移不得静默）；移动解码点必须连动改表。字符串字面量与注释
先置空再判（等长遮罩保住行号），字符字面量按启发式识别、撇号后非闭合引号
视为生存期标记忽略；已知盲区：经别名间接调用的调用点在纯文本判定下不可见
（裸引用无括号不构成调用形态），跨行的生僻字面量形态可能误遮代码括号，仓
库源码经统一格式化，实害有限。违规经统一诊断出口带规则标识报告，证据行完
整不截断。判定口径与取舍见记录文件。
"""

from __future__ import annotations

import os
import re
from typing import Any

import gate_report

from . import manifests

RULE_WIRE_DECODE_LOCALITY = "WIRE-DECODE-LOCALITY"

WIRE_DECODE_REMEDY = (
    "decode the wire generation only inside the registered channel decode function;"
    " moving the decode point must update the allow table and the record file together"
)

DECODE_TABLE_REMEDY = (
    "the registered decode function is gone: update the allow table in this module"
    " (and the record file) to the new home of the shell's single decode point"
)

# 放行表：线格式还原口（from_wire）的调用点只允许出现在这些函数体内；键为仓库相对路径。
# 接收分派助手（accept_event）是批处理入口（drain_events）的分派臂，解码面与宿主同边界
DECODE_FUNCTIONS = {
    "crates/gloss-app/src/flow/task.rs": ("drain_events", "accept_event"),
}

# 测试与基准目标整文件放行：路径段命中即豁免（用例与测量都从线值起步）
EXEMPT_DIR_SEGMENTS = ("tests", "benches")

# 调用形态：限定符或方法调用带括号；定义处无前置点号，不构成命中
WIRE_CALL = re.compile(r"(?:\.|::)\s*from_wire\s*\(")

CFG_TEST_ATTR = re.compile(r"#\[\s*cfg\s*\(\s*test\s*\)\s*\]")

CHAR_LITERAL = re.compile(r"'(\\(?:x[0-9a-fA-F]{2}|u\{[^}]*\}|.)|[^'\\])'")


def mask_code(text: str) -> str:
    """非代码字符统一置空格（等长）：字符串字面量、行注释与块注释的内容不
    参与判罚与括号配对；等长遮罩保住字节下标与行号的对应关系。"""
    out = list(text)
    i = 0
    n = len(text)
    while i < n:
        ch = text[i]
        if ch == '"':
            j = i + 1
            while j < n:
                if text[j] == "\\":
                    j += 2
                    continue
                if text[j] == '"':
                    break
                j += 1
            for k in range(i, min(j + 1, n)):
                out[k] = " "
            i = j + 1
            continue
        if ch == "/" and i + 1 < n and text[i + 1] == "/":
            j = text.find("\n", i)
            j = n if j < 0 else j
            for k in range(i, j):
                out[k] = " "
            i = j
            continue
        if ch == "/" and i + 1 < n and text[i + 1] == "*":
            j = text.find("*/", i + 2)
            j = n if j < 0 else j + 2
            for k in range(i, min(j, n)):
                out[k] = " "
            i = j
            continue
        if ch == "'":
            m = CHAR_LITERAL.match(text, i)
            if m is not None:
                for k in range(i, m.end()):
                    out[k] = " "
                i = m.end()
                continue
            i += 1
            continue
        i += 1
    return "".join(out)


def match_block(masked: str, open_idx: int) -> int | None:
    """从已指向开括号的下标做深度配对，返回配对闭括号的下标；越界返回空（None）。"""
    depth = 0
    for idx in range(open_idx, len(masked)):
        ch = masked[idx]
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
            if depth == 0:
                return idx
    return None


def block_after(masked: str, search_from: int) -> tuple[int, int] | None:
    """自给定下标（search_from）起找第一个开括号并返回整个块的下标区间。"""
    open_idx = masked.find("{", search_from)
    if open_idx < 0:
        return None
    close_idx = match_block(masked, open_idx)
    if close_idx is None:
        return None
    return open_idx, close_idx


def cfg_test_spans(masked: str) -> list[tuple[int, int]]:
    """测试门控属性（cfg test）身后第一个块的下标区间清单：属性直接贴函数
    时块即函数体，函数体本身也属测试面，过覆盖无害。"""
    spans = []
    for m in CFG_TEST_ATTR.finditer(masked):
        span = block_after(masked, m.end())
        if span is not None:
            spans.append(span)
    return spans


def decode_spans(
    masked: str, functions: tuple[str, ...]
) -> tuple[list[tuple[int, int]], list[str]]:
    """放行表登记的解码函数体下标区间清单与缺席函数名清单。"""
    spans = []
    missing = []
    for name in functions:
        m = re.search(r"\bfn\s+%s\b" % re.escape(name), masked)
        if m is None:
            missing.append(name)
            continue
        span = block_after(masked, m.end())
        if span is not None:
            spans.append(span)
    return spans, missing


def in_spans(pos: int, spans: list[tuple[int, int]]) -> bool:
    return any(start <= pos <= end for start, end in spans)


def line_no(text: str, pos: int) -> int:
    return text.count("\n", 0, pos) + 1


def is_exempt_path(rel_path: str) -> bool:
    return any(segment in rel_path.split("/") for segment in EXEMPT_DIR_SEGMENTS)


def run(
    root: str, loader: Any = None, report: manifests.Reporter | None = None
) -> tuple[list[str], list[str]]:
    """执行线格式解码单点约束，返回通过与失败两个清单。"""
    rep = report if report is not None else manifests.Reporter()
    violations = 0
    call_sites = 0
    scanned = 0
    for path in manifests.walk_rs(root):
        rel = manifests.rel(root, path)
        if is_exempt_path(rel):
            continue
        scanned += 1
        text = manifests.read_text(path, loader)
        masked = mask_code(text)
        exempt = cfg_test_spans(masked)
        allowed, missing = decode_spans(masked, DECODE_FUNCTIONS.get(rel, ()))
        for name in missing:
            rep.note(
                gate_report.Finding(
                    rule=RULE_WIRE_DECODE_LOCALITY,
                    path=rel,
                    line=1,
                    message="wire decode locality: registered decode function %r not found" % name,
                    evidence=rel,
                    remedy=DECODE_TABLE_REMEDY,
                )
            )
            violations += 1
        for m in WIRE_CALL.finditer(masked):
            call_sites += 1
            if in_spans(m.start(), exempt) or in_spans(m.start(), allowed):
                continue
            no = line_no(text, m.start())
            rep.note(
                gate_report.Finding(
                    rule=RULE_WIRE_DECODE_LOCALITY,
                    path=rel,
                    line=no,
                    message="wire decode locality: from_wire outside the registered decode function",
                    evidence=text.splitlines()[no - 1].strip(),
                    remedy=WIRE_DECODE_REMEDY,
                )
            )
            violations += 1
    for rel in DECODE_FUNCTIONS:
        if os.path.isfile(os.path.join(root, rel)):
            continue
        rep.note(
            gate_report.Finding(
                rule=RULE_WIRE_DECODE_LOCALITY,
                path=rel,
                line=1,
                message="wire decode locality: registered decode file %r not found" % rel,
                evidence=rel,
                remedy=DECODE_TABLE_REMEDY,
            )
        )
        violations += 1
    ok_line = (
        "wire decode locality (%d .rs files scanned, %d from_wire call sites, %d violations)"
        % (scanned, call_sites, violations)
    )
    return [ok_line], rep.lines
