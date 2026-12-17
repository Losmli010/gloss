"""语料生成器的单测：差分片段、嫁接与嵌入的构造面、引擎复验的判定、候选
收集与去重、样例集的建议排除、双次运行逐位一致（确定性）、缺省档案取包内
全部。引擎交互用假二进制替身——一个按标记字符回发现的小脚本，不起真实
引擎，不依赖构建产物；真实引擎的判定面由夜间配方压。"""

from __future__ import annotations

import json
import os
import stat
import textwrap
from pathlib import Path

import corpus_generate
import pytest

MARKER = "　"
FAKE_ENGINE = textwrap.dedent(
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
        index = text.find("%s")
        if index >= 0:
            findings.append(
                {
                    "rule": "R1.custom.mark",
                    "category": "character",
                    "start": index,
                    "end": index + 1,
                    "severity": "info",
                    "advisory": False,
                }
            )
        print(json.dumps({"id": row["id"], "findings": findings}))
    """
    % MARKER
)


def write_fake_engine(target: str, engine_text: str = FAKE_ENGINE) -> str:
    """假引擎落盘：按标记字符回发现的确定性行协议脚本，可执行。"""
    with open(target, "w", encoding="utf-8") as handle:
        handle.write(engine_text)
    mode = os.stat(target).st_mode
    os.chmod(target, mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    return target


def write_pack(root: str) -> None:
    """临时规范包：一条带两正例一反例的标记规则、一条试用规则，加一份中文
    档案（点名启用试用规则），形态与包内文件同构（只含装载面读取的字段）；
    正例的差分留出可嫁接的合规形（半角空格）。"""
    rules = os.path.join(root, "crates", "gloss-plumb", "pack", "rules", "custom")
    profiles = os.path.join(root, "crates", "gloss-plumb", "pack", "profiles")
    os.makedirs(rules)
    os.makedirs(profiles)
    with open(os.path.join(rules, "R1.custom.mark.toml"), "w", encoding="utf-8") as handle:
        handle.write(
            textwrap.dedent(
                """\
                id = "R1.custom.mark"
                version = 1
                name = "标记字符应删"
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
                name = "正例·标记字符"
                input = "性能提升　30%"
                expect = "性能提升 30%"

                [[tests]]
                name = "正例·标记字符另处"
                input = "内存占用　12%"
                expect = "内存占用 12%"

                [[tests]]
                name = "反例·没有标记字符"
                input = "干净的句子。"
                expect_no_change = true
                """
            )
        )
    with open(os.path.join(rules, "R2.custom.trial.toml"), "w", encoding="utf-8") as handle:
        handle.write(
            textwrap.dedent(
                """\
                id = "R2.custom.trial"
                version = 1
                name = "试用规则守洁净文本"
                category = "character"
                targets = ["zh"]
                scope = "field"
                status = "trial"
                severity = "info"
                authority = "E"
                confidence = 92
                auto_fixable = true

                [match]
                kind = "chars"

                [[tests]]
                name = "反例·试用规则"
                input = "干净的预算文本。"
                expect_no_change = true
                """
            )
        )
    with open(os.path.join(profiles, "pool_zh.toml"), "w", encoding="utf-8") as handle:
        handle.write(
            textwrap.dedent(
                """\
                id = "pool_zh"
                title = "测试档案"
                target = "zh"
                scopes = ["field"]

                [enables]
                "R2.custom.trial" = "试用"
                """
            )
        )


def write_hosts(root: str) -> str:
    """临时宿主句池：两句带缝可嵌句中，一句带半角空格可嫁接；英文池在册供
    校验器的无档案语言跳过提示取材。"""
    path = os.path.join(root, "host_sentences.toml")
    with open(path, "w", encoding="utf-8") as handle:
        handle.write(
            textwrap.dedent(
                """\
                [source]
                languages = ["zh", "en"]

                [zh]
                sentences = [
                  "评审组确认验收标准，随后进入下一项议程。",
                  "性能提升 30%，内存占用下降 12%。",
                  "结论以附录为准。",
                ]

                [en]
                sentences = ["The panel reviews the plan."]
                """
            )
        )
    return path


def make_env(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> dict:
    """临时仓：规范包加宿主句池加假引擎；定位相关环境变量清场，保证走显式
    路径。生成器与校验器的测试共用本入口。"""
    root = str(tmp_path)
    write_pack(root)
    hosts = write_hosts(root)
    bin_path = write_fake_engine(os.path.join(root, "fake-plumb"))
    monkeypatch.delenv("PLUMB_BIN", raising=False)
    monkeypatch.delenv("CARGO_TARGET_DIR", raising=False)
    return {"root": root, "hosts": hosts, "bin": bin_path}


def run_generator(env: dict, tmp_path: Path, extra: list[str]) -> tuple[int, str]:
    out = str(tmp_path / "corpus-out")
    code = corpus_generate.main(
        [
            "--repo-root",
            env["root"],
            "--hosts",
            env["hosts"],
            "--bin",
            env["bin"],
            "--out",
            out,
            "--attempts",
            "8",
        ]
        + extra
    )
    return code, out


def test_diff_fragments_splits_pair_replacement_into_two_spans() -> None:
    fragments = corpus_generate.diff_fragments('他说:"好的。"', "他说:“好的。”")
    assert fragments == [(3, 4, "“"), (7, 8, "”")]


def test_diff_fragments_yields_single_deletion_for_doubled_stop() -> None:
    fragments = corpus_generate.diff_fragments("写完了。。", "写完了。")
    assert fragments == [(4, 5, "")]


def test_diff_fragments_collapses_far_apart_texts_into_one_span() -> None:
    fragments = corpus_generate.diff_fragments("甲乙丙丁", "完全不同的结尾")
    assert len(fragments) == 1


def test_diff_fragments_returns_empty_for_identical_texts() -> None:
    assert corpus_generate.diff_fragments("一致文本", "一致文本") == []


def test_embed_candidate_places_at_seam_and_edges() -> None:
    host = "评审组确认验收标准，随后进入下一项议程。"
    prepend = corpus_generate.embed_candidate(host, "甲", "prepend")
    append = corpus_generate.embed_candidate(host, "甲", "append")
    middle = corpus_generate.embed_candidate(host, "甲", "middle")
    assert prepend == ("甲" + host, 0, 1)
    assert append == (host + "甲", len(host), len(host) + 1)
    assert middle is not None
    text, start, end = middle
    assert text[start:end] == "甲"
    assert text[:start].endswith("，")


def test_embed_candidate_gives_up_middle_without_seam() -> None:
    assert corpus_generate.embed_candidate("结论以附录为准。", "甲", "middle") is None


def test_graft_candidate_replaces_each_compliant_form_in_order() -> None:
    fragments = [(3, 4, "“"), (7, 8, "”")]
    built = corpus_generate.graft_candidate_with("他说:“答案。”", fragments, ['"', '"'])
    assert built is not None
    text, spans = built
    assert text == '他说:"答案。"'
    assert text[spans[0][0] : spans[0][1]] == '"'
    assert text[spans[1][0] : spans[1][1]] == '"'


def test_graft_candidate_gives_up_on_missing_or_empty_compliant() -> None:
    fragments = [(3, 4, "“"), (7, 8, "”")]
    assert corpus_generate.graft_candidate_with("没有合规形", fragments, ['"', '"']) is None
    assert corpus_generate.graft_candidate_with("宿主", [(0, 1, "")], [""]) is None


def test_verify_sample_enforces_registration_and_fixed_point() -> None:
    sample = {"kind": "embed", "rule": "R1.custom.mark", "plant_start": 2, "plant_end": 3}
    hit = [{"rule": "R1.custom.mark", "start": 2, "end": 3}]
    assert corpus_generate.verify_sample(sample, hit, hit, [])
    foreign = [{"rule": "R2.other", "start": 2, "end": 3}]
    assert not corpus_generate.verify_sample(sample, foreign, foreign, [])
    distant = [{"rule": "R1.custom.mark", "start": 9, "end": 10}]
    assert not corpus_generate.verify_sample(sample, distant, distant, [])
    assert not corpus_generate.verify_sample(sample, [], [], [])
    assert not corpus_generate.verify_sample(sample, hit, hit, [{"rule": "R1.custom.mark"}])
    adverse = {"kind": "adverse", "rule": "R1.custom.mark"}
    assert corpus_generate.verify_sample(adverse, [], [], [])
    assert not corpus_generate.verify_sample(adverse, hit, hit, [])


def test_verify_sample_rejects_divergent_repeat() -> None:
    sample = {"kind": "embed", "rule": "R1.custom.mark", "plant_start": 0, "plant_end": 1}
    hit = [{"rule": "R1.custom.mark", "start": 0, "end": 1}]
    other = [
        {"rule": "R1.custom.mark", "start": 0, "end": 1},
        {"rule": "R1.custom.mark", "start": 5, "end": 6},
    ]
    assert not corpus_generate.verify_sample(sample, hit, other, [])


def test_run_collects_samples_and_rewrite_pairs(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    env = make_env(tmp_path, monkeypatch)
    code, out = run_generator(env, tmp_path, [])
    assert code == 0
    injected = _read_jsonl(os.path.join(out, "injected.jsonl"))
    adverse = _read_jsonl(os.path.join(out, "adversarial.jsonl"))
    rewrite = _read_jsonl(os.path.join(out, "rewrite_samples.jsonl"))
    assert injected and adverse and rewrite
    assert all(row["rule"] in ("R1.custom.mark", "R2.custom.trial") for row in injected + adverse)
    assert all(row["kind"] != "adverse" for row in injected)
    assert all(row["kind"] == "adverse" for row in adverse)
    assert all(row["expect_text"] == row["text"] for row in adverse)
    assert any(row["kind"] == "graft" for row in injected)
    assert any("性能提升　30%" in row["text"] for row in injected), "first case has samples"
    assert any("内存占用　12%" in row["text"] for row in injected), "second case has samples"
    trial_rows = [row for row in adverse if row["rule"] == "R2.custom.trial"]
    assert trial_rows, "trial rule in face still gets adverse samples"
    pair = rewrite[0]
    assert pair["rule"] == "R1.custom.mark"
    assert MARKER in pair["before"]
    assert MARKER not in pair["after"]
    coverage = json.load(open(os.path.join(out, "coverage.json"), encoding="utf-8"))
    r1_rows = [row for row in injected if row["rule"] == "R1.custom.mark"]
    assert coverage["pool_zh"]["R1.custom.mark"]["collected"] == len(r1_rows)


def test_run_rotates_adverse_positions_across_attempts(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    env = make_env(tmp_path, monkeypatch)
    code, out = run_generator(env, tmp_path, [])
    assert code == 0
    adverse = _read_jsonl(os.path.join(out, "adversarial.jsonl"))
    planted = [row for row in adverse if row["rule"] == "R1.custom.mark"]
    assert planted
    assert any(not row["text"].startswith("干净的句子。") for row in planted), (
        "middle and append positions are sampled, not only prepend"
    )


def test_run_excludes_trial_rules_from_rewrite(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    env = make_env(tmp_path, monkeypatch)
    code, out = run_generator(env, tmp_path, [])
    assert code == 0
    rewrite = _read_jsonl(os.path.join(out, "rewrite_samples.jsonl"))
    assert rewrite
    assert all(pair["rule"] == "R1.custom.mark" for pair in rewrite), (
        "trial rules never enter the rewrite sample set even when enabled"
    )


def test_run_excludes_advisory_hits_from_rewrite(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    env = make_env(tmp_path, monkeypatch)
    advisory = os.path.join(tmp_path, "advisory-plumb")
    write_fake_engine(advisory, FAKE_ENGINE.replace('"advisory": False', '"advisory": True'))
    env["bin"] = advisory
    code, out = run_generator(env, tmp_path, [])
    assert code == 0
    injected = _read_jsonl(os.path.join(out, "injected.jsonl"))
    assert injected, "advisory hits still verify as samples"
    assert _read_jsonl(os.path.join(out, "rewrite_samples.jsonl")) == [], (
        "advisory hits never enter the rewrite sample set"
    )


def test_run_is_deterministic_across_runs(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    env = make_env(tmp_path, monkeypatch)
    outputs = []
    for _shift in ("a", "b"):
        code, out = run_generator(env, tmp_path, [])
        assert code == 0
        with open(os.path.join(out, "injected.jsonl"), encoding="utf-8") as handle:
            outputs.append(handle.read())
    assert outputs[0] == outputs[1]


def test_run_excludes_advised_rules_from_rewrite(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    env = make_env(tmp_path, monkeypatch)
    profile = os.path.join(env["root"], "crates", "gloss-plumb", "pack", "profiles", "pool_zh.toml")
    with open(profile, "a", encoding="utf-8") as handle:
        handle.write('\n[advises]\n"R1.custom.mark" = "先按引导判断"\n')
    code, out = run_generator(env, tmp_path, [])
    assert code == 0
    assert _read_jsonl(os.path.join(out, "rewrite_samples.jsonl")) == []
    assert _read_jsonl(os.path.join(out, "injected.jsonl"))


def test_run_rejects_when_engine_never_agrees(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    env = make_env(tmp_path, monkeypatch)
    foreign = os.path.join(tmp_path, "foreign-plumb")
    write_fake_engine(
        foreign, FAKE_ENGINE.replace('"rule": "R1.custom.mark"', '"rule": "R9.foreign"')
    )
    saved = env["bin"]
    env["bin"] = foreign
    code, out = run_generator(env, tmp_path, [])
    env["bin"] = saved
    assert code == 0
    assert _read_jsonl(os.path.join(out, "injected.jsonl")) == []
    assert _read_jsonl(os.path.join(out, "rewrite_samples.jsonl")) == []
    assert _read_jsonl(os.path.join(out, "adversarial.jsonl"))


def test_run_defaults_to_every_profile_in_the_pack(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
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
    code, out = run_generator(env, tmp_path, [])
    assert code == 0, "缺省档案取包内全部，多档案不归用法错"
    with open(os.path.join(out, "injected.jsonl"), encoding="utf-8") as handle:
        assert handle.read(), "缺省面内仍产样本"


def test_coverage_manifest_records_cross_rule_rejections(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    env = make_env(tmp_path, monkeypatch)
    collide = textwrap.dedent(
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
            index = text.find("%s")
            if index >= 0:
                findings.append(
                    {
                        "rule": "R1.custom.mark",
                        "category": "character",
                        "start": index,
                        "end": index + 1,
                        "severity": "info",
                        "advisory": False,
                    }
                )
            findings.append(
                {
                    "rule": "R9.foreign",
                    "category": "character",
                    "start": 0,
                    "end": 1,
                    "severity": "info",
                    "advisory": False,
                }
            )
            print(json.dumps({"id": row["id"], "findings": findings}))
        """
        % MARKER
    )
    foreign = os.path.join(tmp_path, "collide-plumb")
    write_fake_engine(foreign, collide)
    saved = env["bin"]
    env["bin"] = foreign
    code, out = run_generator(env, tmp_path, [])
    env["bin"] = saved
    assert code == 0
    with open(os.path.join(out, "coverage.json"), encoding="utf-8") as handle:
        coverage = json.load(handle)
    entry = coverage["pool_zh"]["R1.custom.mark"]
    assert entry["rejected_cross_rule"] >= 1, (
        "本规则命中在场、期望文本只余外来诊断的拒收归碰撞：%s" % entry
    )


def test_coverage_manifest_records_text_level_collisions(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    env = make_env(tmp_path, monkeypatch)
    cofire = textwrap.dedent(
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
            index = text.find("%s")
            if index >= 0:
                findings.append(
                    {
                        "rule": "R1.custom.mark",
                        "category": "character",
                        "start": index,
                        "end": index + 1,
                        "severity": "info",
                        "advisory": False,
                    }
                )
                findings.append(
                    {
                        "rule": "R9.foreign",
                        "category": "character",
                        "start": index,
                        "end": index + 1,
                        "severity": "info",
                        "advisory": False,
                    }
                )
            print(json.dumps({"id": row["id"], "findings": findings}))
        """
        % MARKER
    )
    fake = os.path.join(tmp_path, "cofire-plumb")
    write_fake_engine(fake, cofire)
    saved = env["bin"]
    env["bin"] = fake
    code, out = run_generator(env, tmp_path, [])
    env["bin"] = saved
    assert code == 0
    with open(os.path.join(out, "coverage.json"), encoding="utf-8") as handle:
        coverage = json.load(handle)
    entry = coverage["pool_zh"]["R1.custom.mark"]
    assert entry["rejected_cross_rule"] >= 1, (
        "邻规则只在错误形上连带产出、期望文本已是全规则不动点的拒收归碰撞：%s" % entry
    )


def test_run_reports_unknown_profile(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    env = make_env(tmp_path, monkeypatch)
    code, _out = run_generator(env, tmp_path, ["--profile", "absent_profile"])
    assert code == 2


def _read_jsonl(path: str) -> list[dict]:
    with open(path, encoding="utf-8") as handle:
        return [json.loads(line) for line in handle if line.strip()]
