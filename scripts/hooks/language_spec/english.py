#!/usr/bin/env python3
"""语言规范·英文区适配器：纯英文区域的字符级判定统一经规范引擎命令行审计，
本模块收口审计会话、规则号到门禁判罚标识的映射与提示级基线过滤。区域归属
（哪几行算英文区）与修复指引由调用方按面传入——仓库表面政策留在（Python）
侧，区内判定交引擎：剥净文本整行登记进会话缓存即刻返回，聚合收尾一次性送
规范包的仓库英文区档（repo_en）只审计，判罚入口与引擎缺席或协议破损的失败
关闭口径同中文区适配器。今日判罚面随切换翻转两处（设计 5.9）：弯引号是英
文引语的正确形态，判罚正则把弯引号算汉字文化圈字符的那条随之停用；直引号
与直角引号才是违约形态，随档案只报通道折回门禁标识走软约束候选，改法按引
导判断语境不交机械替换。引擎发现按映射表折回门禁标识，同一行同一通道折叠
为一条（判罚面与现行整行罚一致），表外规则折入提示级标识（PROSE-NORM）经
散文规范基线静默存量、照报新增。判罚以带规则标识的违规条目返回，位置由调
用方按路径与行号传入，标识登记于统一登记表；本模块自身注释同规。"""

from __future__ import annotations

import os
import sys
from contextlib import contextmanager
from dataclasses import dataclass

_HOOKS = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
if _HOOKS not in sys.path:
    sys.path.insert(0, _HOOKS)

import gate_report  # noqa: E402
import prose_norm  # noqa: E402

from language_spec.engine_audit import Audit  # noqa: E402

RULE_PROSE_ENGLISH = "PROSE-ENGLISH"
RULE_PROSE_NORM = "PROSE-NORM"

ENGLISH_REMEDY = "rewrite the whole invariant block in English, keeping symbol references"

NORM_REMEDY = (
    "review the wording against the pack norm named in the message; existing"
    " findings live in scripts/hooks/prose_norm_baseline.toml and only new"
    " ones are reported"
)

QUOTE_REMEDY = (
    "write quotations with curly quotes — judge each pair from context:"  # langspec:allow 消息排版破折号，非判罚事实
    " the opening side takes U+201C and the closing side U+201D; corner"
    " quotes follow the same rule"
)

# 判罚消息与证据截断的排版记号：破折号与省略号是消息行文与证据截断的排版，
# 非判罚事实
ENGLISH_VERDICT = "%s must be pure English (%s) — %s"  # langspec:allow 消息排版破折号，非判罚事实
EVIDENCE_TAIL = "…"  # langspec:allow 截断省略号是证据排版，非判罚事实

# 仓库英文区档：规范包内的档案号，目标英文、正文作用面、只审计
REPO_PROFILE = "repo_en"

# 规则号到门禁判罚标识的映射表（设计 6.3）：英文区档的四类诊断加只报引号
# 两条逐条对应——汉字残留、全角字母数字百分号、中文标点残留、允许表补集与
# 半角圆括号未闭合折（PROSE-ENGLISH），直引号与直角引号折（PROSE-ENGLISH）
# 只报；表外规则统一折入提示级标识
RULE_TO_GATE = {
    "C5-035.mixed.hanzi-residue": RULE_PROSE_ENGLISH,
    "C1-014.character.fullwidth-letter": RULE_PROSE_ENGLISH,
    "C1-015.character.fullwidth-digit": RULE_PROSE_ENGLISH,
    "C1-016.character.fullwidth-percent": RULE_PROSE_ENGLISH,
    "C5-036.mixed.cn-punct-halfwidth": RULE_PROSE_ENGLISH,
    "CUS-001.custom.allow-complement": RULE_PROSE_ENGLISH,
    "CUS-010.custom.paren-unclosed-halfwidth": RULE_PROSE_ENGLISH,
    "C2-022.punctuation.quote-straight": RULE_PROSE_ENGLISH,
    "C2-060.punctuation.corner-quote": RULE_PROSE_ENGLISH,
}

# 档案只报通道的两条引号规则：软约束候选走警告通道，其余映射规则照旧硬判罚
ADVISED_RULES = frozenset({"C2-022.punctuation.quote-straight", "C2-060.punctuation.corner-quote"})

AUDIT = Audit(REPO_PROFILE, "en")


@dataclass(frozen=True)
class _Request:
    """一条待审请求：判罚落点（路径、行号与表述标签）、面修复指引、剥净
    文本与行身份——同文共享行身份，发现按行身份回配。"""

    path: str
    line: int
    label: str
    remedy: str
    text: str
    row: str


_SESSION_OPEN = False
_PENDING: list[_Request] = []


@contextmanager
def engine_session():
    """审计会话的开关：判罚入口登记请求、聚合收尾一次解析，两相之间由本
    上下文守界——未开即登记或未闭即解析都当场报错；会话不嵌套，逐门禁各开
    各的，缓存随退出清空。"""
    global _SESSION_OPEN, _PENDING
    if _SESSION_OPEN:
        raise RuntimeError("an engine audit session is already open")
    _SESSION_OPEN = True
    _PENDING = []
    AUDIT.reset()
    try:
        yield
    finally:
        _SESSION_OPEN = False
        _PENDING = []
        AUDIT.reset()


def english_zone_problems(
    path: str, line: int, text: str, label: str, remedy: str = ENGLISH_REMEDY
) -> list[gate_report.Finding]:
    """纯英文区判罚：剥净文本整行登记进会话，引擎发现由收尾解析统一回填；
    掩蔽后无可判文字的表述不进审计面。"""
    if not _SESSION_OPEN:
        raise RuntimeError("the engine audit session is closed: open engine_session first")
    if not text.strip():
        return []
    _PENDING.append(
        _Request(
            path=path,
            line=line,
            label=label,
            remedy=remedy,
            text=text,
            row=AUDIT.row_of(text),
        )
    )
    return []


def flush_pending() -> list[gate_report.Finding]:
    """会话收尾的整批解析：登记文本一批送仓库英文区档，引擎发现按映射表折
    回门禁标识并按请求落回判罚位置；只报引号走警告通道，提示级发现经散文规
    范基线静默存量、照报新增。"""
    if not _SESSION_OPEN:
        raise RuntimeError("the engine audit session is closed: nothing to flush")
    global _PENDING
    requests, _PENDING = _PENDING, []
    if not requests:
        return []
    answers = AUDIT.flush()
    hits = [(request, finding) for request in requests for finding in answers[request.row]]
    prose_norm.record_tally(_norm_keys(hits))
    return _translate(hits)


def _norm_keys(hits: list[tuple[_Request, dict]]) -> list[tuple[str, str]]:
    return [
        (request.path, finding["rule"])
        for request, finding in hits
        if RULE_TO_GATE.get(finding["rule"], RULE_PROSE_NORM) == RULE_PROSE_NORM
    ]


def _translate(hits: list[tuple[_Request, dict]]) -> list[gate_report.Finding]:
    """引擎发现到门禁条目的折算：映射表定标识与通道，只报引号与提示级发现
    走警告通道，提示级按基线静默存量；同一行同一通道折叠为一条，发现跨度
    按字符下标落回剥净文本（与原行逐位对齐），证据随条目下发，判定的正文
    不进错误消息。"""
    flags = prose_norm.report_flags(_norm_keys(hits), prose_norm.load())
    out = []
    norm_index = 0
    seen: set[tuple[int, bool]] = set()
    for request, finding in hits:
        rule = finding["rule"]
        gate_id = RULE_TO_GATE.get(rule, RULE_PROSE_NORM)
        advisory = gate_id == RULE_PROSE_NORM or rule in ADVISED_RULES
        if gate_id == RULE_PROSE_NORM:
            reported = flags[norm_index]
            norm_index += 1
            if not reported:
                continue
        bucket = (id(request), advisory)
        if bucket in seen:
            continue
        seen.add(bucket)
        start, end = finding["start"], finding["end"]
        evidence = request.text[start:end].replace("\n", " ")
        shown = evidence if len(evidence) <= 24 else evidence[:23] + EVIDENCE_TAIL
        out.append(
            gate_report.Finding(
                rule=gate_id,
                path=request.path,
                line=request.line,
                message=_message(gate_id, advisory, request.label, shown, request.remedy),
                evidence=evidence,
                remedy=_remedy(rule, request.remedy),
                advisory=advisory,
            )
        )
    return out


def _message(gate_id: str, advisory: bool, label: str, shown: str, remedy: str) -> str:
    if gate_id == RULE_PROSE_NORM:
        return "%s prose norm at %s" % (label, shown)
    if advisory:
        return "%s straight or corner quotes are violation marks (%s)" % (label, shown)
    return ENGLISH_VERDICT % (label, shown, remedy)


def _remedy(rule: str, remedy: str) -> str:
    if rule in ADVISED_RULES:
        return QUOTE_REMEDY
    if RULE_TO_GATE.get(rule) is None:
        return NORM_REMEDY
    return remedy
