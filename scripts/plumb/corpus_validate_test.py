"""语料校验器的单测：三道门的全绿面与逐门判罚面——覆盖（收满、收而不满、
豁免）、纯净（宿主带发现即红）、自洽（登记越界、期望文本非不动点、对抗样
本带发现）与样例集契约。语料由真实生成器配假引擎产出后按判罚面逐项篡改，
不手写大批夹具；判例正文不进断言，判罚用存在性与退出码断言。"""

from __future__ import annotations

import json
import os
from pathlib import Path

import corpus_validate
import pytest
from corpus_generate_test import MARKER, make_env, run_generator


def _read_lines(path: str) -> list[dict]:
    with open(path, encoding="utf-8") as handle:
        return [json.loads(line) for line in handle if line.strip()]


def _rewrite_line(path: str, index: int, mutate) -> None:
    rows = _read_lines(path)
    mutate(rows[index])
    with open(path, "w", encoding="utf-8") as handle:
        for row in rows:
            handle.write(json.dumps(row, ensure_ascii=False, sort_keys=True) + "\n")


def _validate(env: dict, corpus: str, extra: list[str]) -> int:
    return corpus_validate.main(
        [
            "--repo-root",
            env["root"],
            "--hosts",
            env["hosts"],
            "--bin",
            env["bin"],
            "--corpus",
            corpus,
            "--threshold",
            "5",
        ]
        + extra
    )


def test_all_gates_green_on_generated_corpus(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture
) -> None:
    env = make_env(tmp_path, monkeypatch)
    code, corpus = run_generator(env, tmp_path, [])
    assert code == 0
    assert _validate(env, corpus, []) == 0
    printed = capsys.readouterr().out
    assert "no profile targets language en" in printed, (
        "host languages without a profile are reported as skipped"
    )


def test_coverage_gate_goes_red_below_threshold(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    env = make_env(tmp_path, monkeypatch)
    code, corpus = run_generator(env, tmp_path, [])
    assert code == 0
    assert _validate(env, corpus, ["--threshold", "1000"]) == 1


def test_coverage_gate_goes_red_when_nothing_reaches_threshold(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    env = make_env(tmp_path, monkeypatch)
    code, corpus = run_generator(env, tmp_path, [])
    assert code == 0
    injected = os.path.join(corpus, "injected.jsonl")
    with open(injected, "w", encoding="utf-8"):
        pass
    assert _validate(env, corpus, []) == 1, (
        "a wholly empty corpus is a wholesale generation failure, not exemptions"
    )


def test_coverage_gate_lists_exemptions_while_staying_green(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture
) -> None:
    env = make_env(tmp_path, monkeypatch)
    quiet = os.path.join(
        env["root"], "crates", "gloss-plumb", "pack", "rules", "custom", "R3.custom.quiet.toml"
    )
    with open(quiet, "w", encoding="utf-8") as handle:
        handle.write(
            'id = "R3.custom.quiet"\nversion = 1\ntargets = ["zh"]\nscope = "field"\n'
            'status = "active"\nauto_fixable = true\n\n[[tests]]\nname = "正例"\n'
            'input = "安静的句子。"\nexpect = "安静的句子。"\n'
        )
    code, corpus = run_generator(env, tmp_path, [])
    assert code == 0
    assert _validate(env, corpus, []) == 0
    printed = capsys.readouterr().out
    assert "R3.custom.quiet" in printed, "the zero-collection rule is listed as exempt"


def test_non_object_line_is_unable_to_judge(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    env = make_env(tmp_path, monkeypatch)
    code, corpus = run_generator(env, tmp_path, [])
    assert code == 0
    injected = os.path.join(corpus, "injected.jsonl")
    with open(injected, "w", encoding="utf-8") as handle:
        handle.write("[1, 2]\n")
    assert _validate(env, corpus, []) == 3


def test_purity_gate_goes_red_on_dirty_host(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    env = make_env(tmp_path, monkeypatch)
    code, corpus = run_generator(env, tmp_path, [])
    assert code == 0
    dirty_hosts = str(tmp_path / "dirty_hosts.toml")
    with open(env["hosts"], encoding="utf-8") as handle:
        body = handle.read()
    body = body.replace(
        '"性能提升 30%，内存占用下降 12%。",',
        '"性能提升 30%，内存占用下降 12%。",\n  "这句带标记%s。",'.replace("%s", MARKER),
        1,
    )
    with open(dirty_hosts, "w", encoding="utf-8") as handle:
        handle.write(body)
    assert (
        corpus_validate.main(
            [
                "--repo-root",
                env["root"],
                "--hosts",
                dirty_hosts,
                "--bin",
                env["bin"],
                "--corpus",
                corpus,
                "--threshold",
                "5",
            ]
        )
        == 1
    )


def test_self_consistency_gate_goes_red_when_expect_text_still_fails(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    env = make_env(tmp_path, monkeypatch)
    code, corpus = run_generator(env, tmp_path, [])
    assert code == 0

    def append_marker(row: dict) -> None:
        row["expect_text"] = row["expect_text"] + MARKER

    _rewrite_line(os.path.join(corpus, "injected.jsonl"), 0, append_marker)
    assert _validate(env, corpus, []) == 1


def test_self_consistency_gate_goes_red_when_span_misses_the_hit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    env = make_env(tmp_path, monkeypatch)
    code, corpus = run_generator(env, tmp_path, [])
    assert code == 0

    def empty_span(row: dict) -> None:
        row["plant_start"] = 0
        row["plant_end"] = 0

    _rewrite_line(os.path.join(corpus, "injected.jsonl"), 0, empty_span)
    assert _validate(env, corpus, []) == 1


def test_self_consistency_gate_goes_red_on_flagged_adverse_sample(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    env = make_env(tmp_path, monkeypatch)
    code, corpus = run_generator(env, tmp_path, [])
    assert code == 0

    def plant_marker(row: dict) -> None:
        row["text"] = row["text"] + MARKER

    _rewrite_line(os.path.join(corpus, "adversarial.jsonl"), 0, plant_marker)
    assert _validate(env, corpus, []) == 1


def test_rewrite_pair_contract_goes_red_when_after_still_fails(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    env = make_env(tmp_path, monkeypatch)
    code, corpus = run_generator(env, tmp_path, [])
    assert code == 0

    def keep_before_as_after(row: dict) -> None:
        row["after"] = row["before"]

    _rewrite_line(os.path.join(corpus, "rewrite_samples.jsonl"), 0, keep_before_as_after)
    assert _validate(env, corpus, []) == 1


def test_missing_corpus_is_unable_to_judge(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    env = make_env(tmp_path, monkeypatch)
    assert _validate(env, str(tmp_path / "absent"), []) == 3
