"""约束门禁·类型化代数：决策代数（Generation）与探测编号（ProbeId）的线
格式还原口（from_wire）调用点单点化——只允许出现在放行表登记的通道解码函
数体内，别处经线值现造代数等于绕开“壳的单一收发点”这条编译期事实的运行
时半边。豁免口径：集成测试与基准目录（tests/、benches/）整文件放行，源文
件里测试门控属性（cfg test）标注的块内构造放行——每条用例都从线值起步，
逐条绕道不现实；属性贴的是分号或闭花括号终结的条目（分号终结的条目、逗
号终结的字段与字面量字段——终止符在括号深度零处先于花括号出现）时视为
无块可豁免，不吞并外层与后续生产代码；豁免区间自属性起点起，直接贴属性
的函数名同样落在测试面。放行表按（文件，函数名）登记，登记的解码函数缺
席（含只在测试块内同名、无函数体声明）即判罚（表与代码单边漂移不得静
默）；移动解码点必须连动改表。字符串字面量与注释先置空再判（等长遮罩保
住行号）：普通字符串按转义扫描，原始字符串字面量（raw string）整段置空、
内部反斜杠不转义，字符字面量按启发式识别、撇号后非闭合引号视为生存期标
记忽略。调用形态按限定符或点号前缀的还原口引用识别，不以括号为必要条件
——直接调用、高阶函数传参与函数指针别名同在判罚面；定义处无前置点号，不
构成命中。已知边界：判定按名字工作，重定义同名函数属定义面（编译期可见
性管辖），不在本规则的调用形态判罚面。违规经统一诊断出口带规则标识报告，
证据行完整不截断。判定口径与取舍见记录文件。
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
# 接收分派助手（accept_event）是批处理入口（drain_events）的分派臂，与宿主同边界，
# 全部解码调用都在此函数体内
DECODE_FUNCTIONS = {
    "crates/gloss-app/src/flow/task.rs": ("accept_event",),
}

# 测试与基准目标整文件放行：路径段命中即豁免（用例与测量都从线值起步）
EXEMPT_DIR_SEGMENTS = ("tests", "benches")

# 调用形态：限定符或点号前缀的还原口引用——不以括号为必要条件，高阶函数
# 传参与函数指针别名同样命中；定义处无前置点号，不构成命中
WIRE_CALL = re.compile(r"(?:\.|::)\s*from_wire\b")

CFG_TEST_ATTR = re.compile(r"#\[\s*cfg\s*\(\s*test\s*\)\s*\]")

CHAR_LITERAL = re.compile(r"'(\\(?:x[0-9a-fA-F]{2}|u\{[^}]*\}|.)|[^'\\])'")

# 原始字符串起点：前一位非标识符字符的字母系前缀加零或多个井号再接引号；
# 终结引号须配同数量的井号，内部反斜杠不转义
RAW_STRING = re.compile(r"(?<![A-Za-z0-9_])(?:b|c)?r(#*)\"")


def mask_code(text: str) -> str:
    """非代码字符统一置空格（等长）：字符串字面量（普通与原始）、行注释与
    块注释的内容不参与判罚与括号配对；等长遮罩保住字节下标与行号的对应关
    系。"""
    out = list(text)
    i = 0
    n = len(text)
    while i < n:
        ch = text[i]
        m = RAW_STRING.match(text, i)
        if m is not None:
            hashes = m.group(1)
            terminator = '"' + hashes
            end = text.find(terminator, m.end())
            end = n if end < 0 else end + 1 + len(hashes)
            for k in range(i, min(end, n)):
                out[k] = " "
            i = end
            continue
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


def attr_chain_end(masked: str, pos: int) -> int:
    """跳过紧跟的属性链（井号方括号形式，内容已遮罩、只含配对方括号），返
    回其后首个非属性位置。"""
    i = pos
    n = len(masked)
    while True:
        while i < n and masked[i] in " \t\r\n":
            i += 1
        if masked.startswith("#[", i):
            j = masked.find("]", i)
            if j < 0:
                return i
            i = j + 1
            continue
        return i


def block_after(masked: str, search_from: int) -> tuple[int, int] | None:
    """自给定下标（search_from）起在圆括号与方括号深度为零处向前扫描：花括
    号先到即返回该块的下标区间（进入深度配对）；分号或闭花括号先到（贴的
    是分号终结条目或逗号终结的字段与字面量字段）返回空（None），不吞并外层
    与后续的代码块。顶层逗号不截断，泛型与约束子句（where）不受影响。"""
    paren = 0
    bracket = 0
    for idx in range(search_from, len(masked)):
        ch = masked[idx]
        if ch == "(":
            paren += 1
        elif ch == ")":
            paren -= 1
        elif ch == "[":
            bracket += 1
        elif ch == "]":
            bracket -= 1
        elif paren == 0 and bracket == 0:
            if ch == "{":
                close_idx = match_block(masked, idx)
                if close_idx is None:
                    return None
                return idx, close_idx
            if ch in ";}":
                return None
    return None


def cfg_test_spans(masked: str) -> list[tuple[int, int]]:
    """测试门控属性（cfg test）标注块的下标区间清单：区间自属性起点起（含
    属性链与函数头），终于配对闭花括号——直接贴属性的函数名同样落在测试
    面内；分号或闭花括号先到即视为无块可豁免；属性直接贴函数时块即函数
    体，函数体本身也属测试面，过覆盖无害。"""
    spans = []
    for m in CFG_TEST_ATTR.finditer(masked):
        span = block_after(masked, attr_chain_end(masked, m.end()))
        if span is not None:
            spans.append((m.start(), span[1]))
    return spans


def decode_spans(
    masked: str, functions: tuple[str, ...], exempt: list[tuple[int, int]]
) -> tuple[list[tuple[int, int]], list[str]]:
    """放行表登记的解码函数体下标区间清单与缺席函数名清单：落在测试块内的
    同名函数不作数（漂移守卫只认生产面），无函数体（分号终结的声明）或生产
    面无此名同样计缺席。"""
    spans = []
    missing = []
    for name in functions:
        found = []
        for m in re.finditer(r"\bfn\s+%s\b" % re.escape(name), masked):
            if in_spans(m.start(), exempt):
                continue
            span = block_after(masked, m.end())
            if span is not None:
                found.append(span)
        if not found:
            missing.append(name)
        else:
            spans.extend(found)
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
        allowed, missing = decode_spans(masked, DECODE_FUNCTIONS.get(rel, ()), exempt)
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
