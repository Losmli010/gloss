#!/usr/bin/env python3
"""仓库文档的机械修复配方：受检面内的标记语言文档逐行送规范引擎的修复子
命令（fix）审计，档案取仓库散文档档（repo_zh），机械修正按净变更的原文坐
标回写文件，剩余诊断逐条报出规则号与动作措辞，语义残留交给编码代理按引导
接着修并以核验子命令（verify）复核。显式选择，不进任何门禁：改的是人写进
仓库的文字，只有开发者点名（任务配方条目或直跑本脚本）才动笔。受检面与整
篇记录门禁同一份——标记语言文档、记录目录除外、英文模板目录除外；掩蔽复
用文档适配器与中文区适配器的既有单点：等长掩蔽全文、块级外部区域、段政策
（工具指令段与可运行命令段）、嵌套括注与行级豁免（列表记号、勾选框、日期
形态、强调记号），掩蔽位折成行的外部区域随行投喂，引擎不碰掩蔽区，投喂面
与门禁判罚面一致。回写只认净变更：每条变更的改前须与文件原文切片逐位相
等，不等即弃写整份文件并带指引失败，绝不盲写。判例正文与选区内容不进错
误消息与报告，报告只带行号、规则号、改前改后与动作措辞；原文改动经版本库
差异审阅。

用法：命令行直跑本脚本；干跑旗标只报告不写回，路径旗标显式点名文件，缺省
取整篇记录受检面。退出码按全仓约定：零为跑完（有无修正、有无剩余诊断都是
数据），二为用法错，三为无法完成（引擎缺席或协议破损）。
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys

_HOOKS = os.path.dirname(os.path.abspath(__file__))

import gate_report  # noqa: E402
import plumb_engine  # noqa: E402
import prose_norm  # noqa: E402
from comments import check_docs  # noqa: E402
from language_spec import document  # noqa: E402
from language_spec.chinese import (  # noqa: E402
    CJK,
    REPO_PROFILE,
    RULE_PROSE_NORM,
    RULE_TO_GATE,
    mask_nested_glosses,
    policy_masked,
)
from language_spec.coderef import (  # noqa: E402
    ANNOTATION_TAIL,
    CHECKBOX_MARK,
    DATE_RE,
    LIST_MARKER,
    ZONE_CHINESE,
    mask,
    mask_matches,
)

REPO_ROOT = os.path.abspath(os.path.join(_HOOKS, "..", ".."))

EXIT_OK = 0
EXIT_UNAVAILABLE = 3

TIMEOUT_SECONDS = 600


def collect_files(explicit: list[str]) -> list[str]:
    """受检面文件清单：显式路径优先，缺省取版本库跟踪清单里逐行判定面的中
    文标记语言文档（记录目录与使用手册目录除外——两处的行不在逐行门禁受检
    面），排序保持输出稳定。"""
    if explicit:
        return sorted(explicit)
    return sorted(
        rel
        for rel in gate_report.tracked_files(REPO_ROOT)
        if check_docs.handles(rel) and check_docs.prose_zone(rel) == ZONE_CHINESE
    )


def line_views(src: str) -> list[tuple[str, str, list[tuple[int, int]]]]:
    """文档到逐行投影视图：掩蔽全文与块级外部区域取自文档适配器，段政策与
    嵌套括注掩蔽及行级豁免复用中文区适配器与行级门禁的同一批单点，按行切
    分后折成（原文行、投喂行、行的外部区域）三元组；掩蔽位（投喂行与原文
    行逐位比较的差位）并进外部区域，坐标对齐投喂行。"""
    stream = document.prose_stream(src)
    masked_lines = stream.text.split("\n")
    original_lines = src.split("\n")
    views = []
    for index, masked in enumerate(masked_lines):
        original = original_lines[index]
        feed = "" if _structurally_exempt(original) else _first_cell_exempt(masked, original)
        feed = mask_nested_glosses(policy_masked(_line_exemptions(feed)))
        spans = _regions_in_line(stream.opaque, index, original_lines)
        for position, (left, right) in enumerate(zip(original, feed)):
            if left != right:
                spans.append((position, position + 1))
        views.append((original, feed, spans))
    return views


def _structurally_exempt(original: str) -> bool:
    """行级门禁的结构分支免投喂：引用定义行只判段内容记号，测试名形态的小
    节标题双向核对免判——两类行不进引擎投喂面，与行级判定一致；结构判定
    认原文行（掩蔽会吃掉结构记号）。"""
    if re.match(r" {0,3}\[[^\]]+\]:", original):
        return True
    heading = re.match(r"^#+\s*(.*)$", original.strip())
    if heading:
        key = ANNOTATION_TAIL.sub("", heading.group(1)).strip()
        if re.fullmatch(r"[A-Za-z0-9_]+", key):
            return True
    return False


def _first_cell_exempt(masked: str, original: str) -> str:
    """表格行的首列键面掩蔽：行级门禁对首列只判段内容记号、免主体判定，投
    喂行把首列内容掩蔽成空白；首列界取原文行（管道记号在掩蔽行里已是空
    白），掩蔽落在两文本共有的坐标上。"""
    stripped = original.lstrip()
    if not stripped.startswith("|"):
        return masked
    lead = len(original) - len(stripped)
    end = stripped.find("|", 1)
    if end <= 1:
        return masked
    return masked[: lead + 1] + " " * (end - 1) + masked[lead + end :]


def _line_exemptions(line: str) -> str:
    """行级豁免的等长掩蔽：列表与引用记号、勾选框、日期形态与强调记号非表
    述内容，复用行级门禁的正则单点，掩蔽后与原行逐位对齐。"""
    out = mask_matches(LIST_MARKER, line)
    out = CHECKBOX_MARK.sub(lambda hit: mask(hit.group(0)), out)
    out = mask_matches(DATE_RE, out)
    return out.replace("**", "  ")


def _regions_in_line(
    opaque: tuple[tuple[int, int], ...],
    index: int,
    lines: list[str],
) -> list[tuple[int, int]]:
    """块级外部区域在本行的截取：区域与行区间相交的部分折成本行坐标。"""
    base = sum(len(line) + 1 for line in lines[:index])
    end = base + len(lines[index])
    return [
        (max(start, base) - base, min(stop, end) - base)
        for start, stop in opaque
        if start < end and stop > base
    ]


def merge_spans(spans: list[tuple[int, int]]) -> list[tuple[int, int]]:
    """区间并段：升序去重叠，相邻相接并成一区，供外部区域装行的合法形态。"""
    out: list[tuple[int, int]] = []
    for start, stop in sorted(spans):
        if out and start <= out[-1][1]:
            out[-1] = (out[-1][0], max(out[-1][1], stop))
        else:
            out.append((start, stop))
    return out


def rows_of(
    path: str,
    views: list[tuple[str, str, list[tuple[int, int]]]],
) -> tuple[dict[str, int], list[dict[str, object]]]:
    """文档的引擎输入行：掩蔽后含汉字且留有可判文字的行编成一行（整行掩蔽
    的行掩蔽文本无字，自然落选），身份到行号的对应表随行发放。"""
    row_ids: dict[str, int] = {}
    rows: list[dict[str, object]] = []
    for index, (_original, masked, spans) in enumerate(views):
        if not CJK.search(masked) or not masked.strip():
            continue
        row_id = "%s:%d" % (path, index + 1)
        row_ids[row_id] = index
        rows.append(
            {
                "id": row_id,
                "text": masked,
                "opaque": merge_spans(spans),
                "target": "zh",
            }
        )
    return row_ids, rows


def fix_batch(
    binary: str, profile: str, rows: list[dict[str, object]]
) -> dict[str, dict[str, object]]:
    """一次子进程跑一批修复行：逐行进逐行出按身份回配，退出码非零、输出行
    解不开、身份集合对不上都抛引擎错误，绝不带病继续。"""
    if not rows:
        return {}
    cmd = [binary, "fix", "--profile", profile]
    payload = "\n".join(json.dumps(row, ensure_ascii=False) for row in rows) + "\n"
    try:
        proc = subprocess.run(
            cmd, input=payload.encode("utf-8"), capture_output=True, timeout=TIMEOUT_SECONDS
        )
    except FileNotFoundError:
        raise plumb_engine.EngineUnavailable("plumb binary vanished: %s" % binary) from None
    except subprocess.TimeoutExpired:
        raise plumb_engine.EngineUnavailable(
            "plumb fix timed out after %ds" % TIMEOUT_SECONDS
        ) from None
    if proc.returncode != 0:
        stderr = proc.stderr.decode("utf-8", "replace").strip()
        raise plumb_engine.EngineUnavailable(
            "plumb fix failed (exit %d): %s" % (proc.returncode, stderr[:400])
        )
    out: dict[str, dict[str, object]] = {}
    for line in proc.stdout.decode("utf-8", "replace").split("\n"):
        if not line:
            continue
        try:
            parsed = json.loads(line)
            row = {
                "text": parsed["text"],
                "edits": parsed["edits"],
                "findings": parsed["findings"],
            }
        except (ValueError, KeyError, TypeError) as exc:
            raise plumb_engine.EngineUnavailable(
                "plumb produced an unparsable output line (%r); refusing to continue" % exc
            ) from None
        row_id = parsed["id"]
        if row_id in out:
            raise plumb_engine.EngineUnavailable("plumb answered id twice: %s" % row_id)
        out[row_id] = row
    if set(out) != {str(row["id"]) for row in rows}:
        raise plumb_engine.EngineUnavailable("plumb answered the wrong id set")
    return out


def apply_edits(line: str, edits: list[dict[str, object]]) -> str:
    """净变更回写一行：每条变更的改前须与行原文切片逐位相等，不等即抛引擎
    错误弃写；变更按原文坐标降序回写，靠后的坐标先落，靠前坐标不受扰动。"""
    rebuilt = line
    ordered = sorted(edits, key=lambda edit: int(edit["start"]), reverse=True)
    for edit in ordered:
        start, stop = int(edit["start"]), int(edit["end"])
        if rebuilt[start:stop] != edit["before"]:
            raise plumb_engine.EngineUnavailable(
                "net change pre-image drifted on a line; refusing to write"
            )
        rebuilt = rebuilt[:start] + str(edit["after"]) + rebuilt[stop:]
    return rebuilt


def rewrite(
    rel: str,
    views: list[tuple[str, str, list[tuple[int, int]]]],
    answers: dict[str, dict[str, object]],
    row_ids: dict[str, int],
) -> tuple[list[str], list[str]]:
    """一份文档的报告行：修正报告带文件、行号、规则号、改前改后，剩余诊断
    带文件、行号、规则号与动作措辞；逐行落盘由调用方按净变更回写入口完
    成。"""
    report: list[str] = []
    leftovers: list[str] = []
    pending: list[tuple[str, int, dict[str, object]]] = []
    norm_keys: list[tuple[str, str]] = []
    for row_id, index in sorted(row_ids.items(), key=lambda item: item[1]):
        answer = answers[row_id]
        for edit in answer["edits"]:
            report.append(
                "  %s 行 %d: %s: %s → %s"
                % (rel, index + 1, edit["rule"], edit["before"], edit["after"])
            )
        for finding in answer["findings"]:
            rule = str(finding["rule"])
            if RULE_TO_GATE.get(rule, RULE_PROSE_NORM) == RULE_PROSE_NORM:
                norm_keys.append((rel, rule))
            pending.append((rel, index + 1, finding))
    flags = prose_norm.report_flags(norm_keys, prose_norm.load())
    norm_index = 0
    for at_rel, line_no, finding in pending:
        rule = str(finding["rule"])
        if RULE_TO_GATE.get(rule, RULE_PROSE_NORM) == RULE_PROSE_NORM:
            if not flags[norm_index]:
                norm_index += 1
                continue
            norm_index += 1
        leftovers.append(
            "  %s 行 %d: %s 剩余（%s）" % (at_rel, line_no, rule, finding.get("action", ""))
        )
    return report, leftovers


def main(argv: list[str] | None = None) -> int:
    """配方入口：解析旗标、收集文件、逐份投喂与回写，报告交标准输出；引擎
    缺席或协议破损按无法完成退出，用法错由旗标解析自行退出二。"""
    parser = argparse.ArgumentParser(description="仓库文档的机械修复配方（可选，不进门禁）")
    parser.add_argument("--dry-run", action="store_true", help="只报告不写回，逐条列出将落的净变更")
    parser.add_argument(
        "--paths", nargs="*", default=[], help="显式文件路径，缺省取整篇记录面的受检面"
    )
    args = parser.parse_args(argv)
    try:
        binary = plumb_engine.resolve_binary()
        report: list[str] = []
        leftovers: list[str] = []
        touched_files = 0
        for rel in collect_files(args.paths):
            path = os.path.join(REPO_ROOT, rel)
            with open(path, "r", encoding="utf-8") as handle:
                src = handle.read()
            if "\r" in src:
                print("prose-fix: %s: 含回车符，行模型不适用，跳过" % rel, file=sys.stderr)
                continue
            views = line_views(src)
            row_ids, rows = rows_of(rel, views)
            answers = fix_batch(binary, REPO_PROFILE, rows)
            file_report, file_leftovers = rewrite(rel, views, answers, row_ids)
            touched = 0
            for row_id, index in row_ids.items():
                edits = answers[row_id]["edits"]
                if edits:
                    views[index] = (
                        apply_edits(views[index][0], edits),
                        views[index][1],
                        views[index][2],
                    )
                    touched += 1
            if touched and not args.dry_run:
                with open(path, "w", encoding="utf-8", newline="") as handle:
                    handle.write("\n".join(view[0] for view in views))
            if touched:
                touched_files += 1
                head = "  %s: %d 行修正%s" % (
                    rel,
                    touched,
                    "（dry-run 未写回）" if args.dry_run else "",
                )
                report.append(head)
            report.extend(file_report)
            leftovers.extend(file_leftovers)
    except plumb_engine.EngineUnavailable as exc:
        print("prose-fix: %s" % exc, file=sys.stderr)
        return EXIT_UNAVAILABLE
    if not report:
        print("prose-fix: 受检面无机械修正")
    else:
        print("\n".join(report))
    if leftovers:
        print("剩余诊断（语义残留，交编码代理按动作措辞修，修后以 plumb verify 复核）：")
        print("\n".join(leftovers))
    return EXIT_OK


if __name__ == "__main__":
    sys.exit(main())
