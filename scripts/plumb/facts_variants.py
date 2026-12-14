#!/usr/bin/env python3
"""异形词事实表的复算配方：对着在册整理表的文本工作件重算入库表，与规范
包的异形词事实表逐字节比对，不一致即红。

重算三步，判据与表元数据同源：其一，从文本工作件解析正编全部组——“破折号
前为选取的推荐词形”，变体词形以顿号分隔；其二，套用排除规则——治理与带注
号不收的 11 个变体、组合环裁剪的 14 个变体按表元数据的清单排除，变体含扩展
区生僻字（统一汉字区之外的码点）的机械排除；其三，按键码位升序折成规范字节
串与入库数据比对。原件在本地缓存缺席或摘要值与登记表不符即带取回指引失败，
不猜、不下载。

用法：命令行直跑本脚本；文本工作件、入库表与登记表路径以旗标传入，缺省取
在册位置。退出码按全仓约定：零为一致，一为不一致，二为用法错，三为无法完成
判定（原件缺席、摘要不符或表缺席）。
"""

from __future__ import annotations

import argparse
import hashlib
import os
import re
import sys

import tomllib

PLUMB = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.abspath(os.path.join(PLUMB, "..", ".."))
DEFAULT_TABLE = os.path.join(REPO_ROOT, "crates", "gloss-plumb", "pack", "facts", "heteronyms.toml")
DEFAULT_REGISTRY = os.path.join(
    REPO_ROOT, "crates", "gloss-plumb", "pack", "standards", "registry.toml"
)
DEFAULT_PDF = os.path.join(
    REPO_ROOT, "target", "plumb", "standards", "gf1001text", "gf1001-2001-xmu.pdf"
)
FETCH_HINT = (
    "文本工作件缺席或摘要不符：python3 scripts/plumb/fetch_standards.py 补齐缓存，"
    "或按 docs/tests/bdd.md 的人工取回步骤放件后复跑"
)

TEXT_ENTRY_KEY = "gf1001text"
# 正文锚点用首个词条：表名在前言与说明里也出现，不能当表起点；首个词条
# （按捺—按纳）在全文唯一，注释段是其后的唯一终止界。
FIRST_ENTRY = "按捺—按纳"
COMMENT_MARKER = "【注释】"
UNIFIED_MAX = 0x9FFF
ENTRY = re.compile(
    r"([\u3400-\u9FFF\U00020000-\U0002A6DF]+(?:、[\u3400-\u9FFF\U00020000-\U0002A6DF]+)*)"
    r"\s*—\s*"
    r"([\u3400-\u9FFF\U00020000-\U0002A6DF、]+)"
)

# 治理与带注号不收的变体（表元数据的明确不收段在册）：标识在技术语境另有所
# 指、沈为姓氏、份子限集团成员义、颤栗涉读音分工、账帐分工见原文注释、磁器
# 口地名含磁器、联绵字不可改写、低徊涉审音纠缠、雕敝雕弊归字形层辖区、豫备
# 为名家用字。
GOVERNED = frozenset(
    ["标识", "沈思", "份子", "颤栗", "帐本", "磁器", "联绵", "低徊", "雕敝", "雕弊", "豫备"]
)
# 组合环裁剪的变体（表元数据在册）：跨词边界组合串互相成环，保留高频修复侧。
CYCLE_PRUNES = frozenset(
    [
        "关连",
        "勾联",
        "绵联",
        "牵联",
        "股分",
        "澄彻",
        "清彻",
        "复辙",
        "预会",
        "预闻",
        "内哄",
        "像貌",
        "赢余",
        "晖映",
    ]
)

EXIT_MATCH = 0
EXIT_MISMATCH = 1
EXIT_USAGE = 2
EXIT_UNAVAILABLE = 3


class TableUnavailable(RuntimeError):
    """原件或表不可用的统一出口：消息只带路径与缘由。"""


def parse_groups(text: str) -> dict[str, str]:
    """从表文解析全部组：推荐词形在前，变体词形以顿号分隔，同变体同向。"""
    start = text.find(FIRST_ENTRY)
    if start < 0:
        raise TableUnavailable("表文里找不到整理表的首个词条")
    end = text.find(COMMENT_MARKER, start)
    body = text[start : end if end >= 0 else len(text)]
    groups: dict[str, str] = {}
    for line in body.splitlines():
        for recommended, variants in ENTRY.findall(line):
            for variant in variants.split("、"):
                previous = groups.get(variant)
                if previous is not None and previous != recommended:
                    raise TableUnavailable(
                        f"变体 {variant!r} 指向两个推荐词形：{previous!r} 与 {recommended!r}"
                    )
                groups[variant] = recommended
    if not groups:
        raise TableUnavailable("表文里解析不出任何组")
    return groups


def recompute(text: str) -> dict[str, str]:
    """解析加排除规则：治理与环裁剪按清单，扩展区生僻字机械排除。"""
    groups = parse_groups(text)
    return {
        variant: recommended
        for variant, recommended in groups.items()
        if variant not in GOVERNED
        and variant not in CYCLE_PRUNES
        and all(ord(ch) <= UNIFIED_MAX for ch in variant)
    }


def canonical(mapping: dict[str, str]) -> bytes:
    """映射折成规范字节串：按键码位升序，键、制表符、值、换行。"""
    lines = [
        f"{key}\t{mapping[key]}\n" for key in sorted(mapping, key=lambda ch: [ord(c) for c in ch])
    ]
    return "".join(lines).encode("utf-8")


def extract_text(pdf_path: str) -> str:
    """从文本工作件抽全文：抽取库只读路径参数，不执行任何内容。"""
    try:
        import pypdf
    except ImportError as exc:
        raise TableUnavailable(f"抽取库不可用：{exc}") from None
    try:
        reader = pypdf.PdfReader(pdf_path)
        return "\n".join(page.extract_text() or "" for page in reader.pages)
    except FileNotFoundError:
        raise TableUnavailable(f"文本工作件缺席：{pdf_path}") from None
    except Exception as exc:  # noqa: BLE001 — 抽取库的解析异常统一折成不可用
        raise TableUnavailable(f"文本工作件读不出：{pdf_path}（{exc}）") from None


def registry_digest(path: str) -> str:
    try:
        with open(path, "rb") as handle:
            registry = tomllib.load(handle)
    except FileNotFoundError:
        raise TableUnavailable(f"登记表缺席：{path}") from None
    except tomllib.TOMLDecodeError as exc:
        raise TableUnavailable(f"登记表解析失败：{path}（{exc}）") from None
    for entry in registry.get("standards") or []:
        if entry.get("key") == TEXT_ENTRY_KEY:
            return str(entry.get("sha256", ""))
    raise TableUnavailable(f"登记表缺 {TEXT_ENTRY_KEY} 条目：{path}")


def load_shipped(path: str) -> dict[str, str]:
    try:
        with open(path, "rb") as handle:
            data = tomllib.load(handle)
    except FileNotFoundError:
        raise TableUnavailable(f"事实表缺席：{path}") from None
    except tomllib.TOMLDecodeError as exc:
        raise TableUnavailable(f"事实表解析失败：{path}（{exc}）") from None
    mapping = data.get("mappings")
    if not isinstance(mapping, dict) or not mapping:
        raise TableUnavailable(f"事实表没有映射段：{path}")
    return {str(key): str(value) for key, value in mapping.items()}


def main() -> int:
    parser = argparse.ArgumentParser(description="异形词事实表复算")
    parser.add_argument("--pdf", default=DEFAULT_PDF, help="文本工作件路径")
    parser.add_argument("--table", default=DEFAULT_TABLE, help="入库事实表路径")
    parser.add_argument("--registry", default=DEFAULT_REGISTRY, help="标准登记表路径")
    args = parser.parse_args()
    try:
        digest = registry_digest(args.registry)
        if not os.path.exists(args.pdf):
            print(f"文本工作件缺席：{args.pdf}\n{FETCH_HINT}", file=sys.stderr)
            return EXIT_UNAVAILABLE
        with open(args.pdf, "rb") as handle:
            actual = hashlib.sha256(handle.read()).hexdigest()
        if actual != digest:
            print(
                f"文本工作件摘要不符：登记 {digest}，在场 {actual}；"
                "认件只凭摘要，不猜\n" + FETCH_HINT,
                file=sys.stderr,
            )
            return EXIT_UNAVAILABLE
        shipped = load_shipped(args.table)
        recomputed = recompute(extract_text(args.pdf))
    except TableUnavailable as exc:
        print(exc, file=sys.stderr)
        return EXIT_UNAVAILABLE
    if recomputed != shipped:
        extra = sorted(set(recomputed) - set(shipped))
        absent = sorted(set(shipped) - set(recomputed))
        changed = sorted(
            key for key in set(recomputed) & set(shipped) if recomputed[key] != shipped[key]
        )
        print(
            "复算与入库表不一致："
            f"重算 {len(recomputed)} 条，入库 {len(shipped)} 条；"
            f"重算多出 {extra[:8]}，入库多出 {absent[:8]}，映射相异 {changed[:8]}",
            file=sys.stderr,
        )
        return EXIT_MISMATCH
    if canonical(recomputed) != canonical(shipped):
        print(
            "复算与入库表的映射集合一致但规范字节串不一致（排序或成员有异）",
            file=sys.stderr,
        )
        return EXIT_MISMATCH
    print(f"heteronyms 复算一致：{len(shipped)} 条（GF 1001 文本工作件，摘要核对在场）")
    return EXIT_MATCH


if __name__ == "__main__":
    sys.exit(main())
