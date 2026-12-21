"""仓库文档机械修复配方的单测：区间并段、逐行投影的掩蔽位与块级区域折算、
输入行的编发放、净变更回写的凭据核验（改前切片不等即弃写）、假二进制的批
修复协议（身份回配、协议破损失败关闭）、报告行形态与干跑写回的端到端。

夹具用小样本文档与可执行脚本替身，不起真实引擎、不写仓库文件；端到端落
盘走临时目录。
"""

from __future__ import annotations

import json
import os
import stat
import textwrap
from pathlib import Path

import plumb_engine
import prose_fix
import pytest


def test_merge_spans_sorts_and_joins_touching_ranges() -> None:
    assert prose_fix.merge_spans([(4, 6), (0, 2), (1, 3), (8, 9)]) == [
        (0, 3),
        (4, 6),
        (8, 9),
    ]


def test_line_views_folds_inline_masks_and_block_regions_into_line_spans() -> None:
    src = "# 标题\n\n正文见 `代码` 处半径3米。\n\n```\nfence\n```\n"
    views = prose_fix.line_views(src)
    original, masked, spans = views[0]
    assert (original, masked) == ("# 标题", "  标题")
    assert prose_fix.merge_spans(spans) == [(0, 1)], "the atx mark rides as a span"
    _, prose_masked, prose_spans = views[2]
    assert prose_masked.count("`") == 0, "the code span is masked to spaces"
    assert prose_fix.merge_spans(prose_spans) == [(4, 8)], "the code span positions ride"
    fence_masked = views[5][1]
    assert fence_masked.strip() == "", "fence lines are fully masked"
    assert prose_fix.merge_spans(views[5][2]) == [(0, 5)], "fence lines carry the block region"


def test_line_views_masks_command_segments_and_nested_glosses_like_the_gate() -> None:
    src = "步骤一：cargo build --release。\n\n外层（内层（latin term）收束）终了。\n"
    views = prose_fix.line_views(src)
    _, command_feed, command_spans = views[0]
    assert command_feed[4:25] == " " * 21, "the bare command segment is masked off the engine feed"
    assert prose_fix.merge_spans(command_spans) == [
        (4, 9),
        (10, 15),
        (16, 25),
    ], "the masked command positions ride as spans"
    _, gloss_feed, gloss_spans = views[2]
    assert gloss_feed[5:17] == " " * 12, "the inner gloss pair is masked off the feed"
    assert gloss_feed[2] == "（" and gloss_feed[19] == "）", "the outer pair stays for the engine"
    assert prose_fix.merge_spans(gloss_spans) == [(5, 11), (12, 17)], (
        "the nested gloss positions ride; the pre-existing space yields no diff"
    )


def test_line_views_masks_list_marks_checkboxes_and_dates_like_the_gate() -> None:
    src = "- 列表项 甲　乙。\n- [x] 勾选项 丙　丁。\n基准日期 2026-12-21 收束。\n"
    views = prose_fix.line_views(src)
    _, list_feed, list_spans = views[0]
    assert list_feed[:2] == "  ", "the list mark is masked off the feed"
    _, checkbox_feed, _spans = views[1]
    assert checkbox_feed[:4] == "    ", "the checkbox mark is masked off the feed"
    _, date_feed, date_spans = views[2]
    assert date_feed[5:15] == " " * 10, "the date form is masked off the feed"
    assert (5, 15) in prose_fix.merge_spans(date_spans), "the date positions ride"


def test_rows_of_feeds_only_masked_cjk_lines_with_their_ids() -> None:
    views = [
        ("甲　乙", "甲　乙", []),
        ("english only", "english only", []),
        ("```\nfence\n```", "            ", [(0, 12)]),
    ]
    row_ids, rows = prose_fix.rows_of("a.md", views)
    assert list(row_ids) == ["a.md:1"]
    assert rows[0]["text"] == "甲　乙"
    assert rows[0]["target"] == "zh"


def test_apply_edits_rewrites_descending_and_verifies_the_pre_image() -> None:
    line = "甲　乙。。丙"
    edits = [
        {"rule": "r", "start": 3, "end": 5, "before": "。。", "after": "。"},
        {"rule": "r", "start": 1, "end": 2, "before": "　", "after": " "},
    ]
    assert prose_fix.apply_edits(line, edits) == "甲 乙。丙"
    drifted = [{"rule": "r", "start": 1, "end": 2, "before": "局", "after": "间"}]
    with pytest.raises(plumb_engine.EngineUnavailable):
        prose_fix.apply_edits(line, drifted)


FIX_BIN = textwrap.dedent(
    """\
    #!/usr/bin/env python3
    import json
    import sys
    for line in sys.stdin:
        if not line.strip():
            continue
        row = json.loads(line)
        text = row["text"]
        edits = []
        if len(text) > 4:
            edits.append(
                {"rule": "CUS-test", "start": 4, "end": 5,
                 "before": text[4], "after": "正"}
            )
        print(json.dumps({"id": row["id"], "text": text, "termination": "converged",
                          "rounds": 1, "edits": edits, "findings": []}, ensure_ascii=False))
    """
)


def write_fix_bin(target: str) -> str:
    with open(target, "w", encoding="utf-8") as handle:
        handle.write(FIX_BIN)
    mode = os.stat(target).st_mode
    os.chmod(target, mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    return target


def test_fix_batch_replays_answers_by_id_with_a_fake_binary(tmp_path: Path) -> None:
    binary = write_fix_bin(str(tmp_path / "plumb"))
    rows = [
        {"id": "a.md:1", "text": "第一行甲乙丙丁。", "opaque": [], "target": "zh"},
        {"id": "a.md:3", "text": "短行", "opaque": [], "target": "zh"},
    ]
    answers = prose_fix.fix_batch(binary, "repo_zh", rows)
    assert set(answers) == {"a.md:1", "a.md:3"}
    assert answers["a.md:1"]["edits"][0]["after"] == "正"
    assert answers["a.md:3"]["edits"] == [], "short rows carry no edits"


def test_fix_batch_closes_on_broken_protocol(tmp_path: Path) -> None:
    binary = tmp_path / "broken"
    binary.write_text("#!/usr/bin/env python3\nimport sys\nsys.exit(2)\n", encoding="utf-8")
    binary.chmod(binary.stat().st_mode | stat.S_IXUSR)
    with pytest.raises(plumb_engine.EngineUnavailable):
        prose_fix.fix_batch(
            str(binary),
            "repo_zh",
            [{"id": "a:1", "text": "甲乙丙丁戊", "opaque": [], "target": "zh"}],
        )


def test_rewrite_reports_edits_and_leftovers() -> None:
    views = [("甲乙丙丁戊", "甲乙丙丁戊", [])]
    answers = {
        "a.md:1": {
            "text": "甲乙丙正戊",
            "edits": [{"rule": "CUS-test", "start": 4, "end": 5, "before": "丁", "after": "正"}],
            "findings": [{"rule": "C1-008.character.period-halfwidth", "action": "按措辞改"}],
        }
    }
    report, leftovers = prose_fix.rewrite("a.md", views, answers, {"a.md:1": 0})
    assert report == ["  a.md 行 1: CUS-test: 丁 → 正"]
    assert leftovers == ["  a.md 行 1: C1-008.character.period-halfwidth 剩余（按措辞改）"], (
        "the leftover carries the file, line, rule and action wording"
    )


def test_rewrite_silences_baselined_norm_leftovers() -> None:
    views = [("甲乙丙丁戊", "甲乙丙丁戊", [])]
    answers = {
        "a.md:1": {
            "text": "甲乙丙丁戊",
            "edits": [],
            "findings": [
                {"rule": "C2-008.punctuation.dunhao-conjunction", "action": "按措辞改"},
                {"rule": "C1-008.character.period-halfwidth", "action": "按措辞改"},
            ],
        }
    }
    _report, leftovers = prose_fix.rewrite(
        ".github/pull_request_template.md", views, answers, {"a.md:1": 0}
    )
    joined = "\n".join(leftovers)
    assert "C2-008" not in joined, "the baselined norm stays silent like the gate"
    assert "C1-008" in joined, "the un-baselined finding rides"


def test_main_rewrites_files_and_dry_run_leaves_them_alone(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    binary = write_fix_bin(str(tmp_path / "plumb"))
    monkeypatch.setattr(plumb_engine, "resolve_binary", lambda *a, **k: binary)
    doc = tmp_path / "doc.md"
    doc.write_text("第一行甲乙丙丁。\n第二行甲乙丙丁。\n", encoding="utf-8")
    exit_code = prose_fix.main(["--paths", str(doc)])
    assert exit_code == prose_fix.EXIT_OK
    assert doc.read_text(encoding="utf-8") == "第一行甲正丙丁。\n第二行甲正丙丁。\n"
    out = capsys.readouterr().out
    assert "CUS-test: 乙 → 正" in out

    doc.write_text("第一行甲乙丙丁。\n", encoding="utf-8")
    exit_code = prose_fix.main(["--dry-run", "--paths", str(doc)])
    assert exit_code == prose_fix.EXIT_OK
    assert doc.read_text(encoding="utf-8") == "第一行甲乙丙丁。\n", "dry run never writes"
    out = capsys.readouterr().out
    assert "dry-run 未写回" in out


def test_main_closes_when_the_binary_is_missing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    def absent(repo_root: str | None = None) -> str:
        raise plumb_engine.EngineUnavailable("plumb binary not found")

    monkeypatch.setattr(plumb_engine, "resolve_binary", absent)
    assert prose_fix.main(["--paths", str(tmp_path / "doc.md")]) == prose_fix.EXIT_UNAVAILABLE
    assert "plumb binary not found" in capsys.readouterr().err


def test_json_round_trip_keeps_non_ascii_rows() -> None:
    row = {"id": "a.md:1", "text": "甲乙丙丁戊", "opaque": [], "target": "zh"}
    payload = json.dumps(row, ensure_ascii=False)
    assert json.loads(payload)["text"] == row["text"]
