#!/usr/bin/env python3
"""文档差分预言（迁移期配方，工作包 7.3）：解释器原引擎（带标记语言适配
层）对规范分包引擎的文档作用面规则整篇对跑。对象两路：规范工作区语料成品
五集的逐行样本（全量，不按期望过滤——迁移规则在每一行上两侧都全量跑），与
仓库自己的标记语言文档（受跟踪的标记语言文档，注释记录目录与英文模板目录
除外；正文经适配层取散文流，两引擎跑同一份散文文本）。
比对口径：按（规则号，计数）多重集一致——位置不可判，原式引擎的检出锚是正
则命中位，规范引擎的报出位是要素区间，模型差在案。迁移规则集从仓库规范包
的文档作用面规则目录派生（单一事实源，脚本不养名单）；解释器侧按规则号
取规范包同名规则跑同一子集。差异按归因清单核对——清单一行一类（差类、规
则号），带期望行数预算，任一差异对不上清单、或计数对不上，即红。验收不是
一致率，是差异清零或全部归因。输出只带身份、规则号、差类与计数，判例正文
与文档正文不进任何输出。退出码：零为差异清零或全部归因，一为存在未归因差
异或预算漂移，二为用法错，三为无法完成判定（工作区、语料成品、驱动或规则
目录缺席）。"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
from collections import Counter
from pathlib import Path
from typing import Any

EXIT_ATTRIBUTED = 0
EXIT_UNATTRIBUTED = 1
EXIT_USAGE = 2
EXIT_UNABLE = 3

DEFAULT_WORKSPACE_ENV = "PLUMB_WORKSPACE"
CORPUS_SUBDIR = os.path.join("corpus", "out")
CORPUS_FILES = (
    "clean.jsonl",
    "injected.jsonl",
    "adversarial.jsonl",
    "genre.jsonl",
    "multi.jsonl",
)
DEFAULT_MANIFEST = os.path.join(
    os.path.dirname(os.path.abspath(__file__)), "document_diff_attributions.toml"
)
REPO_ROOT = Path(__file__).resolve().parents[2]
DOC_RULES_DIRS = (
    REPO_ROOT / "crates" / "gloss-plumb" / "pack" / "rules" / "c4-style",
    REPO_ROOT / "crates" / "gloss-plumb" / "pack" / "rules" / "ref-references",
)
DOC_SCOPE_PREFIXES = ("C4-", "REF-")
TIMEOUT_SECONDS = 1800
DETAIL_CAP = 20


class DiffError(RuntimeError):
    """差分失败的统一出口：数据缺席、行残缺与驱动协议破损共用一个类型。"""


def document_scope_rules(rules_dirs: tuple[Path, ...]) -> list[str]:
    """迁移规则集派生：仓库规范包文档与文献作用面目录的规则号清单（单一事
    实源，脚本不养名单），目录缺席按无法完成判定处置。"""
    rules: list[str] = []
    for rules_dir in rules_dirs:
        if not rules_dir.is_dir():
            raise DiffError("document rule directory missing: %s" % rules_dir)
        rules.extend(
            path.stem
            for path in rules_dir.glob("*.toml")
            if path.stem.startswith(DOC_SCOPE_PREFIXES)
        )
    if not rules:
        raise DiffError("document rule directories hold no rules")
    return sorted(set(rules))


def load_plumb(workspace: Path, migrated: set[str]):
    """解释器原引擎装载：规范工作区的规则包全量装载后按迁移规则号取子集，
    适配层随包导入；缺席按无法完成判定处置。"""
    if not workspace.is_dir():
        raise DiffError("plumb workspace missing: %s" % workspace)
    sys.path.insert(0, str(workspace))  # bootstrap:allow 旗标路径装载工作区
    try:
        from plumb.loader import load_rules  # noqa: PLC0415 — 迁移期脚本装载规范工作区的包
    except ImportError as exc:
        raise DiffError("plumb package import failed (%s)" % exc) from None
    rules = load_rules(str(workspace / "rules" / "pack"))
    subset = [rule for rule in rules if rule.id in migrated]
    missing = migrated - {rule.id for rule in subset}
    if missing:
        raise DiffError("migrated rules absent from the plumb pack: %s" % sorted(missing))
    return subset


def load_corpus_rows(corpus_dir: Path) -> list[dict[str, Any]]:
    """语料成品五集逐行装载：文件缺席与行残缺按无法完成判定处置，行身份全
    局唯一在此把守。"""
    rows: list[dict[str, Any]] = []
    seen: set[str] = set()
    for name in CORPUS_FILES:
        path = corpus_dir / name
        if not path.is_file():
            raise DiffError("corpus file missing: %s" % path)
        for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), start=1):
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
            row["_set"] = name
            rows.append(row)
    if not rows:
        raise DiffError("corpus holds no rows: %s" % corpus_dir)
    return rows


def load_repo_documents(workspace: Path) -> list[dict[str, str]]:
    """仓库标记语言文档装载：受跟踪的标记语言文档，注释记录目录与英文模板
    目录除外（按注释门禁的受检面口径）；正文经适配层取散文流，两引擎跑同一
    份散文文本。"""
    try:
        from plumb.mdast import parse_streams  # noqa: PLC0415 — 适配层随工作区导入
    except ImportError as exc:
        raise DiffError("plumb mdast import failed (%s)" % exc) from None
    tracked = subprocess.run(
        ["git", "ls-files", "*.md"], cwd=REPO_ROOT, capture_output=True, text=True
    )
    if tracked.returncode != 0:
        raise DiffError("git ls-files failed: %s" % tracked.stderr[:200])
    docs: list[dict[str, str]] = []
    for rel in tracked.stdout.split():
        if rel.startswith(("docs/comments/", "docs" + os.sep + "comments" + os.sep)):
            continue
        parts = rel.split("/")
        if "prompts" in parts:
            index = parts.index("prompts")
            if index + 1 < len(parts) and parts[index + 1] == "en":
                continue
        path = REPO_ROOT / rel
        streams = parse_streams(path.read_text(encoding="utf-8"))
        docs.append({"id": rel, "text": streams.prose.text})
    if not docs:
        raise DiffError("repo holds no auditable markup documents")
    return docs


def run_driver(bin_path: Path, rows: list[dict[str, Any]]) -> dict[str, Counter]:
    """一趟差分驱动：样本行喂进，逐行收回规则计数多重集，协议破损即抛类型
    化错误。"""
    if not rows:
        return {}
    payload = "".join(
        json.dumps({"id": row["id"], "text": row["text"]}, ensure_ascii=False) + "\n"
        for row in rows
    )
    try:
        proc = subprocess.run(
            [str(bin_path)],
            input=payload.encode("utf-8"),
            capture_output=True,
            timeout=TIMEOUT_SECONDS,
        )
    except FileNotFoundError:
        raise DiffError("diff driver vanished: %s" % bin_path) from None
    except subprocess.TimeoutExpired:
        raise DiffError("diff driver timed out after %ds" % TIMEOUT_SECONDS) from None
    if proc.returncode != 0:
        stderr = proc.stderr.decode("utf-8", "replace").strip()
        raise DiffError("diff driver failed (exit %d): %s" % (proc.returncode, stderr[:400]))
    out: dict[str, Counter] = {}
    for line in proc.stdout.decode("utf-8", "replace").splitlines():
        if not line:
            continue
        try:
            parsed = json.loads(line)
            row_id = parsed["id"]
            findings = parsed["findings"]
            if not isinstance(row_id, str):
                raise ValueError("id must be a string")
            for finding in findings:
                if not isinstance(finding, dict) or not isinstance(finding.get("rule"), str):
                    raise ValueError("finding must carry a rule string")
        except (ValueError, KeyError, TypeError) as exc:
            raise DiffError(
                "driver produced an unparsable output line (%r); refusing to continue" % exc
            ) from None
        if row_id in out:
            raise DiffError("driver answered id twice: %s" % row_id)
        out[row_id] = Counter(
            finding["rule"] for finding in findings if finding["rule"] in MIGRATED_SET
        )
    return out


def hit_counts(edits: list, diagnostics: list[dict]) -> Counter:
    """起效集合折算：诊断与编辑按规则号折成计数多重集，只收迁移面规则号。
    编辑对象取直接属性访问——适配层形态漂移（属性改名或缺位）在此显式报
    错，失败关闭，不静默少计。"""
    counts: Counter = Counter()
    for diagnostic in diagnostics:
        rule = str(diagnostic.get("rule_id") or "")
        if rule in MIGRATED_SET:
            counts[rule] += 1
    for edit in edits:
        rule = str(edit.rule_id)
        if rule in MIGRATED_SET:
            counts[rule] += 1
    return counts


def python_counts(lint, text: str, rules: list) -> Counter:
    """原引擎一趟判定：诊断与编辑按迁移规则号折成计数多重集。编辑一并入
    计——原式产编辑的字形规则（文献族）在规范引擎的整篇路径上只报，双侧比
    的是规则的起效集合。"""
    edits, diagnostics, _ = lint(text, rules)
    return hit_counts(edits, diagnostics)


def compare(
    label: str,
    rows: list[dict[str, Any]],
    py_counts_of,
    driver_counts: dict[str, Counter],
) -> list[tuple[str, str, int]]:
    """一路比对：差异按（差类、规则号）聚合计数返回，样例行仅报告。"""
    diffs: Counter = Counter()
    detail: list[str] = []
    for row in rows:
        row_id = row["id"]
        want = py_counts_of(row)
        got = driver_counts.get(row_id, Counter())
        for rule in want - got:
            diffs[("missing_diag", rule)] += 1
        for rule in got - want:
            diffs[("extra_diag", rule)] += 1
        if want != got and len(detail) < DETAIL_CAP:
            detail.append(
                "%s %s missing=%s extra=%s"
                % (label, row_id, sorted(want - got), sorted(got - want))
            )
    for key, count in sorted(diffs.items()):
        print("DIFF %s %s %d" % (key[0], key[1], count))
    for line in detail:
        print("ROW %s" % line)
    return [(kind, rule, count) for (kind, rule), count in sorted(diffs.items())]


def load_attributions(path: str) -> dict[tuple[str, str], int]:
    """归因清单装载：一行一类（差类、规则号）带期望行数预算，差类取值在装
    载期核对，残缺行报类型化错误。"""
    manifest = Path(path)
    if not manifest.is_file():
        raise DiffError("attribution manifest missing: %s" % manifest)
    import tomllib

    with open(manifest, "rb") as handle:
        data = tomllib.load(handle)
    out: dict[tuple[str, str], int] = {}
    for entry in data.get("entry") or []:
        kind = str(entry.get("kind") or "")
        if kind not in ("extra_diag", "missing_diag"):
            raise DiffError("attribution entry has an unknown kind: %s" % kind)
        rule = str(entry.get("rule") or "")
        if not rule:
            raise DiffError("attribution entry has no rule")
        key = (kind, rule)
        if key in out:
            raise DiffError("attribution entry declared twice: %s" % (key,))
        out[key] = int(entry.get("expected_rows", 0))
    return out


def attribute(diffs: list[tuple[str, str, int]], manifest: dict[tuple[str, str], int]) -> bool:
    """差异归因：每一类差异都要在清单里对上且计数不越预算，预算外的清零项
    同样漂移报红。"""
    clean = True
    for kind, rule, count in diffs:
        expected = manifest.get((kind, rule))
        if expected is None:
            print("UNATTRIBUTED %s %s %d" % (kind, rule, count))
            clean = False
        elif count > expected:
            print("OVER_BUDGET %s %s %d (manifest %d)" % (kind, rule, count, expected))
            clean = False
    for key, expected in sorted(manifest.items()):
        if key not in {(kind, rule) for kind, rule, _ in diffs} and expected != 0:
            print("BUDGET_STALE %s %s manifest=%d" % (key[0], key[1], expected))
            clean = False
    return clean


MIGRATED_SET: set[str] = set()


def main() -> int:
    global MIGRATED_SET
    parser = argparse.ArgumentParser(description="文档差分预言（工作包 7.3）")
    parser.add_argument("--driver", required=True, help="文档差分驱动二进制路径")
    parser.add_argument("--manifest", default=DEFAULT_MANIFEST, help="归因清单路径")
    parser.add_argument(
        "--workspace", default=os.environ.get(DEFAULT_WORKSPACE_ENV, ""), help="规范工作区"
    )
    args = parser.parse_args()
    try:
        migrated = document_scope_rules(DOC_RULES_DIRS)
        MIGRATED_SET = set(migrated)
        workspace = Path(args.workspace) if args.workspace else None
        if workspace is None or not workspace.is_dir():
            print(
                "PLUMB_WORKSPACE 未设置或目录缺席：文档差分无法判定（规范工作区 %s）"
                % args.workspace
            )
            return EXIT_UNABLE
        subset = load_plumb(workspace, MIGRATED_SET)
        from plumb.engine import lint  # noqa: PLC0415 — 引擎随工作区导入

        corpus_rows = load_corpus_rows(workspace / CORPUS_SUBDIR)
        driver_corpus = run_driver(Path(args.driver), corpus_rows)
        corpus_diffs = compare(
            "corpus",
            corpus_rows,
            lambda row: python_counts(lint, row["text"], subset),
            driver_corpus,
        )
        repo_docs = load_repo_documents(workspace)
        driver_docs = run_driver(Path(args.driver), repo_docs)
        repo_diffs = compare(
            "repo-md", repo_docs, lambda row: python_counts(lint, row["text"], subset), driver_docs
        )
        manifest = load_attributions(args.manifest)
        if attribute(corpus_diffs + repo_diffs, manifest):
            print(
                "OK corpus=%d repo=%d migrated=%d"
                % (len(corpus_rows), len(repo_docs), len(migrated))
            )
            return EXIT_ATTRIBUTED
        return EXIT_UNATTRIBUTED
    except DiffError as error:
        print("document diff cannot decide: %s" % error)
        return EXIT_UNABLE


if __name__ == "__main__":
    raise SystemExit(main())
