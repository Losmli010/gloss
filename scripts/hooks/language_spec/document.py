#!/usr/bin/env python3
"""语言规范·文档适配器：标记语言文档的整篇记录统一经规范引擎命令行的仓库
文档档审计，本模块收口审计会话、标记语言的等长掩蔽全文与标题标记投喂、引
擎发现到门禁标识的折算与提示级基线过滤。入口契约（工作包 7.1）由本模块兑现：
适配器送等长掩蔽的全文、外部区域与标题层级区间，引擎不见标记——块级结构
（围栏与缩进码块、数学块、超文本块、分隔线、目次分隔行、引用定义行）整块
掩蔽并登记外部区域，行内结构（行内代码、链接、数学段、占位符段、强调定界符、
引用条记号、行首标题记号）只掩蔽不划区，列举与序次记号是文档要素的本体不掩
蔽，保留给引擎的要素扫描；标题层级随解析树投喂，编号向量、序次形式与点号
形态由引擎自行判读。下划线式标题（Setext）的下划线整行掩蔽。掩蔽后文本
与原文档逐位对齐，发现的字符下标直接折回文档行号。引擎发现统一折入门禁的
提示级标识（PROSE-DOCUMENT），警告前缀只报不改；存量发现经文档规范基线静默、只报新增，基线只缩不涨（登记与清理走体
检入口的文档面）。会话两相与中英两区适配器同构：登记即刻返回，收尾一次性
解析整批（一个门禁一次引擎进程），会话未开即登记、未闭即解析都当场报错，
引擎缺席或协议破损按失败关闭处置。本模块自身注释同规。

"""

from __future__ import annotations

import os
import re
import sys
from bisect import bisect_right
from contextlib import contextmanager
from dataclasses import dataclass

_HOOKS = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
if _HOOKS not in sys.path:
    sys.path.insert(0, _HOOKS)

import gate_report  # noqa: E402
import prose_norm  # noqa: E402

from language_spec.coderef import (  # noqa: E402
    CODE_SPAN,
    MATH_SPAN,
    PLACEHOLDER_SPAN,
    markdown_parser,
    mask_matches,
    strip_links,
)
from language_spec.engine_audit import Audit  # noqa: E402

RULE_PROSE_DOCUMENT = "PROSE-DOCUMENT"

# 仓库文档档：规范包内的档案号，目标中文、文档作用面；发现恒为只报，折算侧
# 不再分通道
REPO_PROFILE = "repo_doc"

# 文档规范基线：提示级标识（PROSE-DOCUMENT）的存量放行面，与散文规范基线
# 同构同源（prose_norm），登记与清理走体检入口的文档面；头注随面自带住基线
# 库，落盘与重置共用
BASELINE_PATH = os.path.join(
    os.path.dirname(os.path.abspath(__file__)), "..", "prose_document_baseline.toml"
)

# 证据截断的省略号尾巴：证据排版不是判罚事实
EVIDENCE_TAIL = "…"  # langspec:allow 截断省略号是证据排版，非判罚事实

DOCUMENT_REMEDY = (
    "review the document against the pack norm named in the message;"
    " existing findings live in scripts/hooks/prose_document_baseline.toml"
    " and only new ones are reported"
)

# 目次分隔行的整行掩蔽：单元格全是连线、冒号与竖线的行是结构框架不是散文
SEPARATOR_ROW = re.compile(r"^[\s|:-]*$")  # langspec:allow 目次分隔行记号集，结构记号正则
# 引用定义行：行首方括号标签加冒号加目标是链接骨架不是散文
REFERENCE_DEFINITION = re.compile(r"^ {0,3}\[[^\]]+\]:\s*\S")
# 行首标题记号：至多三空格缩进的井号族一至六个加空白
ATX_PREFIX = re.compile(r"^ {0,3}(#{1,6})(?:[ \t]+|$)")
# 标题闭合序列：行尾空白加井号族
ATX_CLOSURE = re.compile(r"[ \t]+#+[ \t]*$")
# 下划线式标题（Setext）行：整行等号或连线加尾随空白
SETEXT_UNDERLINE = re.compile(r"^ {0,3}(?:=+|-+)[ \t]*$")
# 引用条记号：行首至多三空格的嵌套尖括号
QUOTE_PREFIX = re.compile(r"^ {0,3}(?:>[ \t]?)+")
# 强调定界符的运行段：星号下划线波浪线的连续串；配对掩蔽，落单运行是列举符
# 号或连接号，保留给行级要素判读
EMPH_RUN = re.compile(r"[*_~]+")


@dataclass(frozen=True)
class Stream:
    """一篇文档的引擎输入面：等长掩蔽全文（换行原位保留）、外部区域（块级结
    构区间）与标题标记（起、止、层级三元组），坐标同为文档字符下标。"""

    text: str
    opaque: tuple[tuple[int, int], ...]
    headings: tuple[tuple[int, int, int], ...]


def prose_stream(src: str) -> Stream:
    """标记语言文档到引擎输入面：行模型与解析树同源（先做与解析器相同的换行
    归一化再切行），块级边界取自解析树，行内掩蔽逐行施用不跨界配对；标题标
    记随标题记号投喂，文字为空的标题不投喂。"""
    text = src.replace("\r\n", "\n").replace("\r", "\n")
    lines = text.split("\n")
    offsets: list[int] = []
    position = 0
    for line in lines:
        offsets.append(position)
        position += len(line) + 1
    offsets.append(position)
    blanked = [False] * len(lines)
    out = list(text)
    opaque: list[tuple[int, int]] = []
    headings: list[tuple[int, int, int]] = []
    for token in markdown_parser().parse(text):
        token_map = getattr(token, "map", None)
        if token_map is None:
            continue
        start, end = token_map
        kind = token.type
        if kind in ("fence", "code_block", "math_block", "html_block"):
            _blank_lines(out, offsets, blanked, start, end)
            opaque.append(_block_region(offsets, start, end, len(text)))
        elif kind == "hr":
            _blank_lines(out, offsets, blanked, start, end)
        elif kind == "table_open":
            _blank_table_frames(out, offsets, blanked, start, end)
        elif kind == "heading_open":
            _mark_heading(out, offsets, blanked, headings, token, start, end)
    for index, line in enumerate(lines):
        if not blanked[index] and line.strip():
            _blank_inline(out, offsets, index, line)
    return Stream("".join(out), tuple(opaque), tuple(headings))


def _block_region(offsets: list[int], start: int, end: int, length: int) -> tuple[int, int]:
    """块级结构的外部区域：块首行起点到块末行的行界——区域含块内换行，其后
    一行的行界与之相接不相交，行级分类与引注扫描各自跳过；行界越界封顶到文
    档长度（末行无换行或文件尾无收行时行界多计一位）。"""
    return offsets[start], min(offsets[end], length)


def _blank_lines(
    out: list[str], offsets: list[int], blanked: list[bool], start: int, end: int
) -> None:
    """行区间整行掩蔽：掩蔽后文本与原文档逐位对齐，换行原位保留，行级分类跳
    过整行掩蔽的行。"""
    for index in range(start, min(end, len(blanked))):
        _mask_span(out, offsets[index], offsets[index + 1])
        blanked[index] = True


def _blank_table_frames(
    out: list[str], offsets: list[int], blanked: list[bool], start: int, end: int
) -> None:
    """表格框架掩蔽：分隔行整行掩蔽，内容行只掩竖线记号——单元格内容是散文，
    竖线是结构记号，行级要素分类照跑。"""
    for index in range(start, min(end, len(blanked))):
        line = _line_at(out, offsets, index)
        if SEPARATOR_ROW.match(line):
            _mask_span(out, offsets[index], offsets[index + 1])
            blanked[index] = True
            continue
        for position, char in enumerate(line):
            if char == "|" and (position == 0 or line[position - 1] != "\\"):
                _mask_span(out, offsets[index] + position, offsets[index] + position + 1)


def _mark_heading(
    out: list[str],
    offsets: list[int],
    blanked: list[bool],
    headings: list[tuple[int, int, int]],
    token,
    start: int,
    end: int,
) -> None:
    """标题记号掩蔽与标题标记投喂：井号族的行首记号与闭合序列掩蔽，下划线
    式标题（Setext）的下划线整行掩蔽；标题标记取剥记号后剥首尾空白的文字区
    间，层级随解析树的标题名，文字为空的标题不投喂（空标题进要素表是表内噪
    音）。"""
    level = int(token.tag[1:]) if token.tag.startswith("h") else 1
    if end - start > 1 and SETEXT_UNDERLINE.match(_line_at(out, offsets, end - 1)):
        _blank_lines(out, offsets, blanked, end - 1, end)
        text_start, text_end = _text_region(out, offsets, start, end - 1)
        if text_end > text_start:
            headings.append((text_start, text_end, level))
        return
    line = _line_at(out, offsets, start)
    matched = ATX_PREFIX.match(line)
    if matched is None:
        return
    _mask_span(out, offsets[start], offsets[start] + matched.end())
    body_start = matched.end()
    closure = ATX_CLOSURE.search(line, body_start)
    body_end = closure.start() if closure is not None else len(line)
    if closure is not None:
        _mask_span(out, offsets[start] + body_end, offsets[start] + len(line))
    body = line[body_start:body_end]
    lead = len(body) - len(body.lstrip())
    trail = len(body) - len(body.rstrip())
    text_start = offsets[start] + body_start + lead
    text_end = offsets[start] + body_end - trail
    if text_end > text_start:
        headings.append((text_start, text_end, level))


def _blank_inline(out: list[str], offsets: list[int], index: int, line: str) -> None:
    """内容行的行内掩蔽：引用定义行整行掩蔽，行内代码、链接、数学段与占位符
    段整段掩蔽，引用条记号与强调定界符掩蔽；掩蔽只在行内施用，记号不跨界配
    对，掩蔽写回按差位落点——掩蔽面只会把字符换空白。"""
    base = offsets[index]
    if REFERENCE_DEFINITION.match(line):
        _mask_span(out, base, base + len(line))
        return
    masked = mask_matches(QUOTE_PREFIX, line)
    masked = strip_links(masked)
    masked = mask_matches(CODE_SPAN, masked)
    masked = mask_matches(MATH_SPAN, masked)
    masked = mask_matches(PLACEHOLDER_SPAN, masked)
    masked = _blank_emphasis_runs(masked)
    for position, target in enumerate(masked):
        if target == " " and line[position] != " ":
            out[base + position] = " "


def _blank_emphasis_runs(line: str) -> str:
    """强调定界符的配对掩蔽：同字符等长运行段就近配对，两处定界符掩蔽、内容
    保留；下划线词内不配（标识符本位），单波浪线不配（连接号），落单运行原样
    保留给行级要素判读。"""
    runs = [(match.start(), match.end(), match.group()[0]) for match in EMPH_RUN.finditer(line)]
    used = [False] * len(runs)
    masked = list(line)
    for first, (start, end, char) in enumerate(runs):
        if used[first] or (char == "~" and end - start < 2):
            continue
        if char == "_" and start > 0 and line[start - 1].isalnum():
            continue
        for second in range(first + 1, len(runs)):
            other_start, other_end, other_char = runs[second]
            if used[second] or other_char != char or other_end - other_start != end - start:
                continue
            if char == "_" and other_end < len(line) and line[other_end].isalnum():
                continue
            for position in range(start, end):
                masked[position] = " "
            for position in range(other_start, other_end):
                masked[position] = " "
            used[first] = used[second] = True
            break
    return "".join(masked)


def _line_at(out: list[str], offsets: list[int], index: int) -> str:
    """当前掩蔽态的第几行原文：掩蔽只改字符不改长度，行边界由偏移表定位。"""
    return "".join(out[offsets[index] : offsets[index + 1]])


def _mask_span(out: list[str], start: int, end: int) -> None:
    """区间掩蔽：逐字符换空白，换行原位保留。"""
    for position in range(start, min(end, len(out))):
        if out[position] != "\n":
            out[position] = " "


def _text_region(out: list[str], offsets: list[int], start: int, end: int) -> tuple[int, int]:
    """行区间剥首尾空白后的文字区间：起点取首行剥首空白，终点取末行剥尾空白，
    坐标为文档字符下标。"""
    head = _line_at(out, offsets, start)
    lead = len(head) - len(head.lstrip())
    tail = _line_at(out, offsets, end - 1)
    trail = len(tail) - len(tail.rstrip())
    return offsets[start] + lead, offsets[end - 1] + len(tail) - trail


# ---- 会话两相 ----

AUDIT = Audit(REPO_PROFILE, "zh")

_SESSION_OPEN = False
_PENDING: list[_Document] = []

# 整批解析的原始计数累计：文件加规则号到发现合计，判罚路径只读不写；体检入
# 口的文档面按一次实跑的全量计数对照基线，跨批不清零（与散文规范基线同口径）
LAST_TALLY: dict[tuple[str, str], int] = {}


@dataclass(frozen=True)
class _Document:
    """一条整篇记录的判罚落点：文档路径、引擎行身份、掩蔽全文与行起点表——
    发现的字符下标经行起点表折回文档行号，证据随掩蔽全文切取。"""

    path: str
    row: str
    text: str
    line_starts: tuple[int, ...]


@contextmanager
def engine_session():
    """审计会话的开关：登记入口即刻返回、收尾一次解析整批，两相之间由本上下
    文守界——未开即登记或未闭即解析都当场报错；会话不嵌套，逐门禁各开各的，
    行身份缓存随退出清空。"""
    global _SESSION_OPEN, _PENDING
    if _SESSION_OPEN:
        raise RuntimeError("a document audit session is already open")
    _SESSION_OPEN = True
    _PENDING = []
    AUDIT.reset()
    try:
        yield
    finally:
        _SESSION_OPEN = False
        _PENDING = []
        AUDIT.reset()


def document_problems(rel: str, src: str) -> list[gate_report.Finding]:
    """整篇记录的登记入口：掩蔽全文加外部区域加标题标记一次投喂，即刻返回空
    表——引擎发现由收尾解析统一回填；掩蔽后无可判文字的文档不进审计面。"""
    if not _SESSION_OPEN:
        raise RuntimeError("the document audit session is closed: open engine_session first")
    stream = prose_stream(src)
    if not stream.text.strip():
        return []
    row = AUDIT.row_of(stream.text, stream.headings)
    _PENDING.append(
        _Document(
            path=rel,
            row=row,
            text=stream.text,
            line_starts=_line_starts(stream.text),
        )
    )
    return []


def flush_pending() -> list[gate_report.Finding]:
    """会话收尾的整批解析：整篇记录一批送仓库文档档，引擎发现统一折入门禁的
    提示级标识并按文档行号落位；提示级发现经文档规范基线静默存量、照报新增。
    引擎缺席或协议破损按失败关闭处置。"""
    global _PENDING, LAST_TALLY
    if not _SESSION_OPEN:
        raise RuntimeError("the document audit session is closed: nothing to flush")
    documents, _PENDING = _PENDING, []
    if not documents:
        return []
    answers = AUDIT.flush()
    hits = [(document, finding) for document in documents for finding in answers[document.row]]
    keys = [(document.path, finding["rule"]) for document, finding in hits]
    for key in keys:
        LAST_TALLY[key] = LAST_TALLY.get(key, 0) + 1
    flags = prose_norm.report_flags(keys, prose_norm.load(BASELINE_PATH))
    out = []
    for (document, finding), reported in zip(hits, flags):
        if reported:
            out.append(_translate(document, finding))
    return out


def _translate(document: _Document, finding: dict) -> gate_report.Finding:
    """引擎发现到门禁条目的折算：统一折入提示级标识，警告通道只报不改；跨度
    按字符下标落回掩蔽全文（与原文档逐位对齐），行号经行起点表折算，证据随
    条目下发，判定的正文不进错误消息。"""
    start, end = finding["start"], finding["end"]
    evidence = document.text[start:end].replace("\n", " ")
    shown = evidence if len(evidence) <= 24 else evidence[:23] + EVIDENCE_TAIL
    return gate_report.Finding(
        rule=RULE_PROSE_DOCUMENT,
        path=document.path,
        line=bisect_right(document.line_starts, start),
        message="document norm (%s) at %s" % (finding["rule"], shown),
        evidence=evidence,
        remedy=DOCUMENT_REMEDY,
        advisory=True,
    )


def _line_starts(text: str) -> tuple[int, ...]:
    """掩蔽全文的行起点表：换行是唯一行界，首行起点恒为零。"""
    starts = [0]
    for position, char in enumerate(text):
        if char == "\n":
            starts.append(position + 1)
    return tuple(starts)
