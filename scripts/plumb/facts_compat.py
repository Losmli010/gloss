#!/usr/bin/env python3
"""兼容汉字事实表的复算配方：按统一码兼容分解重算入库表，与规范包的兼容
汉字事实表逐字节比对，不一致即红。

重算判据与表元数据同源：对康熙部首区与兼容表意文字区共 736 个码点逐一取
兼容分解，只收同时满足三条的——分解结果与原码点不同、分解结果恰为一个
字符、结果落在统一汉字区。判定底本随解释器的统一码数据走：表钉统一码
15.0.0（仓库解释器下限的内建数据），解释器带别的统一码版本即带复核指引
失败——那是表要随统一码大版本复核的信号，不静默放行。比对是字节比对：
映射按键码位升序折成键、制表符、值、换行的规范字节串，重算与入库各折一次，
两串逐位相等才算过。

用法：命令行直跑本脚本；表路径与期望统一码版本以旗标传入，缺省取在册
位置。退出码按全仓约定：零为一致，一为不一致，二为用法错，三为无法完成
判定（表缺席或解析失败）。
"""

from __future__ import annotations

import argparse
import os
import sys
import unicodedata

import tomllib

PLUMB = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.abspath(os.path.join(PLUMB, "..", ".."))
DEFAULT_TABLE = os.path.join(
    REPO_ROOT, "crates", "gloss-plumb", "pack", "facts", "compat_chars.toml"
)

KANGXI_RANGE = (0x2F00, 0x2FDF)
COMPAT_IDEOGRAPH_RANGE = (0xF900, 0xFAFF)
UNIFIED_RANGE = (0x4E00, 0x9FFF)
EXPECTED_UNICODE = "15.0.0"

EXIT_MATCH = 0
EXIT_MISMATCH = 1
EXIT_USAGE = 2
EXIT_UNAVAILABLE = 3


def recompute(normalize_one) -> dict[str, str]:
    """按收录条件重算兼容映射；归一函数由参数注入（真身或替身）。"""
    out: dict[str, str] = {}
    for start, end in (KANGXI_RANGE, COMPAT_IDEOGRAPH_RANGE):
        for code in range(start, end + 1):
            source = chr(code)
            target = normalize_one(source)
            if target == source or len(target) != 1:
                continue
            if not UNIFIED_RANGE[0] <= ord(target) <= UNIFIED_RANGE[1]:
                continue
            out[source] = target
    return out


def canonical(mapping: dict[str, str]) -> bytes:
    """映射折成规范字节串：按键码位升序，键、制表符、值、换行。"""
    lines = [
        f"{key}\t{mapping[key]}\n" for key in sorted(mapping, key=lambda ch: [ord(c) for c in ch])
    ]
    return "".join(lines).encode("utf-8")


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


class TableUnavailable(RuntimeError):
    """表缺席或解析失败的统一出口：消息只带路径与缘由。"""


def main() -> int:
    parser = argparse.ArgumentParser(description="兼容汉字事实表复算")
    parser.add_argument("--table", default=DEFAULT_TABLE, help="入库事实表路径")
    parser.add_argument("--unicode", default=EXPECTED_UNICODE, help="期望统一码版本")
    args = parser.parse_args()
    actual = unicodedata.unidata_version
    if actual != args.unicode:
        print(
            f"解释器的统一码数据是 {actual}，表钉的是 {args.unicode}："
            "表须随统一码大版本人工复核后改表并同步期望版本，本配方不静默放行",
            file=sys.stderr,
        )
        return EXIT_MISMATCH
    try:
        shipped = load_shipped(args.table)
    except TableUnavailable as exc:
        print(exc, file=sys.stderr)
        return EXIT_UNAVAILABLE
    recomputed = recompute(lambda ch: unicodedata.normalize("NFKC", ch))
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
    print(f"compat_chars 复算一致：{len(shipped)} 条，统一码 {actual}")
    return EXIT_MATCH


if __name__ == "__main__":
    sys.exit(main())
