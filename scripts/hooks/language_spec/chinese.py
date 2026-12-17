#!/usr/bin/env python3
"""语言规范·中文区适配器：中文表述的字符级判定统一经规范引擎命令行审计，
本模块收口审计会话、规则号到门禁判罚标识的映射与提示级基线过滤。表面政
策留在（Python）侧——分区判定的注记括号字符事实、中文主体行的文字系统识
别面、工具指令段与可运行命令段的豁免判别——表面剥离（注释语法、围栏、链
接与模板占位符的等长掩蔽）与三刀短路（反引号、章节引用、语言刀）住代码引
用与分诊两件，本模块只承接过刀之后的中文区主体判定：剥净文本整行送规范
包的仓库散文档档（repo_zh）只审计，引擎发现按映射表折回门禁标识，今日
八个判罚标识逐条照旧，表外规则统一折入提示级标识（PROSE-NORM），存量发
现经散文规范基线静默、只报新增。会话两相：判罚入口把待审文本登记进会话
缓存即刻返回，入口聚合处在收尾一次性解析整批（一个门禁一次引擎进程，逐
行进逐行出按身份回配）；会话未开即登记、会话未闭即解析都当场报错，引擎
缺席或协议破损按失败关闭处置。字符事实仍单源于核心库内嵌的语言规范数据
目录（crates/gloss-core/langspec/）的判定数据与简繁对串两文件，文件缺席
或损坏当场失败；本模块自身注释同规。

"""

from __future__ import annotations

import os
import re
import sys
from contextlib import contextmanager
from dataclasses import dataclass
from pathlib import Path

import tomllib

_HOOKS = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
if _HOOKS not in sys.path:
    sys.path.insert(0, _HOOKS)

import gate_report  # noqa: E402
import plumb_engine  # noqa: E402
import prose_norm  # noqa: E402

RULE_PROSE_FOREIGN = "PROSE-FOREIGN"
RULE_PROSE_GLOSS_MIXED = "PROSE-GLOSS-MIXED"
RULE_PROSE_GLOSS_UNPAIRED = "PROSE-GLOSS-UNPAIRED"
RULE_PROSE_GLOSS_UNANCHORED = "PROSE-GLOSS-UNANCHORED"
RULE_PROSE_PANGU = "PROSE-PANGU"
RULE_PROSE_TRADITIONAL = "PROSE-TRADITIONAL"
RULE_PROSE_ANCHOR = "PROSE-ANCHOR"
RULE_PROSE_NORM = "PROSE-NORM"

FOREIGN_REMEDY = (
    "translate foreign terms into Chinese first, with the annotation bracket"
    " holding only the foreign original tight to the translated name; write"
    " machine symbols in inline code on prose surfaces and annotate them with"
    " a translated-name bracket on comment surfaces (backticks are penalized"
    " there); common terms may apply for registered bare use; give each"
    " punctuation mark its proper form (fullwidth, halfwidth math, or the"
    " corpus-equivalent mark); reattach detached symbols to their digits"
)
GLOSS_MIXED_REMEDY = (
    "hold the foreign term alone in the bracket; move the Chinese wording back into the body"
)
GLOSS_UNPAIRED_REMEDY = "complete the paired annotation bracket"
GLOSS_UNANCHORED_REMEDY = (
    "translate the term into Chinese first and hold the foreign original tight"
    " to the translated name, or drop the bracket and use the registered bare"
    " form with spaces around it"
)
PANGU_REMEDY = "keep one halfwidth space between Chinese and digits or registered bare terms"
TRADITIONAL_REMEDY = "rewrite traditional-only glyphs in simplified Chinese"
ANCHOR_REMEDY = (
    "brackets anchor a Chinese term and are not sentence parts — write the"
    " prose so it stands with the bracket removed"
)
NORM_REMEDY = (
    "review the wording against the pack norm named in the message; existing"
    " findings live in scripts/hooks/prose_norm_baseline.toml and only new"
    " ones are reported"
)

# 仓库散文档档：规范包内的档案号，目标中文、正文作用面、只审计
REPO_PROFILE = "repo_zh"

# 规则号到门禁判罚标识的映射表（设计 6.3）：表里是标识不是字符事实——今日
# 八个标识的引擎侧来源逐条对应；仓库档的字符材质判罚由补集变体统一承接
# （档案停用材质族，条目缘由见档案），表外规则统一折入提示级标识。
RULE_TO_GATE = {
    "C5-034.mixed.bare-latin-annotate": RULE_PROSE_FOREIGN,
    "CUS-015.custom.allow-complement-repo": RULE_PROSE_FOREIGN,
    "CUS-014.custom.lone-letter": RULE_PROSE_FOREIGN,
    "CUS-005.custom.container-mixing": RULE_PROSE_GLOSS_MIXED,
    "C2-029.punctuation.bracket-unclosed": RULE_PROSE_GLOSS_UNPAIRED,
    "CUS-006.custom.gloss-anchor": RULE_PROSE_GLOSS_UNANCHORED,
    "CUS-013.custom.pangu-registered": RULE_PROSE_PANGU,
    "C1-026.character.traditional-chars": RULE_PROSE_TRADITIONAL,
    "CUS-007.custom.gloss-coherence": RULE_PROSE_ANCHOR,
}

# 字符事实单源：生产侧判定器自同一数据文件编译期嵌入，两侧注释互指；装入
# 失败当场失败不静默降级——数据面移位必须显式修路径，不许门禁带病运行。
_SPEC_PATH = (
    Path(__file__).resolve().parents[3] / "crates" / "gloss-core" / "langspec" / "zh_en.toml"
)


def _load_spec() -> dict:
    with open(_SPEC_PATH, "rb") as handle:
        return tomllib.load(handle)


_SPEC = _load_spec()


def _ranges(text: str, name: str) -> tuple[tuple[int, int], ...]:
    pairs = []
    for token in text.split():
        start, end = token.split("-")
        lo, hi = int(start, 16), int(end, 16)
        if lo > hi:
            raise ValueError(f"{name}: range {token!r} is reversed")
        pairs.append((lo, hi))
    return tuple(pairs)


def _ranges_class(ranges: tuple[tuple[int, int], ...]) -> str:
    return "".join("\\U%08x-\\U%08x" % pair for pair in ranges)


_HAN_RANGES = _ranges(_SPEC["ranges"]["han"], "ranges.han")

CJK = re.compile("[" + _ranges_class(_HAN_RANGES) + "]")
# 汉字区段自数据源派生（三段口径）；中文标点与全角形式是宽度启发面——英
# 文区与行内代码出现即非纯英文。组合逻辑住代码，字符事实住数据源
CJKWISE = re.compile(
    "[" + _ranges_class(_HAN_RANGES) + "\u3000-\u303f\uff00-\uffef\u2018\u2019\u201c\u201d]"
)

_GLOSS_OPEN, _GLOSS_CLOSE = _SPEC["shared"]["brackets"]["zh"]

# 工具指令段整段豁免：解释器声明，以及格式化与静态检查指令及其外文参数。
DIRECTIVE_SEG = re.compile(
    r"^[!—–\-\s]*#!"
    r"|^[\s—–\-]*(?:noqa|fmt|ruff|isort|pylint|type|shellcheck|yamllint"
    r"|actionlint|prettier|markdownlint)\b(?:[:\s][A-Za-z0-9_+=,.\s\-]*)?$"
)
# 可直接运行的命令段整段豁免：解释器或仓库工具名开头、全外文参数的段——
# 脚本用法行写可复制的命令本体，混入中文即失去可复制性，故整段放行；参数
# 区须含命令形态的结构性记号（双横旗标、路径分隔、占位与选项括号、选项冒
# 号），句点之类的散文标点不算，以工具词开头的英文散文句不豁免。已知残余
# 面：段中含路径分隔等记号的英文散文句仍会豁免，取舍见记录文件。
COMMAND_SEG = re.compile(
    r"^(?:python3(?:\.\d+)?|python|cargo|just|git|rg|bash|sh|make|curl)"
    r"(?:[ \t]+[-A-Za-z0-9_+=,./:@%<>[\]*?|]+)+$"
)
COMMAND_ARG_HINT = re.compile(r"--|/|<|\[|:")


def is_command_seg(seg: str) -> bool:
    """段是否为可直接运行的命令：命令形态全配，且参数区带结构性字符。"""
    return COMMAND_SEG.match(seg) is not None and COMMAND_ARG_HINT.search(seg) is not None


# 表述按中文标点与破折号省略号家族切段：切分正则由数据源的标点集与家族面
# 构造，换行是机械边界——切分只是判定粒度，多切无害，两面都在白名单内，协
# 同由派生保证；家族面入切分是指令段豁免的既有粒度前提（破折号尾随的中文
# 补注自成段）。带捕获组的切分供逐段定位，分隔符留在正文里坐标不位移。
SEGMENT_SPLIT = re.compile(
    "[" + re.escape(_SPEC["zh"]["punct"] + _SPEC["shared"]["dash_ellipsis"]) + r"\n]+"
)
SEGMENT_SPLIT_PARTS = re.compile(
    "(" + "[" + re.escape(_SPEC["zh"]["punct"] + _SPEC["shared"]["dash_ellipsis"]) + r"\n]+)"
)
SEGMENT_TRIM = " \t\n─*-"


def policy_masked(body: str) -> str:
    """仓库表面策略的等长掩蔽：切分只是判定粒度，逐段核对——空段、工具指
    令段与可运行命令段整段掩蔽，段缘修剪字符掩蔽；分隔符与换行原样保留，
    掩蔽后文本与原行逐位对齐，判罚位置直接落回原行。"""
    out = list(body)
    pos = 0
    for part in SEGMENT_SPLIT_PARTS.split(body):
        width = len(part)
        if not SEGMENT_SPLIT.fullmatch(part):
            stripped = part.strip(SEGMENT_TRIM)
            if not stripped or DIRECTIVE_SEG.match(stripped) or is_command_seg(stripped):
                _blank(out, pos, pos + width)
            else:
                lead = len(part) - len(part.lstrip(SEGMENT_TRIM))
                tail = len(part) - len(part.rstrip(SEGMENT_TRIM))
                _blank(out, pos, pos + lead)
                _blank(out, pos + width - tail, pos + width)
        pos += width
    return "".join(out)


def _blank(out: list[str], start: int, end: int) -> None:
    for index in range(start, end):
        if out[index] != "\n":
            out[index] = " "


def mask_nested_glosses(body: str) -> str:
    """嵌套注记括注的等长掩蔽：仓库口径注记括号许嵌套、各层自成一注记且内
    层免正文白名单检查；引擎的结构层只认外层不含汉字的括注对，汉字外层的
    内层括注不划区。这里把全部嵌套括注对（括号连同内容）掩蔽——顶层括注保
    留给引擎的容器规则（混语、锚点、连贯），内层的单语判定与正文判罚按现
    行口径放行；掩蔽逐位对齐，判罚位置落回原行。"""
    out = list(body)
    stack: list[int] = []
    for index, ch in enumerate(body):
        if ch == _GLOSS_OPEN:
            stack.append(index)
        elif ch == _GLOSS_CLOSE and stack:
            open_at = stack.pop()
            if stack:
                _blank(out, open_at, index + 1)
    return "".join(out)


@dataclass(frozen=True)
class _Request:
    """一条待审请求：判罚落点（路径、行号与表述标签）、剥净文本与段界——
    段界是非分隔符段的字符区间清单，判罚折叠按段对齐现行判定的粒度。"""

    path: str
    line: int
    label: str
    text: str
    segments: tuple[tuple[int, int], ...]


def _segment_ranges(masked: str) -> tuple[tuple[int, int], ...]:
    """掩蔽文本的段界：切分正则的非分隔符段在原坐标下的区间清单，保序。"""
    out = []
    pos = 0
    for part in SEGMENT_SPLIT_PARTS.split(masked):
        width = len(part)
        if not SEGMENT_SPLIT.fullmatch(part) and part.strip():
            out.append((pos, pos + width))
        pos += width
    return tuple(out)


def _segment_at(ranges: tuple[tuple[int, int], ...], at: int) -> int:
    """跨度起点落在第几段：分隔符上的跨度归其前一段，段界之前归首段。"""
    index = 0
    for position, (start, _end) in enumerate(ranges):
        if start <= at:
            index = position
        else:
            break
    return index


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
    try:
        yield
    finally:
        _SESSION_OPEN = False
        _PENDING = []


def body_problems(path: str, line: int, body: str, label: str) -> list[gate_report.Finding]:
    """中文区主体的字符级判定：表面策略掩蔽后整行登记进会话，引擎发现由收
    尾解析统一回填；掩蔽后无可判文字的表述不进审计面。"""
    if not _SESSION_OPEN:
        raise RuntimeError("the engine audit session is closed: open engine_session first")
    if not body.strip():
        return []
    text = mask_nested_glosses(policy_masked(body))
    if not CJK.search(text):
        return []
    _PENDING.append(
        _Request(path=path, line=line, label=label, text=text, segments=_segment_ranges(text))
    )
    return []


def flush_pending() -> list[gate_report.Finding]:
    """会话收尾的整批解析：登记文本去重后一批送仓库散文档档，引擎发现按映
    射表折回门禁标识并按请求落回判罚位置；提示级发现经散文规范基线静默存
    量、照报新增。引擎缺席或协议破损按失败关闭处置。"""
    if not _SESSION_OPEN:
        raise RuntimeError("the engine audit session is closed: nothing to flush")
    global _PENDING
    requests, _PENDING = _PENDING, []
    if not requests:
        return []
    rows: list[dict] = []
    row_of_text: dict[str, str] = {}
    for request in requests:
        if request.text not in row_of_text:
            row_id = "row-%d" % len(rows)
            row_of_text[request.text] = row_id
            rows.append({"id": row_id, "text": request.text, "opaque": [], "target": "zh"})
    try:
        binary = plumb_engine.resolve_binary()
        answers = plumb_engine.check(binary, REPO_PROFILE, rows)
    except plumb_engine.EngineUnavailable as exc:
        gate_report.fail(
            gate_report.infra_failure("the prose engine audit cannot run", evidence=str(exc))
        )
        sys.exit(gate_report.EXIT_INFRA)
    hits = [
        (request, finding) for request in requests for finding in answers[row_of_text[request.text]]
    ]
    prose_norm.record_tally(
        [
            (request.path, finding["rule"])
            for request, finding in hits
            if RULE_TO_GATE.get(finding["rule"], RULE_PROSE_NORM) == RULE_PROSE_NORM
        ]
    )
    return _translate(hits)


def _translate(hits: list[tuple[_Request, dict]]) -> list[gate_report.Finding]:
    """引擎发现到门禁条目的折算：映射表定标识与通道，提示级发现按基线静默
    存量；发现跨度按字符下标落回剥净文本（与原行逐位对齐），证据随条目下
    发，判定的正文不进错误消息。"""
    norm_keys = [
        (request.path, finding["rule"])
        for request, finding in hits
        if RULE_TO_GATE.get(finding["rule"], RULE_PROSE_NORM) == RULE_PROSE_NORM
    ]
    flags = prose_norm.report_flags(norm_keys, prose_norm.load())
    out = []
    norm_index = 0
    seen: set[tuple[int, int, str]] = set()
    for request, finding in hits:
        gate_id = RULE_TO_GATE.get(finding["rule"], RULE_PROSE_NORM)
        advisory = gate_id in (RULE_PROSE_ANCHOR, RULE_PROSE_NORM)
        if gate_id == RULE_PROSE_NORM:
            reported = flags[norm_index]
            norm_index += 1
            if not reported:
                continue
        start, end = finding["start"], finding["end"]
        bucket = (id(request), _segment_at(request.segments, start), gate_id)
        if bucket in seen:
            continue
        seen.add(bucket)
        evidence = request.text[start:end].replace("\n", " ")
        shown = evidence if len(evidence) <= 24 else evidence[:23] + "…"
        out.append(
            gate_report.Finding(
                rule=gate_id,
                path=request.path,
                line=request.line,
                message=_message(gate_id, request.label, finding["rule"], shown),
                evidence=evidence,
                remedy=_remedy(gate_id, finding["rule"]),
                advisory=advisory,
            )
        )
    return out


def _message(gate_id: str, label: str, rule: str, shown: str) -> str:
    if gate_id == RULE_PROSE_FOREIGN:
        return "%s body holds characters outside the derived whitelist (%s)" % (label, shown)
    if gate_id == RULE_PROSE_GLOSS_MIXED:
        return (
            "%s annotation bracket mixes foreign and Chinese runs"
            " — brackets hold a single language" % label
        )
    if gate_id == RULE_PROSE_GLOSS_UNPAIRED:
        return (
            "%s annotation brackets are unpaired — brackets must wrap annotations"
            " in matched pairs; unclosed bracket content stays in the prose and is"
            " checked as body" % label
        )
    if gate_id == RULE_PROSE_GLOSS_UNANCHORED:
        return (
            "%s annotation bracket is not anchored to a translated Chinese name (%s)"
            " — brackets hold a foreign original tight to a translated name,"
            " not sentence parts" % (label, shown)
        )
    if gate_id == RULE_PROSE_PANGU:
        return "%s body joins Chinese with digits or registered terms without a space (%s)" % (
            label,
            shown,
        )
    if gate_id == RULE_PROSE_TRADITIONAL:
        return "%s body contains traditional-only glyphs (%s) — write simplified Chinese" % (
            label,
            shown,
        )
    if gate_id == RULE_PROSE_ANCHOR:
        return (
            "%s annotation bracket reads like a phrase rather than a term"
            " gloss (%s) — brackets anchor a Chinese term, not sentence parts"
            % (
                label,
                shown,
            )
        )
    return "%s prose norm (%s) at %s" % (label, rule, shown)


def _remedy(gate_id: str, rule: str) -> str:
    if gate_id == RULE_PROSE_FOREIGN:
        return FOREIGN_REMEDY
    if gate_id == RULE_PROSE_GLOSS_MIXED:
        return GLOSS_MIXED_REMEDY
    if gate_id == RULE_PROSE_GLOSS_UNPAIRED:
        return GLOSS_UNPAIRED_REMEDY
    if gate_id == RULE_PROSE_GLOSS_UNANCHORED:
        return GLOSS_UNANCHORED_REMEDY
    if gate_id == RULE_PROSE_PANGU:
        return PANGU_REMEDY
    if gate_id == RULE_PROSE_TRADITIONAL:
        return TRADITIONAL_REMEDY
    if gate_id == RULE_PROSE_ANCHOR:
        return ANCHOR_REMEDY
    return NORM_REMEDY
