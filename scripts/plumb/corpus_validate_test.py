"""语料校验器的单测：三道门的全绿面与逐门判罚面——覆盖（收满、收而不满、
豁免）、纯净（宿主带发现即红）、自洽（登记越界、期望文本非不动点、对抗样
本带发现）与样例集契约。语料由真实生成器配假引擎产出后按判罚面逐项篡改，
不手写大批夹具；判例正文不进断言，判罚用存在性与退出码断言。"""

from __future__ import annotations

import json
import os
import textwrap
from pathlib import Path

import corpus_validate
import pytest
from corpus_generate_test import MARKER, make_env, run_generator, write_fake_engine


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


def _write_corpus(corpus: str, injected: list[dict], coverage: dict) -> None:
    """手写小语料：注入行加覆盖清单（对抗与改写样例置空），供覆盖门的逐
    边界判罚；行形态与生成器同构，种植跨度落在文本内。"""
    os.makedirs(corpus, exist_ok=True)
    with open(os.path.join(corpus, corpus_validate.INJECTED_FILE), "w", encoding="utf-8") as handle:
        for row in injected:
            handle.write(json.dumps(row, ensure_ascii=False, sort_keys=True) + "\n")
    for name in (corpus_validate.ADVERSARIAL_FILE, corpus_validate.REWRITE_FILE):
        open(os.path.join(corpus, name), "w").close()
    with open(os.path.join(corpus, corpus_validate.COVERAGE_FILE), "w", encoding="utf-8") as handle:
        json.dump(coverage, handle, ensure_ascii=False)


SECOND_RULE = "R3.custom.extra"
SECOND_MARKER = "\u00b7"


def _add_second_rule(env: dict) -> None:
    """包内补一条第二规则（带正例，收满门槛用）：规则文件只含装载面字段，
    假引擎按第二标记字符回它的发现。"""
    rules = os.path.join(env["root"], "crates", "gloss-plumb", "pack", "rules", "custom")
    with open(os.path.join(rules, SECOND_RULE + ".toml"), "w", encoding="utf-8") as handle:
        handle.write(
            textwrap.dedent(
                """\
                id = "%s"
                version = 1
                name = "第二规则收满门槛用"
                category = "character"
                targets = ["zh"]
                scope = "field"
                status = "active"
                severity = "info"
                authority = "E"
                confidence = 92
                auto_fixable = true

                [match]
                kind = "chars"

                [emit]
                replacement = " "

                [[tests]]
                name = "正例·第二标记"
                input = "结论以附录为准·又一处。"
                expect = "结论以附录为准 又一处。"
                """
                % SECOND_RULE
            )
        )


def _sample(rule: str, marker: str, count: int) -> list[dict]:
    """注入样本行：正文带规则各自的标记字符（假引擎按它回发现），期望文本
    洁净。"""
    rows = []
    for index in range(count):
        head = "评审组确认验收标准，随后进入下一项议程。%d" % index
        planted = head + "性能提升" + marker + "30%"
        rows.append(
            {
                "rule": rule,
                "kind": "embed",
                "target": "zh",
                "profile": "pool_zh",
                "text": planted,
                "expect_text": head + "性能提升 30%",
                "plant_start": len(head) + len("性能提升"),
                "plant_end": len(planted),
            }
        )
    return rows


def _two_marker_engine() -> str:
    """假引擎：按两个标记字符分别回两条规则的发现，行协议与真实引擎同构。"""
    return textwrap.dedent(
        """\
        #!/usr/bin/env python3
        import json
        import sys
        for line in sys.stdin:
            if not line.strip():
                continue
            row = json.loads(line)
            text = row["text"]
            findings = []
            for rule, marker in (("R1.custom.mark", %r), (%r, %r)):
                index = text.find(marker)
                if index >= 0:
                    findings.append(
                        {
                            "rule": rule,
                            "category": "character",
                            "start": index,
                            "end": index + 1,
                            "severity": "info",
                            "advisory": False,
                        }
                    )
            print(json.dumps({"id": row["id"], "findings": findings}))
        """
        % ("　", SECOND_RULE, SECOND_MARKER)
    )


def test_collision_exemption_covers_partial_collection(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture
) -> None:
    env = make_env(tmp_path, monkeypatch)
    _add_second_rule(env)
    fake = os.path.join(tmp_path, "two-marker-plumb")
    write_fake_engine(fake, _two_marker_engine())
    env["bin"] = fake
    corpus = str(tmp_path / "corpus")
    _write_corpus(
        corpus,
        _sample("R1.custom.mark", "　", 2) + _sample(SECOND_RULE, SECOND_MARKER, 5),
        {"pool_zh": {"R1.custom.mark": {"rejected_cross_rule": 9, "rejected_other": 0}}},
    )
    assert _validate(env, corpus, []) == 0, "碰撞拒收达门槛且无非碰撞混入，豁免成立"
    printed = capsys.readouterr().out
    assert "collision exempt rule R1.custom.mark" in printed, printed


def test_partial_collection_without_collisions_stays_red(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    env = make_env(tmp_path, monkeypatch)
    _add_second_rule(env)
    fake = os.path.join(tmp_path, "two-marker-plumb")
    write_fake_engine(fake, _two_marker_engine())
    env["bin"] = fake
    corpus = str(tmp_path / "corpus")
    _write_corpus(
        corpus,
        _sample("R1.custom.mark", "　", 2) + _sample(SECOND_RULE, SECOND_MARKER, 5),
        {"pool_zh": {"R1.custom.mark": {"rejected_cross_rule": 0, "rejected_other": 3}}},
    )
    assert _validate(env, corpus, []) == 1, "命中缺失的收不满照红，豁免不得蒙混"


def test_mixed_rejections_block_the_collision_exemption(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    env = make_env(tmp_path, monkeypatch)
    _add_second_rule(env)
    fake = os.path.join(tmp_path, "two-marker-plumb")
    write_fake_engine(fake, _two_marker_engine())
    env["bin"] = fake
    corpus = str(tmp_path / "corpus")
    _write_corpus(
        corpus,
        _sample("R1.custom.mark", "　", 2) + _sample(SECOND_RULE, SECOND_MARKER, 5),
        {"pool_zh": {"R1.custom.mark": {"rejected_cross_rule": 9, "rejected_other": 1}}},
    )
    assert _validate(env, corpus, []) == 1, "非碰撞缘由混入即红，豁免要求拒收全部归因"


def test_wholesale_zero_collection_stays_red(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    env = make_env(tmp_path, monkeypatch)
    corpus = str(tmp_path / "corpus")
    _write_corpus(
        corpus,
        [],
        {"pool_zh": {"R1.custom.mark": {"rejected_cross_rule": 0, "rejected_other": 0}}},
    )
    assert _validate(env, corpus, []) == 1, "面内零达标即红，收零豁免不得蒙混整体失效"


def test_all_gates_green_across_profiles_by_default(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture
) -> None:
    env = make_env(tmp_path, monkeypatch)
    profiles = os.path.join(env["root"], "crates", "gloss-plumb", "pack", "profiles")
    with open(os.path.join(profiles, "pool_en.toml"), "w", encoding="utf-8") as handle:
        handle.write(
            textwrap.dedent(
                """\
                id = "pool_en"
                title = "英文测试档案"
                target = "en"
                scopes = ["field"]
                """
            )
        )
    code, corpus = run_generator(env, tmp_path, [])
    assert code == 0
    assert _validate(env, corpus, []) == 0, "缺省档案下三道门逐档案判定，多档案不红"
    printed = capsys.readouterr().out
    assert "profile pool_en" in printed, "英文档案进了缺省判定面：%s" % printed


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
