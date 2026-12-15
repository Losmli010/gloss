"""语料差分预言的单测：小夹具配假驱动——迁移过滤与零英文分趟、逐行比对
（终稿差、多报、漏报、通配诊断、锚点差）、参考文献行自动归因、归因清单
的装载核对与预算漂移、主流程退出码。判例正文不进断言，判罚用差类、身份
与退出码断言；真数据的差分是本地配方，不进单测。"""

from __future__ import annotations

import json
import os
import stat
from pathlib import Path

import corpus_diff
import pytest

RULE_PLAIN = "C1-010.character.colon-halfwidth"
RULE_SCENE = "C5-034.mixed.bare-latin-annotate"
RULE_OTHER = "C4-001.style.depth-skip"

FAKE_DRIVER = b"""#!/usr/bin/env python3
import json, os, sys
ANSWERS = json.loads(os.environ.get('DIFF_TEST_ANSWERS', '{}'))
for line in sys.stdin:
    if not line.strip():
        continue
    row = json.loads(line)
    answer = ANSWERS.get(row['id'])
    if answer is None:
        continue
    answer = dict(answer)
    answer['id'] = row['id']
    print(json.dumps(answer, ensure_ascii=False))
"""


def write_fake_driver(tmp_path: Path, answers: dict, monkeypatch: pytest.MonkeyPatch) -> str:
    """假驱动：按身份回放预制应答，缺省平凡（零终稿差零发现）；应答经
    环境变量进驱动，驱动路径单独传给主流程。"""
    path = tmp_path / "fake_driver.py"
    path.write_bytes(FAKE_DRIVER)
    os.chmod(path, os.stat(path).st_mode | stat.S_IEXEC)
    monkeypatch.setenv("DIFF_TEST_ANSWERS", json.dumps(answers, ensure_ascii=False))
    return str(path)


def write_rule_pack(tmp_path: Path) -> str:
    """最小规则包：一条普通规则加一条零英文规则，供迁移过滤与分趟用。"""
    rules = tmp_path / "crates" / "gloss-plumb" / "pack" / "rules" / "c1-character"
    rules.mkdir(parents=True)
    for rule_id in (RULE_PLAIN, RULE_SCENE):
        body = 'id = "%s"\nname = "夹具规则"\n' % rule_id
        path = rules / ("%s.toml" % rule_id)
        path.write_text(body, encoding="utf-8")
    return str(tmp_path)


def write_corpus(tmp_path: Path, rows: list[dict]) -> str:
    corpus = tmp_path / "corpus" / "out"
    corpus.mkdir(parents=True)
    for name in corpus_diff.CORPUS_FILES:
        (corpus / name).touch()
    with (corpus / "injected.jsonl").open("w", encoding="utf-8") as handle:
        for row in rows:
            handle.write(json.dumps(row, ensure_ascii=False) + "\n")
    return str(corpus)


def base_row(row_id: str, text: str, **extra) -> dict:
    row = {
        "id": row_id,
        "set": "injected",
        "text": text,
        "errors": [],
        "expected_final": text,
        "expected_diagnostics": [],
    }
    row.update(extra)
    return row


def write_manifest(tmp_path: Path, entries: list[dict]) -> str:
    lines = ["[meta]", 'kind = "corpus_diff_attributions"', "entry = []", ""]
    for entry in entries:
        lines.append("[[entry]]")
        for key, value in entry.items():
            if isinstance(value, str):
                lines.append('%s = "%s"' % (key, value))
            else:
                lines.append("%s = %d" % (key, value))
    path = tmp_path / "attributions.toml"
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return str(path)


def run_main(tmp_path: Path, corpus: str, driver: str, manifest: str, repo: str) -> tuple[int, str]:
    import contextlib
    import io

    buffer = io.StringIO()
    with contextlib.redirect_stdout(buffer):
        code = corpus_diff.main(
            [
                "--corpus-dir",
                corpus,
                "--driver",
                driver,
                "--manifest",
                manifest,
                "--repo-root",
                repo,
            ]
        )
    return code, buffer.getvalue()


# --------------------------------------------------------------------------
# 迁移过滤与分趟
# --------------------------------------------------------------------------


def test_expectation_rules_unite_errors_diagnostics_and_marker() -> None:
    row = base_row(
        "inj-1",
        "示例文本一段",
        errors=[{"rule": RULE_PLAIN, "start": 0, "end": 1, "before": "a", "after": "b"}],
        expected_diagnostics=[{"rule": RULE_SCENE}],
        injected_rule=RULE_SCENE,
    )
    assert corpus_diff.expectation_rules(row) == {RULE_PLAIN, RULE_SCENE}


def test_migrate_filter_drops_rows_touching_unmigrated_rules() -> None:
    rows = [
        base_row("inj-1", "示例文本一段"),
        base_row("inj-2", "示例文本二段", expected_diagnostics=[{"rule": RULE_OTHER}]),
        base_row("inj-3", "示例文本三段", injected_rule=RULE_OTHER),
    ]
    kept = corpus_diff.migrate_filter(rows, {RULE_PLAIN, RULE_SCENE})
    assert [row["id"] for row in kept] == ["inj-1"]


def test_scene_involvement_follows_the_four_excluded_rules() -> None:
    assert corpus_diff.involves_scene(base_row("inj-1", "一段", injected_rule=RULE_SCENE))
    assert not corpus_diff.involves_scene(base_row("inj-2", "一段", injected_rule=RULE_PLAIN))


# --------------------------------------------------------------------------
# 逐行比对
# --------------------------------------------------------------------------


def test_compare_row_clean_when_driver_trivial() -> None:
    row = base_row("inj-1", "示例文本一段")
    diffs, anchor = corpus_diff.compare_row(row, {"final": row["text"], "findings": []})
    assert diffs == [] and not anchor


def test_compare_row_flags_final_mismatch() -> None:
    row = base_row("inj-1", "示例文本一段", expected_final="示例文本终稿")
    diffs, _anchor = corpus_diff.compare_row(row, {"final": "示例文本一段", "findings": []})
    assert diffs == [(corpus_diff.DIFF_FINAL, "*", 1)]


def test_compare_row_reports_extra_findings_per_rule() -> None:
    row = base_row("inj-1", "示例文本一段")
    diffs, _anchor = corpus_diff.compare_row(
        row,
        {
            "final": row["text"],
            "findings": [[RULE_PLAIN, 0, 1], [RULE_PLAIN, 2, 3], [RULE_SCENE, 4, 5]],
        },
    )
    assert (corpus_diff.DIFF_EXTRA_DIAG, RULE_PLAIN, 2) in diffs
    assert (corpus_diff.DIFF_EXTRA_DIAG, RULE_SCENE, 1) in diffs


def test_compare_row_judges_by_rule_multiset_not_injection_anchors() -> None:
    row = base_row("inj-1", "示例文本一段", expected_diagnostics=[{"rule": RULE_PLAIN}])
    diffs, anchor = corpus_diff.compare_row(
        row, {"final": row["text"], "findings": [[RULE_PLAIN, 3, 7]]}
    )
    assert diffs == [] and anchor, "the corpus pins rule counters, not positions"


def test_compare_row_flags_missing_wild_diagnostic() -> None:
    row = base_row("inj-1", "示例文本一段", expected_diagnostics=[{"rule": RULE_PLAIN}])
    diffs, _anchor = corpus_diff.compare_row(row, {"final": row["text"], "findings": []})
    assert diffs == [(corpus_diff.DIFF_MISSING_DIAG, RULE_PLAIN, 1)]


def test_compare_row_reports_same_rule_sets_with_shifted_positions_as_anchor_only() -> None:
    row = base_row(
        "inj-1", "示例文本一段", expected_diagnostics=[{"rule": RULE_PLAIN, "start": 0, "end": 1}]
    )
    diffs, anchor = corpus_diff.compare_row(
        row, {"final": row["text"], "findings": [[RULE_PLAIN, 2, 3]]}
    )
    assert diffs == [] and anchor, "positions are injection anchors; rule multiset matches"


def test_compare_row_matches_concrete_positions_exactly() -> None:
    row = base_row(
        "inj-1", "示例文本一段", expected_diagnostics=[{"rule": RULE_PLAIN, "start": 0, "end": 1}]
    )
    diffs, anchor = corpus_diff.compare_row(
        row, {"final": row["text"], "findings": [[RULE_PLAIN, 0, 1]]}
    )
    assert diffs == [] and not anchor


# --------------------------------------------------------------------------
# 归因清单
# --------------------------------------------------------------------------


def test_load_attributions_rejects_unknown_kind_and_blank_note(tmp_path: Path) -> None:
    path = write_manifest(tmp_path, [{"kind": "bogus", "rule": RULE_PLAIN, "note": "见归因表"}])
    with pytest.raises(corpus_diff.DiffError):
        corpus_diff.load_attributions(path)
    path = write_manifest(tmp_path, [{"kind": corpus_diff.DIFF_EXTRA_DIAG, "rule": RULE_PLAIN}])
    with pytest.raises(corpus_diff.DiffError):
        corpus_diff.load_attributions(path)


def test_attribute_matches_first_entry_and_leaves_the_rest() -> None:
    entries = [
        {"kind": corpus_diff.DIFF_EXTRA_DIAG, "rule": RULE_PLAIN, "note": "自有组并入"},
        {"kind": corpus_diff.DIFF_EXTRA_DIAG, "rule": "*", "note": "兜底条目"},
    ]
    left, matched = corpus_diff.attribute(
        [
            (corpus_diff.DIFF_EXTRA_DIAG, RULE_PLAIN, 2),
            (corpus_diff.DIFF_EXTRA_DIAG, RULE_SCENE, 1),
        ],
        "injected",
        entries,
    )
    assert left == []
    assert matched[("injected", corpus_diff.DIFF_EXTRA_DIAG, RULE_PLAIN)] == 2
    assert matched[("injected", corpus_diff.DIFF_EXTRA_DIAG, "*")] == 1


def test_budget_drift_fires_on_count_mismatch_only() -> None:
    matched = {("injected", corpus_diff.DIFF_EXTRA_DIAG, RULE_PLAIN): 3}
    entries = [
        {
            "kind": corpus_diff.DIFF_EXTRA_DIAG,
            "rule": RULE_PLAIN,
            "note": "自有组并入",
            "expected_rows": 2,
        }
    ]
    assert corpus_diff.budget_drift(matched, entries)
    entries[0]["expected_rows"] = 3
    assert corpus_diff.budget_drift(matched, entries) == []


# --------------------------------------------------------------------------
# 主流程
# --------------------------------------------------------------------------


def test_main_exit_zero_when_all_rows_clean(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo = write_rule_pack(tmp_path)
    corpus = write_corpus(tmp_path, [base_row("inj-1", "示例文本一段")])
    manifest = write_manifest(tmp_path, [])
    code, printed = run_main(
        tmp_path, corpus, write_fake_driver(tmp_path, {}, monkeypatch), manifest, repo
    )
    assert code == corpus_diff.EXIT_ATTRIBUTED
    assert "1 rows compared, 1 clean" in printed


def test_main_exits_zero_when_differences_match_the_manifest(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo = write_rule_pack(tmp_path)
    row = base_row("inj-1", "示例文本一段")
    corpus = write_corpus(tmp_path, [row])
    answers = {row["id"]: {"final": row["text"], "findings": [[RULE_PLAIN, 0, 1]]}}
    manifest = write_manifest(
        tmp_path,
        [
            {
                "kind": corpus_diff.DIFF_EXTRA_DIAG,
                "rule": RULE_PLAIN,
                "note": "自有组并入",
                "expected_rows": 1,
            }
        ],
    )
    code, printed = run_main(
        tmp_path, corpus, write_fake_driver(tmp_path, answers, monkeypatch), manifest, repo
    )
    assert code == corpus_diff.EXIT_ATTRIBUTED
    assert "attributed injected extra_diag %s: 1" % RULE_PLAIN in printed


def test_main_exit_one_on_unattributed_difference(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo = write_rule_pack(tmp_path)
    row = base_row("inj-1", "示例文本一段")
    corpus = write_corpus(tmp_path, [row])
    answers = {row["id"]: {"final": "不一样的终稿", "findings": []}}
    manifest = write_manifest(tmp_path, [])
    code, printed = run_main(
        tmp_path, corpus, write_fake_driver(tmp_path, answers, monkeypatch), manifest, repo
    )
    assert code == corpus_diff.EXIT_UNATTRIBUTED
    assert "unattributed: injected inj-1 [final/*]" in printed


def test_main_exits_zero_when_refs_marker_row_differs(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo = write_rule_pack(tmp_path)
    row = base_row("inj-1", "正文一段提到参考文献。", expected_diagnostics=[{"rule": RULE_PLAIN}])
    corpus = write_corpus(tmp_path, [row])
    manifest = write_manifest(tmp_path, [])
    code, printed = run_main(
        tmp_path, corpus, write_fake_driver(tmp_path, {}, monkeypatch), manifest, repo
    )
    assert code == corpus_diff.EXIT_ATTRIBUTED
    assert "region_source_refs" in printed


def test_main_exit_one_on_budget_drift_even_when_attributed(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo = write_rule_pack(tmp_path)
    row = base_row("inj-1", "示例文本一段")
    corpus = write_corpus(tmp_path, [row])
    answers = {row["id"]: {"final": row["text"], "findings": [[RULE_PLAIN, 0, 1]]}}
    manifest = write_manifest(
        tmp_path,
        [
            {
                "kind": corpus_diff.DIFF_EXTRA_DIAG,
                "rule": RULE_PLAIN,
                "note": "自有组并入",
                "expected_rows": 5,
            }
        ],
    )
    code, printed = run_main(
        tmp_path, corpus, write_fake_driver(tmp_path, answers, monkeypatch), manifest, repo
    )
    assert code == corpus_diff.EXIT_UNATTRIBUTED
    assert "budget drift" in printed


def test_main_reports_missing_corpus_as_unable(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo = write_rule_pack(tmp_path)
    manifest = write_manifest(tmp_path, [])
    code, _printed = run_main(
        tmp_path,
        str(tmp_path / "absent"),
        write_fake_driver(tmp_path, {}, monkeypatch),
        manifest,
        repo,
    )
    assert code == corpus_diff.EXIT_UNABLE


def test_main_reports_missing_driver_as_unable(tmp_path: Path) -> None:
    repo = write_rule_pack(tmp_path)
    corpus = write_corpus(tmp_path, [base_row("inj-1", "示例文本一段")])
    manifest = write_manifest(tmp_path, [])
    code, _printed = run_main(tmp_path, corpus, str(tmp_path / "absent-driver"), manifest, repo)
    assert code == corpus_diff.EXIT_UNABLE


def test_main_reports_missing_manifest_as_unable(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo = write_rule_pack(tmp_path)
    corpus = write_corpus(tmp_path, [base_row("inj-1", "示例文本一段")])
    code, _printed = run_main(
        tmp_path,
        corpus,
        write_fake_driver(tmp_path, {}, monkeypatch),
        str(tmp_path / "absent.toml"),
        repo,
    )
    assert code == corpus_diff.EXIT_UNABLE
