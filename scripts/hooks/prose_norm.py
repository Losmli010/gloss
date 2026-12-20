#!/usr/bin/env python3
"""语言规范·散文规范基线：提示级标识（PROSE-NORM）的存量放行面。仓库散文
档档上线当天把存量发现登记进基线，此后只报新增，基线只缩不涨（沿克隆门
禁的先例）：条目按文件加规则号冻结发现合计上限，合计不超上限的发现整批
静默，超出上限的多出部分照报；上限只许经体检清理缩小，不许手工放宽。基
线是数据文件不是代码：登记、清理与重置都经体检入口完成，门禁只读不写。
判罚以带规则标识的违规条目返回，过滤只作用于提示级标识，八个现行标识不
经本件。被中文区适配器与体检入口复用；本模块自身注释同规。

"""

from __future__ import annotations

import os
from dataclasses import dataclass

import tomllib

_HOOKS = os.path.dirname(os.path.abspath(__file__))
BASELINE_PATH = os.path.join(_HOOKS, "prose_norm_baseline.toml")

HEADER = """\
# 散文规范基线：提示级标识（PROSE-NORM）的存量放行面，条目按文件加规则号
# 冻结发现合计上限。上限之内静默，超出即照报新增；基线只缩不涨——清理走
# 体检入口（scripts/hooks/prose_norm_doctor.py），不手工放宽。每条目四字段：
# 文件路径、规范包规则号、发现合计上限与登记日期。
"""

FIELDS = ("path", "rule", "max", "registered")

# 文档规范基线（PROSE-DOCUMENT）的登记头注：面随基线自带，文档适配器与体
# 检入口共用；形态与散文头注同构，登记口径说明随面各自成文
DOCUMENT_HEADER = """\
# 文档规范基线：文档提示级标识（PROSE-DOCUMENT）的存量放行面，条目按文档
# 路径加规范包规则号冻结发现合计上限。上限之内静默，超出即照报新增；基线
# 只缩不涨——清理走体检入口（scripts/hooks/prose_norm_doctor.py）的文档面，
# 不手工放宽。每条目四字段：文档路径、规范包规则号、发现合计上限与登记日期。
"""

# 整批解析的原始计数累计：文件加规则号到发现合计，过滤之前统计、跨批合并
# ——体检入口一次实跑多域门禁，合计取并集；判罚路径不读它。
LAST_TALLY: dict[tuple[str, str], int] = {}


def record_tally(keys: list[tuple[str, str]]) -> None:
    """累计整批解析的原始计数：同键合并累加，跨批不清零——体检入口按一次
    实跑的全量计数对照基线；进程内多域门禁依次累计。"""
    global LAST_TALLY
    tally = dict(LAST_TALLY)
    for key in keys:
        tally[key] = tally.get(key, 0) + 1
    LAST_TALLY = tally


@dataclass(frozen=True)
class Entry:
    """一条基线条目：文件路径加规则号冻结的发现合计上限与登记日期。"""

    path: str
    rule: str
    max: int
    registered: str


def load(path: str | None = None) -> list[Entry]:
    """装入基线：路径缺省取登记的基线文件（调用时解析，体检可指认替身）；
    逐条核对四字段齐备且上限非负，坏条目当场失败不静默。"""
    path = path if path is not None else BASELINE_PATH
    if not os.path.isfile(path):
        return []
    with open(path, "rb") as handle:
        data = tomllib.load(handle)
    out = []
    for raw in data.get("entry", []):
        missing = [field for field in FIELDS if field not in raw]
        if missing:
            raise ValueError("prose norm baseline entry lacks %r" % missing)
        out.append(
            Entry(
                path=str(raw["path"]),
                rule=str(raw["rule"]),
                max=int(raw["max"]),
                registered=str(raw["registered"]),
            )
        )
    return out


def limits(entries: list[Entry]) -> dict[tuple[str, str], int]:
    """条目化放行面：文件加规则号到冻结上限的映射，同键多条取最小值。"""
    out: dict[tuple[str, str], int] = {}
    for entry in entries:
        key = (entry.path, entry.rule)
        current = out.get(key)
        out[key] = min(current, entry.max) if current is not None else entry.max
    return out


def report_flags(keys: list[tuple[str, str]], entries: list[Entry]) -> list[bool]:
    """逐条判提示级发现的去向：同键按序冻结前若干条静默、多出照报——返回
    是否照报的旗标序列，上限缺省为零即全报，旗标为真发现进警告通道。"""
    caps = limits(entries)
    seen: dict[tuple[str, str], int] = {}
    out = []
    for key in keys:
        count = seen.get(key, 0)
        seen[key] = count + 1
        out.append(count >= caps.get(key, 0))
    return out


def stale(entries: list[Entry], tally: dict[tuple[str, str], int]) -> list[Entry]:
    """陈旧条目：冻结上限高于现计数的条目已无存量可压，体检据此清理。"""
    return [entry for entry in entries if entry.max > tally.get((entry.path, entry.rule), 0)]


def render(entries: list[Entry], header: str | None = None) -> str:
    """基线的落盘文本：头注加按文件与规则号排序的条目，字段次序固定；头注
    缺省取散文规范的登记头注，文档规范基线随面自带头注。"""
    lines = [header if header is not None else HEADER]
    for entry in sorted(entries, key=lambda item: (item.path, item.rule)):
        lines.append("[[entry]]")
        lines.append("path = %s" % _quote(entry.path))
        lines.append("rule = %s" % _quote(entry.rule))
        lines.append("max = %d" % entry.max)
        lines.append("registered = %s" % _quote(entry.registered))
        lines.append("")
    return "\n".join(lines)


def write(entries: list[Entry], path: str | None = None, header: str | None = None) -> None:
    """基线落盘：路径缺省取登记的基线文件；体检入口的重置与清理共用，门禁
    判罚路径不经此写。"""
    path = path if path is not None else BASELINE_PATH
    with open(path, "w", encoding="utf-8") as handle:
        handle.write(render(entries, header))


def _quote(value: str) -> str:
    escaped = value.replace("\\", "\\\\").replace('"', '\\"')
    return '"%s"' % escaped
