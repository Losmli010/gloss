"""文案域检查一·文案字面量拦截：四个扫描面的生产代码里，字符串、单字符与
原始字符串字面量出现非英文字节（ASCII）即违规；字符串字面量落在界面渲染
入口（显示调用点）上即便纯英文也违规——界面文案只许出自文案表。测试模块、
注释与属性内部（静态检查的元信息）不在判罚面。非文案字形与自检样张用行尾
放行标记豁免，显示调用点之外的纯英文硬编码不可由文本判定，靠人工评审。
字面量扫描面的四个源码目录任一缺失按失败关闭退出——目录缺席若静默跳过，
对应扫描面悄然缩水，等于没检查到却放行。词法状态机、属性与测试模块的跳过
口径、豁免语义的取舍见记录文件。
"""

from __future__ import annotations

import os
import re
import sys
from collections.abc import Iterator
from typing import Any

import gate_report

from . import scan

RULE_I18N_LITERAL = "I18N-LITERAL"

SCAN_DIRS = "gloss-app / root crate / gloss-core / gloss-platform src"
ALLOW_MARKER = "i18n:allow"

LITERAL_REMEDY = (
    "add the entry to the catalog (zh.toml and en.toml, key gloss_<module>_<item>)"
    " and read it via Text; not copy (icon glyphs, selftest strings, list bullets,"
    " etc.): add i18n:allow at the end of the line with a reason"
)

DISPLAY_SITE_RE = re.compile(
    r'\b(?:ui\.label|ui\.button|RichText::new|selected_text|on_hover_text|hint_text)\(\s*"'
    r'|[^_\w]\.text\(\s*"'
)

SCAN_BASES = (
    os.path.join("crates", "gloss-app", "src"),
    "src",
    os.path.join("crates", "gloss-core", "src"),
    os.path.join("crates", "gloss-platform", "src"),
)

EMPTY_SURFACE_MESSAGE = "the copy scan surface is incomplete: missing source directories: %s"

EMPTY_SURFACE_REMEDY = (
    "run the gate from the workspace root; a missing source directory means the"
    " literal scan cannot complete"
)


def rs_files(base: str) -> Iterator[str]:
    if not os.path.isdir(base):
        return
    for dirpath, dirnames, filenames in os.walk(base):
        dirnames[:] = sorted(d for d in dirnames if d != "tests")
        for name in sorted(filenames):
            if name.endswith(".rs"):
                yield os.path.join(dirpath, name)


def skip_blanks(src: str, i: int) -> int:
    n = len(src)
    while i < n:
        c = src[i]
        if c in " \t\r\n":
            i += 1
        elif c == "/" and i + 1 < n and src[i + 1] == "/":
            while i < n and src[i] != "\n":
                i += 1
        elif c == "/" and i + 1 < n and src[i + 1] == "*":
            depth = 1
            i += 2
            while i < n and depth:
                if src.startswith("/*", i):
                    depth += 1
                    i += 2
                elif src.startswith("*/", i):
                    depth -= 1
                    i += 2
                else:
                    i += 1
        else:
            break
    return i


def read_word(src: str, i: int) -> tuple[str, int]:
    j = i
    while j < len(src) and (src[j].isalnum() or src[j] == "_"):
        j += 1
    return src[i:j], j


def attribute_span(src: str, i: int) -> tuple[int, str]:
    """入参下标（i）指向井号字符。是属性（#[..] 或 #![..]）时返回结束下标
    与方括号内文本两个值，否则原下标与空串成对返回。方括号内的字符串、
    单字符（char）与原始字符串按字面量整体跳过，其中的右方括号不参与
    配对。"""
    n = len(src)
    j = i + 1
    if j < n and src[j] == "!":
        j += 1
    if j >= n or src[j] != "[":
        return i, ""
    depth = 1
    j += 1
    inner_start = j
    while j < n and depth:
        c = src[j]
        nxt = src[j + 1] if j + 1 < n else ""
        if c == '"':
            j += 1
            while j < n and src[j] != '"':
                j += 2 if src[j] == "\\" else 1
            j += 1
            continue
        if c == "r" and nxt in ('"', "#"):
            k = j + 1
            h = 0
            while k < n and src[k] == "#":
                h += 1
                k += 1
            if k < n and src[k] == '"':
                j = k + 1
                while j < n:
                    if src[j] == '"':
                        m = 0
                        while m < h and j + 1 + m < n and src[j + 1 + m] == "#":
                            m += 1
                        if m == h:
                            j += 1 + h
                            break
                    j += 1
                continue
        if c == "'":
            if nxt == "\\":
                j += 2
                while j < n and src[j] != "'":
                    j += 2 if src[j] == "\\" else 1
                j += 1
                continue
            if nxt and nxt != "'" and j + 2 < n and src[j + 2] == "'":
                j += 3
                continue
            j += 1
            continue
        if c == "[":
            depth += 1
        elif c == "]":
            depth -= 1
            if depth == 0:
                return j + 1, src[inner_start:j]
        j += 1
    return n, src[inner_start:n]


def test_mod_brace(src: str, i: int) -> int | None:
    """测试属性（#[cfg(test)]）结束后，若紧跟一个带花括号体的模块（mod）
    项（可带其他属性与可见性（pub）修饰），返回其花括号体的下标；否则
    返回空表值（无体的模块声明、其他项均不算）。"""
    while True:
        i = skip_blanks(src, i)
        if i < len(src) and src[i] == "#":
            end, _ = attribute_span(src, i)
            if end == i:
                break
            i = end
            continue
        word, j = read_word(src, i)
        if word == "pub":
            i = j
            i = skip_blanks(src, i)
            if i < len(src) and src[i] == "(":
                depth = 1
                i += 1
                while i < len(src) and depth:
                    if src[i] == "(":
                        depth += 1
                    elif src[i] == ")":
                        depth -= 1
                    i += 1
            continue
        if word == "mod":
            i = j
            i = skip_blanks(src, i)
            _, j2 = read_word(src, i)
            if j2 == i:
                return None
            i = skip_blanks(src, j2)
            if i < len(src) and src[i] == "{":
                return i
            return None
        return None


def literal_lines(src: str, texts: dict[int, str] | None = None) -> tuple[set[int], set[int]]:
    """生产代码（注释、属性、测试模块（#[cfg(test)] mod）项之外）里的字面量
    行号，返回非英文字节字面量行号与字符串字面量行号两个集合；前者是任意
    位置的判罚面，后者供显示调用点检查用——纯英文的界面文案只能靠调用点
    形状判定。可选的出参（texts）按行收集字面量内容（转义序列不展开，与
    命中口径一致），供按字符内容判罚的检查复用同一趟状态机；行号是该字符
    所在行。"""
    hits = set()
    sites = set()
    i, n, line = 0, len(src), 1
    state = "code"
    hashes = 0
    block_depth = 0
    test_depth = 0
    test_pending = False
    while i < n:
        c = src[i]
        nxt = src[i + 1] if i + 1 < n else ""
        if c == "\n":
            line += 1
        if state == "line":
            if c == "\n":
                state = "code"
            i += 1
            continue
        if state == "block":
            if c == "/" and nxt == "*":
                block_depth += 1
                i += 2
                continue
            if c == "*" and nxt == "/":
                block_depth -= 1
                i += 2
                if block_depth == 0:
                    state = "code"
                continue
            i += 1
            continue
        if state in ("str", "raw"):
            if state == "str":
                if c == "\\":
                    # 续行符（反斜杠紧跟换行）：换行被转义吞掉，行计数要手动补上，
                    # 否则后续命中整段失步、i18n:allow 按行放行失效
                    if i + 1 < n and src[i + 1] == "\n":
                        line += 1
                    i += 2
                    continue
                if c == '"':
                    state = "code"
                    i += 1
                    continue
            elif c == '"':
                k = 0
                while k < hashes and i + 1 + k < n and src[i + 1 + k] == "#":
                    k += 1
                if k == hashes:
                    state = "code"
                    i += 1 + hashes
                    continue
            if test_depth == 0 and not test_pending:
                if ord(c) > 127:
                    hits.add(line)
                sites.add(line)
                if texts is not None:
                    texts[line] = texts.get(line, "") + c
            i += 1
            continue
        if state == "char":
            if c == "\\":
                i += 2
                continue
            if c == "'":
                state = "code"
            elif ord(c) > 127 and test_depth == 0 and not test_pending:
                hits.add(line)
            if texts is not None and test_depth == 0 and not test_pending:
                texts[line] = texts.get(line, "") + c
            i += 1
            continue
        if c == "/" and nxt == "/":
            state = "line"
            i += 2
            continue
        if c == "/" and nxt == "*":
            state = "block"
            block_depth = 1
            i += 2
            continue
        if c == "#":
            end, inner = attribute_span(src, i)
            if end > i:
                if inner.replace(" ", "").replace("\t", "") == "cfg(test)":
                    brace = test_mod_brace(src, end)
                    if brace is not None:
                        test_pending = True
                        line += src.count("\n", i, brace)
                        i = brace
                        continue
                line += src.count("\n", i, end)
                i = end
                continue
            i += 1
            continue
        if c == "r":
            j = i + 1
            h = 0
            while j < n and src[j] == "#":
                h += 1
                j += 1
            if j < n and src[j] == '"':
                state = "raw"
                hashes = h
                i = j + 1
                continue
            i += 1
            continue
        if c == '"':
            state = "str"
            i += 1
            continue
        if c == "'":
            if nxt == "\\":
                state = "char"
                i += 1
                continue
            if nxt and nxt != "'" and i + 2 < n and src[i + 2] == "'":
                state = "char"
                i += 1
                continue
            i += 1
            continue
        if test_pending:
            test_pending = False
            if c == "{":
                test_depth += 1
                i += 1
                continue
        if test_depth > 0:
            if c == "{":
                test_depth += 1
            elif c == "}":
                test_depth -= 1
        i += 1
    return hits, sites


def guard_scan_dirs(root: str) -> None:
    """字面量扫描面守卫：四个源码目录任一缺失即失败关闭退出——目录缺席若静默
    跳过，对应扫描面悄然缩水，等于没检查到却放行。"""
    missing = [
        base.replace(os.sep, "/")
        for base in SCAN_BASES
        if not os.path.isdir(os.path.join(root, base))
    ]
    if not missing:
        return
    gate_report.fail(
        gate_report.Finding(
            rule=gate_report.RULE_EMPTY_SURFACE,
            path="",
            line=0,
            message=EMPTY_SURFACE_MESSAGE % ", ".join(missing),
            remedy=EMPTY_SURFACE_REMEDY,
        )
    )
    sys.exit(gate_report.EXIT_INFRA)


def literal_findings(root: str, loader: Any = None) -> list[gate_report.Finding]:
    """检查一：四个扫描面的生产代码字面量，逐行全量返回违规条目——非英文字节（ASCII）
    字面量任意位置即拦，字符串字面量落在显示调用点（界面渲染入口）上即便
    纯英文也拦，界面文案只许出自文案表。"""
    out = []
    for base in SCAN_BASES:
        for path in rs_files(os.path.join(root, base)):
            rel = os.path.relpath(path, root).replace(os.sep, "/")
            lines = scan.read_lines(path, loader)
            hits, sites = literal_lines("\n".join(lines))
            for ln in sorted(hits | sites):
                if ln not in hits and not DISPLAY_SITE_RE.search(lines[ln - 1]):
                    continue
                line = lines[ln - 1]
                if ALLOW_MARKER in line:
                    if gate_report.allow_reason_missing(ALLOW_MARKER, line):
                        out.append(gate_report.allow_reason_finding(ALLOW_MARKER, rel, ln, line))
                    continue
                message = "embeds a copy literal" if ln in hits else "embeds a display literal"
                out.append(
                    gate_report.Finding(
                        rule=RULE_I18N_LITERAL,
                        path=rel,
                        line=ln,
                        message=message,
                        evidence=line,
                        remedy=LITERAL_REMEDY,
                    )
                )
    return out
