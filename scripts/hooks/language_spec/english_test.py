"""英文区适配器的单测：会话两相的守界（未开即登记、未闭即解析、会话不嵌
套）、规则号到门禁标识的映射表（键是包内真实规则号、设计 6.3 的英文区来源
逐条在场、表外折入提示级）、引擎发现到门禁条目的折算（标识与警告通道随映
射、证据随跨度、同行同通道折叠）、只报引号的警告通道、提示级基线过滤与引
擎缺席的失败关闭。引擎交互用可执行的行协议替身，不起真实引擎；判定语义归
规范包的规则用例与全仓散文对拍，本件只锁适配器机制。"""

from __future__ import annotations

import json
import os
import stat
import textwrap
from pathlib import Path

import gate_report
import plumb_engine
import prose_norm
import pytest

from language_spec import english


def write_stub_bin(target: str, body: str) -> str:
    """可执行的行协议替身落盘：正文决定吃进什么、回什么、什么退出码。"""
    with open(target, "w", encoding="utf-8") as handle:
        handle.write(body)
    mode = os.stat(target).st_mode
    os.chmod(target, mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    return target


def stub_echoing(findings_for: str) -> str:
    """按输入正文原样回发现清单的替身脚本：发现清单由测试以 JSON 注入。"""
    return textwrap.dedent(
        """\
        #!/usr/bin/env python3
        import json
        import sys
        for line in sys.stdin:
            if not line.strip():
                continue
            row = json.loads(line)
            print(json.dumps({"id": row["id"], "findings": %s}))
        """
        % findings_for
    )


# ---- 会话两相守界 ----


def test_zone_problems_outside_session_fails_closed() -> None:
    with pytest.raises(RuntimeError):
        english.english_zone_problems("t", 1, "pure english", "SAFETY comment")


def test_flush_outside_session_fails_closed() -> None:
    with pytest.raises(RuntimeError):
        english.flush_pending()


def test_nested_session_fails_closed() -> None:
    with english.engine_session():
        with pytest.raises(RuntimeError):
            english.engine_session().__enter__()


def test_empty_body_registers_nothing() -> None:
    with english.engine_session():
        assert english.english_zone_problems("t", 1, "   \n", "SAFETY comment") == []
        assert english.flush_pending() == []


# ---- 映射表 ----


def _pack_rule_ids() -> set[str]:
    root = Path(__file__).resolve().parents[3]
    rules = root / "crates" / "gloss-plumb" / "pack" / "rules"
    return {
        line.split("=", 1)[1].strip().strip('"')
        for file in rules.rglob("*.toml")
        for line in file.read_text(encoding="utf-8").splitlines()
        if line.startswith("id = ")
    }


def test_mapping_keys_are_real_pack_rules() -> None:
    unknown = set(english.RULE_TO_GATE) - _pack_rule_ids()
    assert unknown == set()


def test_mapping_carries_the_design_table_sources() -> None:
    assert english.RULE_TO_GATE["C5-035.mixed.hanzi-residue"] == english.RULE_PROSE_ENGLISH
    assert english.RULE_TO_GATE["C1-014.character.fullwidth-letter"] == english.RULE_PROSE_ENGLISH
    assert english.RULE_TO_GATE["C5-036.mixed.cn-punct-halfwidth"] == english.RULE_PROSE_ENGLISH
    assert english.RULE_TO_GATE["CUS-001.custom.allow-complement"] == english.RULE_PROSE_ENGLISH
    assert (
        english.RULE_TO_GATE["CUS-010.custom.paren-unclosed-halfwidth"]
        == english.RULE_PROSE_ENGLISH
    )
    for quote in ("C2-022.punctuation.quote-straight", "C2-060.punctuation.corner-quote"):
        assert english.RULE_TO_GATE[quote] == english.RULE_PROSE_ENGLISH
        assert quote in english.ADVISED_RULES


def test_unmapped_rules_fold_into_prose_norm() -> None:
    assert english.RULE_TO_GATE.get("C2-002.punctuation.period-run") is None
    assert english.RULE_TO_GATE.get("CUS-002.custom.script-run-other") is None


# ---- 折算与折叠 ----


def test_translate_maps_identifiers_and_channels(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    stub = write_stub_bin(
        str(tmp_path / "plumb-stub"),
        stub_echoing(
            json.dumps(
                [
                    {"rule": "C5-035.mixed.hanzi-residue", "start": 6, "end": 10},
                    {"rule": "C2-002.punctuation.period-run", "start": 10, "end": 12},
                ]
            )
        ),
    )
    monkeypatch.setenv("PLUMB_BIN", stub)
    with english.engine_session():
        english.english_zone_problems("t", 3, "guard 字段访问 with a quote", "SAFETY comment")
        findings = english.flush_pending()
    assert [f.rule for f in findings] == ["PROSE-ENGLISH", "PROSE-NORM"]
    assert [f.advisory for f in findings] == [False, True]
    assert findings[0].path == "t" and findings[0].line == 3
    assert findings[0].evidence == "字段访问"


def test_quote_findings_ride_the_warning_channel_with_the_curly_guide(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    stub = write_stub_bin(
        str(tmp_path / "plumb-stub"),
        stub_echoing(
            json.dumps(
                [
                    {"rule": "C2-060.punctuation.corner-quote", "start": 0, "end": 1},
                    {"rule": "C1-015.character.fullwidth-digit", "start": 5, "end": 6},
                ]
            )
        ),
    )
    monkeypatch.setenv("PLUMB_BIN", stub)
    with english.engine_session():
        english.english_zone_problems("t", 1, "「x」 and ｌine", "SAFETY comment")
        findings = english.flush_pending()
    assert [f.advisory for f in findings] == [True, False]
    assert findings[0].remedy == english.QUOTE_REMEDY
    assert findings[1].remedy == english.ENGLISH_REMEDY


def test_same_line_same_channel_collapses(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    stub = write_stub_bin(
        str(tmp_path / "plumb-stub"),
        stub_echoing(
            json.dumps(
                [
                    {"rule": "CUS-001.custom.allow-complement", "start": 4, "end": 5},
                    {"rule": "CUS-001.custom.allow-complement", "start": 6, "end": 7},
                    {"rule": "C5-036.mixed.cn-punct-halfwidth", "start": 12, "end": 13},
                ]
            )
        ),
    )
    monkeypatch.setenv("PLUMB_BIN", stub)
    with english.engine_session():
        english.english_zone_problems("t", 1, "mark〖a〗 and ，here", "SAFETY comment")
        findings = english.flush_pending()
    assert len(findings) == 1
    assert findings[0].rule == "PROSE-ENGLISH"
    assert findings[0].evidence == "〖"


def test_baseline_suppresses_registered_and_reports_excess(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    stub = write_stub_bin(
        str(tmp_path / "plumb-stub"),
        stub_echoing(
            json.dumps(
                [
                    {"rule": "C2-002.punctuation.period-run", "start": 0, "end": 2},
                    {"rule": "C2-002.punctuation.period-run", "start": 4, "end": 6},
                ]
            )
        ),
    )
    monkeypatch.setenv("PLUMB_BIN", stub)
    entries = [
        prose_norm.Entry(
            path="t",
            rule="C2-002.punctuation.period-run",
            max=1,
            registered="2026-12-18",
        )
    ]
    monkeypatch.setattr(prose_norm, "load", lambda: entries)
    with english.engine_session():
        english.english_zone_problems("t", 1, "dots。。 in english", "SAFETY comment")
        findings = english.flush_pending()
    assert [f.rule for f in findings] == ["PROSE-NORM"]
    assert findings[0].advisory is True


def test_custom_remedy_rides_message(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    stub = write_stub_bin(
        str(tmp_path / "plumb-stub"),
        stub_echoing(json.dumps([{"rule": "C5-035.mixed.hanzi-residue", "start": 0, "end": 2}])),
    )
    monkeypatch.setenv("PLUMB_BIN", stub)
    with english.engine_session():
        english.english_zone_problems(
            "t", 1, "英文 line", "prompt line", "rewrite the whole line in English"
        )
        findings = english.flush_pending()
    assert findings[0].remedy == "rewrite the whole line in English"
    assert "prompt line must be pure English" in findings[0].message


# ---- 失败关闭 ----


def test_engine_unavailable_fails_closed(monkeypatch: pytest.MonkeyPatch) -> None:
    def absent(repo_root: str | None = None) -> str:
        raise plumb_engine.EngineUnavailable("plumb binary not found (fixture)")

    monkeypatch.setattr(plumb_engine, "resolve_binary", absent)
    with english.engine_session():
        english.english_zone_problems("t", 1, "chinese 正文 here", "SAFETY comment")
        with pytest.raises(SystemExit) as exc:
            english.flush_pending()
    assert exc.value.code == gate_report.EXIT_INFRA
