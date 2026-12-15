#!/usr/bin/env python3
"""语料差分预言（迁移期配方，工作包 3.7）：读规范工作区的语料成品五集，取
期望（注入替换与期望诊断）只涉及已迁规则的样本，按语料默认集合的等价档
案跑规范分包引擎的闭环（全集差分驱动，住规范工作区），逐条比对终稿与诊
断集合。语料默认集合不含零英文四条（C5-032、C5-033、C5-034、C2-062），
它们自己的注入块按全量包核出期望——脚本按行涉不涉及这四条分两趟跑，涉
及的一趟不扣旗标。比对口径：终稿逐位一致；诊断按（规则号，起，止）多重
集一致——语料成品的自洽核只钉规则号计数，诊断位置是注入锚点不是引擎跨
度，位置不可判，规则号多重集合一致而起止不合的行单独标出仅报告不进归因。含参考文献块标记的行，差异自动归入区域来源差异（规范包内建参考文
献区，规范分包裸跑不送，生产路径由适配器送入）；其余差异按归因清单核
对——清单一行一类（集合、差类、规则号），可带期望行数预算，任一差异对
不上清单、或带预算的条目计数对不上，即红。验收不是一致率，是差异清零或
全部归因。输出只带身份、规则号、差类与计数，判例正文不进任何输出。退出
码：零为差异清零或全部归因，一为存在未归因差异或预算漂移，二为用法错，
三为无法完成判定（工作区、语料成品或驱动缺席）。等价档案（驱动的扣旗
标面）与归因清单是脚手架，迁移期收尾随本脚本一并删除；归因叙述与延续见
规范立场差异归因记录（记录目录，与归因清单同源维护）。"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
from collections import Counter
from typing import Any

import pack_sources

REPO_ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))

EXIT_ATTRIBUTED = 0
EXIT_UNATTRIBUTED = 1
EXIT_USAGE = 2
EXIT_UNABLE = 3

DEFAULT_WORKSPACE_ENV = "PLUMB_WORKSPACE"
CORPUS_SUBDIR = os.path.join("corpus", "out")
DRIVER_REL = os.path.join("wp-3-7-diff", "diff_driver", "target", "release", "diff_driver")
DEFAULT_MANIFEST = os.path.join(REPO_ROOT, "scripts", "plumb", "corpus_diff_attributions.toml")

CORPUS_FILES = ("clean.jsonl", "injected.jsonl", "adversarial.jsonl", "genre.jsonl", "multi.jsonl")
SCENE_RULES = (
    "C5-032.mixed.paren-latin-strip",
    "C5-033.mixed.latin-stray",
    "C5-034.mixed.bare-latin-annotate",
    "C2-062.punctuation.backtick-cn",
)
REFS_MARKERS = ("参考文献", "参考资料", "[1]", "Reference")
DETAIL_CAP = 20
TIMEOUT_SECONDS = 1800

DIFF_EXTRA_DIAG = "extra_diag"
DIFF_MISSING_DIAG = "missing_diag"
DIFF_MISSING_POS = "missing_pos"
DIFF_ANCHOR = "anchor"
DIFF_FINAL = "final"
DIFF_KINDS = (DIFF_EXTRA_DIAG, DIFF_MISSING_DIAG, DIFF_MISSING_POS, DIFF_ANCHOR, DIFF_FINAL)
REGION_SOURCE_REFS = "region_source_refs"
ANY_RULE = "*"
ANY_SET = "*"


class DiffError(RuntimeError):
    """差分失败的统一出口：数据缺席、行残缺与驱动协议破损共用一个类型。"""


def load_corpus_rows(corpus_dir: str) -> list[dict[str, Any]]:
    """语料成品五集逐行装载：文件缺席与行残缺按无法完成判定处置，行身份
    全局唯一在此把守。"""
    rows: list[dict[str, Any]] = []
    seen: set[str] = set()
    for name in CORPUS_FILES:
        path = os.path.join(corpus_dir, name)
        if not os.path.isfile(path):
            raise DiffError("corpus file missing: %s" % path)
        with open(path, encoding="utf-8") as handle:
            for number, line in enumerate(handle, start=1):
                if not line.strip():
                    continue
                try:
                    row = json.loads(line)
                except ValueError as exc:
                    raise DiffError(
                        "corpus line %d unparsable in %s (%s)" % (number, path, exc)
                    ) from None
                row_id = row.get("id")
                if not isinstance(row_id, str) or not row_id:
                    raise DiffError("corpus line %d in %s has no id" % (number, path))
                if row_id in seen:
                    raise DiffError("duplicate corpus id: %s" % row_id)
                seen.add(row_id)
                if not isinstance(row.get("text"), str):
                    raise DiffError("corpus row %s has no text" % row_id)
                rows.append(row)
    if not rows:
        raise DiffError("corpus holds no rows: %s" % corpus_dir)
    return rows


def expectation_rules(row: dict[str, Any]) -> set[str]:
    """一行样本的期望规则集合：注入替换与期望诊断涉及的规则号并集。"""
    out: set[str] = set()
    for error in row.get("errors") or []:
        out.add(str(error.get("rule") or ""))
    for diagnostic in row.get("expected_diagnostics") or []:
        out.add(str(diagnostic.get("rule") or ""))
    if row.get("injected_rule"):
        out.add(str(row["injected_rule"]))
    out.discard("")
    return out


def migrate_filter(rows: list[dict[str, Any]], migrated: set[str]) -> list[dict[str, Any]]:
    """取期望只涉及已迁规则的样本：期望规则不在包内的整行出局。"""
    return [row for row in rows if expectation_rules(row) <= migrated]


def involves_scene(row: dict[str, Any]) -> bool:
    """该行期望是否涉及零英文四条：涉及的一趟按全量包等价档案跑。"""
    return bool(expectation_rules(row) & set(SCENE_RULES))


def has_refs_marker(row: dict[str, Any]) -> bool:
    return any(marker in row["text"] for marker in REFS_MARKERS)


def run_driver(
    bin_path: str, rows: list[dict[str, Any]], excludes: list[str]
) -> dict[str, dict[str, Any]]:
    """一趟差分驱动：样本行喂进，非平凡行收回，协议破损即抛类型化错误。"""
    if not rows:
        return {}
    cmd = [bin_path]
    if excludes:
        cmd.append("--exclude=%s" % ",".join(excludes))
    payload = "".join(
        json.dumps({"id": row["id"], "text": row["text"]}, ensure_ascii=False) + "\n"
        for row in rows
    )
    try:
        proc = subprocess.run(
            cmd, input=payload.encode("utf-8"), capture_output=True, timeout=TIMEOUT_SECONDS
        )
    except FileNotFoundError:
        raise DiffError("diff driver vanished: %s" % bin_path) from None
    except subprocess.TimeoutExpired:
        raise DiffError("diff driver timed out after %ds" % TIMEOUT_SECONDS) from None
    if proc.returncode != 0:
        stderr = proc.stderr.decode("utf-8", "replace").strip()
        raise DiffError("diff driver failed (exit %d): %s" % (proc.returncode, stderr[:400]))
    out: dict[str, dict[str, Any]] = {}
    for line in proc.stdout.decode("utf-8", "replace").split("\n"):
        if not line:
            continue
        try:
            parsed = json.loads(line)
            row_id = parsed["id"]
            final = parsed["final"]
            findings = parsed["findings"]
            if not isinstance(row_id, str) or not isinstance(final, str):
                raise ValueError("id and final must be strings")
            for finding in findings:
                if (
                    not isinstance(finding, list)
                    or len(finding) != 3
                    or not isinstance(finding[0], str)
                    or not all(isinstance(v, int) for v in finding[1:])
                ):
                    raise ValueError("finding must be [rule, start, end]")
        except (ValueError, KeyError, TypeError) as exc:
            raise DiffError(
                "driver produced an unparsable output line (%r); refusing to continue" % exc
            ) from None
        if row_id in out:
            raise DiffError("driver answered id twice: %s" % row_id)
        out[row_id] = {"final": final, "findings": findings}
    return out


def _finding_key(finding: list[Any]) -> tuple[str, int, int]:
    return (str(finding[0]), int(finding[1]), int(finding[2]))


def _expected_key(diagnostic: dict[str, Any]) -> tuple[str, int | None, int | None]:
    start = diagnostic.get("start")
    end = diagnostic.get("end")
    return (
        str(diagnostic.get("rule") or ""),
        int(start) if isinstance(start, int) else None,
        int(end) if isinstance(end, int) else None,
    )


def compare_row(
    row: dict[str, Any], answer: dict[str, Any]
) -> tuple[list[tuple[str, str, int]], bool]:
    """一行比对：终稿逐位、诊断按规则号多重集——语料成品的自洽核只钉规则
    号计数（诊断位置是注入锚点，不是引擎跨度），位置差异不可判，规则号多
    重集合一致而位置不合的行单独标出（仅报告，不进归因）。差类逐条回报
    （差类、规则号、计数），一致回空表。"""
    diffs: list[tuple[str, str, int]] = []
    if answer["final"] != row.get("expected_final"):
        diffs.append((DIFF_FINAL, ANY_RULE, 1))
    expected_rules = Counter(
        str(d.get("rule") or "") for d in row.get("expected_diagnostics") or []
    )
    answer_rules = Counter(str(f[0]) for f in answer["findings"])
    for rule, count in (answer_rules - expected_rules).items():
        diffs.append((DIFF_EXTRA_DIAG, rule, count))
    for rule, count in (expected_rules - answer_rules).items():
        if all(
            d.get("start") is None and d.get("end") is None
            for d in row.get("expected_diagnostics") or []
            if str(d.get("rule") or "") == rule
        ):
            diffs.append((DIFF_MISSING_DIAG, rule, count))
        else:
            diffs.append((DIFF_MISSING_POS, rule, count))
    anchor_only = False
    if not diffs:
        expected_keys = {_expected_key(d) for d in row.get("expected_diagnostics") or []}
        answer_keys = {_finding_key(f) for f in answer["findings"]}
        anchor_only = expected_keys != answer_keys
    return diffs, anchor_only


def load_attributions(path: str) -> list[dict[str, Any]]:
    """归因清单装载：一行一类（集合、差类、规则号），差类取值在装载期核
    对，残缺行报类型化错误。"""
    if not os.path.isfile(path):
        raise DiffError("attribution manifest missing: %s" % path)
    import tomllib

    with open(path, "rb") as handle:
        data = tomllib.load(handle)
    out: list[dict[str, Any]] = []
    for index, entry in enumerate(data.get("entry") or [], start=1):
        kind = entry.get("kind")
        if kind not in DIFF_KINDS:
            raise DiffError("attribution entry %d: unknown diff kind %r" % (index, kind))
        rule = entry.get("rule")
        if not isinstance(rule, str) or not rule:
            raise DiffError("attribution entry %d: rule must be a non-empty string" % index)
        note = entry.get("note")
        if not isinstance(note, str) or not note:
            raise DiffError("attribution entry %d: note must cite the ledger" % index)
        rows = entry.get("expected_rows")
        if rows is not None and not isinstance(rows, int):
            raise DiffError("attribution entry %d: expected_rows must be an integer" % index)
        out.append(entry)
    return out


def attribute(
    diffs: list[tuple[str, str, int]], set_name: str, entries: list[dict[str, Any]]
) -> tuple[list[tuple[str, str, int]], Counter[tuple[str, str, str]]]:
    """差异归因：每条差异按清单序取首条命中（集合与规则号都可为通配）；
    未命中的原样带回。"""
    left: list[tuple[str, str, int]] = []
    matched: Counter[tuple[str, str, str]] = Counter()
    for kind, rule, count in diffs:
        for entry in entries:
            if entry["kind"] != kind:
                continue
            if entry.get("set", ANY_SET) not in (ANY_SET, set_name):
                continue
            if entry["rule"] not in (ANY_RULE, rule):
                continue
            matched[(set_name, kind, entry["rule"])] += count
            break
        else:
            left.append((kind, rule, count))
    return left, matched


def budget_drift(
    matched_total: Counter[tuple[str, str, str]], manifest: list[dict[str, Any]]
) -> list[str]:
    """清单预算核对：带期望行数的条目，实际归因计数必须逐位相等。"""
    drifted: list[str] = []
    for entry in manifest:
        rows = entry.get("expected_rows")
        if rows is None:
            continue
        actual = sum(
            count
            for (set_name, kind, rule), count in matched_total.items()
            if kind == entry["kind"]
            and rule == entry["rule"]
            and entry.get("set", ANY_SET) in (ANY_SET, set_name)
        )
        if actual != rows:
            drifted.append(
                "%s %s %s expected %d got %d"
                % (entry.get("set", ANY_SET), entry["kind"], entry["rule"], rows, actual)
            )
    return drifted


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(add_help=True)
    parser.add_argument("--driver", default="", help="全集差分驱动二进制路径")
    parser.add_argument(
        "--corpus-dir", default="", help="语料成品目录（缺省取规范工作区下的 corpus/out）"
    )
    parser.add_argument("--manifest", default=DEFAULT_MANIFEST, help="差异归因清单路径")
    parser.add_argument(
        "--repo-root", default=REPO_ROOT, help="规范分包所在仓库根（缺省为本脚本上游）"
    )
    parser.add_argument(
        "--limit", type=int, default=0, help="每集最多取多少行（零为不设限，冒烟用）"
    )
    args = parser.parse_args(argv)

    workspace = os.environ.get(DEFAULT_WORKSPACE_ENV, "")
    corpus_dir = args.corpus_dir or (os.path.join(workspace, CORPUS_SUBDIR) if workspace else "")
    driver = args.driver or (os.path.join(workspace, DRIVER_REL) if workspace else "")
    if not corpus_dir:
        print(
            "error: corpus location unknown; set %s or pass --corpus-dir" % DEFAULT_WORKSPACE_ENV,
            file=sys.stderr,
        )
        return EXIT_USAGE
    if not driver:
        print(
            "error: driver location unknown; set %s or pass --driver" % DEFAULT_WORKSPACE_ENV,
            file=sys.stderr,
        )
        return EXIT_USAGE
    if not os.path.isfile(driver):
        print(
            "error: diff driver not found: %s (build it with the plumb-diff recipe)" % driver,
            file=sys.stderr,
        )
        return EXIT_UNABLE
    try:
        rows = load_corpus_rows(corpus_dir)
        migrated = {str(rule["id"]) for rule in pack_sources.load_rules(args.repo_root)}
        manifest = load_attributions(args.manifest)
    except DiffError as exc:
        print("error: %s" % exc, file=sys.stderr)
        return EXIT_UNABLE
    except pack_sources.PackError as exc:
        print("error: %s" % exc, file=sys.stderr)
        return EXIT_UNABLE
    scoped = migrate_filter(rows, migrated)
    if args.limit > 0:
        buckets: dict[str, int] = {}
        limited: list[dict[str, Any]] = []
        for row in scoped:
            set_name = str(row.get("set") or "-")
            if buckets.get(set_name, 0) < args.limit:
                limited.append(row)
                buckets[set_name] = buckets.get(set_name, 0) + 1
        scoped = limited

    scene_rows = [row for row in scoped if involves_scene(row)]
    plain_rows = [row for row in scoped if not involves_scene(row)]
    try:
        answers = run_driver(driver, plain_rows, list(SCENE_RULES))
        answers.update(run_driver(driver, scene_rows, []))
    except DiffError as exc:
        print("error: %s" % exc, file=sys.stderr)
        return EXIT_UNABLE

    unattributed: list[str] = []
    unattributed_diffs: Counter[tuple[str, str, str]] = Counter()
    matched_total: Counter[tuple[str, str, str]] = Counter()
    per_set: Counter[str] = Counter()
    anchor_rows = 0
    clean_rows = 0
    diff_rows = 0
    for row in scoped:
        set_name = str(row.get("set") or "-")
        per_set[set_name + ":compared"] += 1
        answer = answers.get(row["id"], {"final": row["text"], "findings": []})
        diffs, anchor_only = compare_row(row, answer)
        if not diffs:
            if anchor_only:
                anchor_rows += 1
                per_set[set_name + ":anchor"] += 1
            else:
                clean_rows += 1
            continue
        diff_rows += 1
        if has_refs_marker(row):
            for kind, _rule, count in diffs:
                matched_total[(set_name, kind, REGION_SOURCE_REFS)] += count
            continue
        left, matched = attribute(diffs, set_name, manifest)
        matched_total.update(matched)
        if left:
            per_set[set_name + ":unattributed"] += 1
            for kind, rule, count in left:
                unattributed_diffs[(set_name, kind, rule)] += count
            if len(unattributed) < DETAIL_CAP:
                kinds = ",".join("%s/%s" % (kind, rule) for kind, rule, _n in left)
                unattributed.append("%s %s [%s]" % (set_name, row["id"], kinds))
    drifted = budget_drift(matched_total, manifest)
    print(
        "corpus diff: %d rows compared, %d clean, %d with differences, %d anchor-only"
        % (len(scoped), clean_rows, diff_rows, anchor_rows)
    )
    for key in sorted(matched_total):
        print("  attributed %s %s %s: %d" % (*key, matched_total[key]))
    for key in sorted(unattributed_diffs):
        print("  unattributed diffs %s %s %s: %d" % (*key, unattributed_diffs[key]))
    for set_name in sorted({str(row.get("set") or "-") for row in scoped}):
        print(
            "  set %s: %d compared, %d unattributed, %d anchor-only"
            % (
                set_name,
                per_set[set_name + ":compared"],
                per_set[set_name + ":unattributed"],
                per_set[set_name + ":anchor"],
            )
        )
    for line in drifted:
        print("  budget drift: %s" % line)
    for line in unattributed:
        print("  unattributed: %s" % line)
    if len(unattributed) >= DETAIL_CAP:
        print("  ... (cap %d reached)" % DETAIL_CAP)
    if unattributed_diffs or drifted:
        return EXIT_UNATTRIBUTED
    return EXIT_ATTRIBUTED


if __name__ == "__main__":
    sys.exit(main())
