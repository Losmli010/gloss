#!/usr/bin/env python3
"""散文规范基线体检：提示级标识（PROSE-NORM）放行面的登记、核对与清理。
体检把仓库散文门禁（注释纪律与文案表两域）实跑一遍，按文件加规则号统计
提示级发现的现计数，与基线逐条对照：冻结上限高于现计数的条目是陈旧条目
（存量已消，无压可放），缺省只报不动；清理旗标（--fix）删除陈旧条目落盘；
重置旗标（--write）按现计数整体重写基线——仓库散文档档上线当天的存量登
记与后续的整面重置都走这一入口，日常判罚不经本件。基线只缩不涨：清理只
删条目，重置以现计数为准、不高于现计数的历史条目原样保留计数。门禁实跑
即打印两域的违规与警告，仓库不绿时体检输出照常可见。

用法：python3 scripts/hooks/prose_norm_doctor.py [--fix | --write] [repo-root]，
缺省为核对模式；仓库根缺省取本脚本位置向上回溯。
"""

from __future__ import annotations

import os
import sys
from datetime import date

import gate_report  # noqa: E402
import i18n  # noqa: E402
import prose_norm  # noqa: E402
from comments import check_comments  # noqa: E402

REPO_ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))

USAGE = "usage: prose_norm_doctor.py [--fix | --write] [repo-root]"


def collect_tally(root: str) -> dict[tuple[str, str], int]:
    """实跑两域门禁统计现计数：注释纪律域经其聚合入口，文案表域同款；门禁
    自身的违规与警告照常打印，无法完成判定按失败关闭退出。"""
    try:
        check_comments.collect(root, [])
        i18n.collect(root, None)
    except SystemExit as exc:
        code = exc.code if isinstance(exc.code, int) else 1
        print("prose gates failed to complete (exit %d)" % code, file=sys.stderr)
        raise SystemExit(gate_report.EXIT_INFRA) from None
    return dict(prose_norm.LAST_TALLY)


def report(entries: list[prose_norm.Entry], tally: dict[tuple[str, str], int]) -> list:
    """核对报告：返回陈旧条目清单并打印计数对照——基线覆盖面、现计数合计
    与逐条陈旧项。"""
    covered = sum(min(entry.max, tally.get((entry.path, entry.rule), 0)) for entry in entries)
    print(
        "  baseline entries: %d, covered findings: %d, current findings: %d"
        % (len(entries), covered, sum(tally.values()))
    )
    stale = prose_norm.stale(entries, tally)
    for entry in stale:
        current = tally.get((entry.path, entry.rule), 0)
        print(
            "  stale: %s %s registered %d, current %d"
            % (entry.path, entry.rule, entry.max, current)
        )
    return stale


def main(argv: list[str]) -> int:
    fix = "--fix" in argv
    write = "--write" in argv
    rest = [arg for arg in argv[1:] if not arg.startswith("--")]
    if (fix and write) or len(rest) > 1:
        print(USAGE, file=sys.stderr)
        return gate_report.EXIT_USAGE
    root = os.path.abspath(rest[0]) if rest else REPO_ROOT
    if not os.path.isdir(root):
        print("repo-root is not a directory: %s" % root, file=sys.stderr)
        return gate_report.EXIT_USAGE
    gate_report.banner("prose norm baseline doctor", "repo root: %s" % root)
    entries = prose_norm.load()
    tally = collect_tally(root)
    if write:
        fresh = [
            prose_norm.Entry(path=path, rule=rule, max=count, registered=date.today().isoformat())
            for (path, rule), count in sorted(tally.items())
            if count > 0
        ]
        prose_norm.write(fresh)
        print("  baseline rewritten: %d entries" % len(fresh))
        return gate_report.EXIT_PASS
    stale = report(entries, tally)
    if fix:
        if not stale:
            print("  nothing stale to prune")
            return gate_report.EXIT_PASS
        kept = [entry for entry in entries if entry not in stale]
        prose_norm.write(kept)
        print("  pruned %d stale entries, %d remain" % (len(stale), len(kept)))
        return gate_report.EXIT_PASS
    if stale:
        return gate_report.EXIT_VIOLATION
    print("  ok: baseline matches the current findings")
    return gate_report.EXIT_PASS


if __name__ == "__main__":
    sys.exit(main(sys.argv))
