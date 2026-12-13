"""规范包与宿主句池装载的单测：规则文件的字段面与排序、用例缺名的拒收、
目录缺席的拒收、档案启用面的求法（目标语言与作用面相交、停用与试用点名、
建议点名单列）、宿主句池的语言映射与换行拒收。全部用临时目录的假仓夹具。"""

from __future__ import annotations

import os
import textwrap
from pathlib import Path

import pack_sources
import pytest


def write_rule(root: str, name: str, body: str) -> str:
    rules = os.path.join(root, "crates", "gloss-plumb", "pack", "rules", "custom")
    os.makedirs(rules, exist_ok=True)
    path = os.path.join(rules, name)
    with open(path, "w", encoding="utf-8") as handle:
        handle.write(textwrap.dedent(body))
    return path


def write_profile(root: str, name: str, body: str) -> str:
    profiles = os.path.join(root, "crates", "gloss-plumb", "pack", "profiles")
    os.makedirs(profiles, exist_ok=True)
    path = os.path.join(profiles, name)
    with open(path, "w", encoding="utf-8") as handle:
        handle.write(textwrap.dedent(body))
    return path


def write_host_pool(root: str, body: str) -> str:
    path = os.path.join(root, "hosts.toml")
    with open(path, "w", encoding="utf-8") as handle:
        handle.write(textwrap.dedent(body))
    return path


RULE_BODY = """\
    id = "R1.custom.mark"
    version = 1
    targets = ["zh"]
    scope = "field"
    status = "active"
    auto_fixable = true

    [[tests]]
    name = "正例"
    input = "甲"
    expect = "乙"

    [[tests]]
    name = "反例"
    input = "丙"
    expect_no_change = true
"""


def test_load_rules_reads_fields_and_sorts_by_id(tmp_path: Path) -> None:
    root = str(tmp_path)
    write_rule(root, "R1.custom.mark.toml", RULE_BODY)
    write_rule(root, "R0.custom.aaa.toml", RULE_BODY.replace("R1.custom.mark", "R0.custom.aaa"))
    rules = pack_sources.load_rules(root)
    assert [rule["id"] for rule in rules] == ["R0.custom.aaa", "R1.custom.mark"]
    first = rules[1]
    assert first["targets"] == ["zh"]
    assert first["scope"] == "field"
    assert first["status"] == "active"
    assert first["auto_fixable"] is True
    assert [case["name"] for case in first["cases"]] == ["正例", "反例"]
    assert first["cases"][0]["expect"] == "乙"
    assert first["cases"][1]["expect"] is None


def test_load_rules_rejects_nameless_case(tmp_path: Path) -> None:
    root = str(tmp_path)
    write_rule(root, "R1.custom.mark.toml", RULE_BODY.replace('name = "反例"', ""))
    with pytest.raises(pack_sources.PackError) as raised:
        pack_sources.load_rules(root)
    assert "nameless" in str(raised.value)


def test_load_rules_rejects_missing_pack_directory(tmp_path: Path) -> None:
    with pytest.raises(pack_sources.PackError) as raised:
        pack_sources.load_rules(str(tmp_path))
    assert "missing" in str(raised.value)


def test_load_profiles_computes_enabled_and_advised_faces(tmp_path: Path) -> None:
    root = str(tmp_path)
    write_rule(root, "R1.custom.mark.toml", RULE_BODY)
    write_rule(
        root,
        "R2.custom.trial.toml",
        RULE_BODY.replace("R1.custom.mark", "R2.custom.trial")
        .replace('status = "active"', 'status = "trial"')
        .replace('scope = "field"', 'scope = "document"'),
    )
    write_profile(
        root,
        "pool_zh.toml",
        """\
        id = "pool_zh"
        target = "zh"
        scopes = ["field", "document"]

        [disables]
        "R2.custom.trial" = "停用"

        [advises]
        "R1.custom.mark" = "建议"
        """,
    )
    profiles = pack_sources.load_profiles(root)
    assert len(profiles) == 1
    profile = profiles[0]
    assert profile["enabled"] == []
    assert profile["advised"] == ["R1.custom.mark"]


def test_load_profiles_include_trial_rules_only_when_named(tmp_path: Path) -> None:
    root = str(tmp_path)
    write_rule(root, "R1.custom.mark.toml", RULE_BODY)
    write_rule(
        root,
        "R2.custom.trial.toml",
        RULE_BODY.replace("R1.custom.mark", "R2.custom.trial").replace(
            'status = "active"', 'status = "trial"'
        ),
    )
    write_profile(
        root,
        "pool_zh.toml",
        """\
        id = "pool_zh"
        target = "zh"
        scopes = ["field"]

        [enables]
        "R2.custom.trial" = "试用"
        """,
    )
    profile = pack_sources.load_profiles(root)[0]
    assert sorted(profile["enabled"]) == ["R1.custom.mark", "R2.custom.trial"]


def test_load_profiles_exclude_target_mismatch(tmp_path: Path) -> None:
    root = str(tmp_path)
    write_rule(root, "R1.custom.mark.toml", RULE_BODY)
    write_profile(
        root,
        "pool_en.toml",
        """\
        id = "pool_en"
        target = "en"
        scopes = ["field"]
        """,
    )
    profile = pack_sources.load_profiles(root)[0]
    assert profile["enabled"] == []
    assert profile["advised"] == []


def test_load_hosts_reads_language_pools(tmp_path: Path) -> None:
    path = write_host_pool(
        str(tmp_path),
        """\
        [source]
        languages = ["zh", "en"]

        [zh]
        sentences = ["甲句。", "乙句。"]

        [en]
        sentences = ["First one.", "Second one."]
        """,
    )
    pools = pack_sources.load_hosts(path)
    assert pools == {"zh": ["甲句。", "乙句。"], "en": ["First one.", "Second one."]}


def test_load_hosts_rejects_empty_pool(tmp_path: Path) -> None:
    path = write_host_pool(
        str(tmp_path),
        """\
        [source]
        languages = ["zh"]

        [zh]
        sentences = []
        """,
    )
    with pytest.raises(pack_sources.PackError) as raised:
        pack_sources.load_hosts(path)
    assert "no sentences" in str(raised.value)


def test_load_hosts_rejects_sentence_with_line_break(tmp_path: Path) -> None:
    path = write_host_pool(
        str(tmp_path),
        """\
        [source]
        languages = ["zh"]

        [zh]
        sentences = ["带换行的句子。\\n第二行"]
        """,
    )
    with pytest.raises(pack_sources.PackError) as raised:
        pack_sources.load_hosts(path)
    assert "line break" in str(raised.value)


def test_load_hosts_rejects_missing_languages(tmp_path: Path) -> None:
    path = write_host_pool(
        str(tmp_path),
        """\
        [source]
        languages = []
        """,
    )
    with pytest.raises(pack_sources.PackError) as raised:
        pack_sources.load_hosts(path)
    assert "no languages" in str(raised.value)
