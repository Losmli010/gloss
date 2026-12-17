"""中文区适配器的单测：会话两相的守界（未开即登记、未闭即解析、会话不嵌
套）、表面策略掩蔽（指令段与可运行命令段整段掩蔽、段缘修剪字符掩蔽、嵌
套注记掩蔽、分隔符与换行保留、逐位对齐）、规则号到门禁标识的映射表（键是
包内真实规则号、设计样例的八条核心来源逐条在场、表外折入提示级）、引擎
发现到门禁条目的折算（标识与警告通道随映射、证据随跨度、同段同标识折叠）、
提示级基线过滤（上限之内静默、多出照报）与引擎缺席的失败关闭。引擎交互用
可执行的行协议替身，不起真实引擎；判定语义归规范包的规则用例与全仓散文
对拍，本件只锁适配器机制。"""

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

from language_spec import chinese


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


def test_body_problems_outside_session_fails_closed() -> None:
    with pytest.raises(RuntimeError):
        chinese.body_problems("t", 1, "中文行", "text")


def test_flush_outside_session_fails_closed() -> None:
    with pytest.raises(RuntimeError):
        chinese.flush_pending()


def test_nested_session_fails_closed() -> None:
    with chinese.engine_session():
        with pytest.raises(RuntimeError):
            chinese.engine_session().__enter__()


def test_empty_body_registers_nothing() -> None:
    with chinese.engine_session():
        assert chinese.body_problems("t", 1, "   \n", "text") == []
        assert chinese.flush_pending() == []


# ---- 表面策略掩蔽 ----


def test_policy_masking_blanks_directive_and_command_segments() -> None:
    masked = chinese.policy_masked(
        "标题。noqa: E402 —— 尾随中文补注。跑完收工。cargo build --release"
    )
    assert "noqa" not in masked
    assert "cargo build" not in masked
    assert "标题" in masked and "尾随中文补注" in masked


def test_policy_masking_blanks_trimmed_segment_edges() -> None:
    masked = chinese.policy_masked("导语───正文继续───收尾")
    assert masked.startswith("导语") and masked.endswith("收尾")
    assert "正文继续" in masked


def test_policy_masking_keeps_length_and_separators() -> None:
    text = "一句，两句。三句！"
    masked = chinese.policy_masked(text)
    assert len(masked) == len(text)
    assert masked[2] == "，" and masked[5] == "。" and masked[8] == "！"


def test_nested_gloss_masking_blanks_inner_pairs_only() -> None:
    masked = chinese.mask_nested_glosses("资源面（系统（macOS）的图标随包走）与（顶层）注记。")
    assert "macOS" not in masked
    assert "系统" in masked and "的图标随包走" in masked
    assert "（顶层）" in masked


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
    unknown = set(chinese.RULE_TO_GATE) - _pack_rule_ids()
    assert unknown == set()


def test_mapping_carries_the_design_table_sources() -> None:
    assert chinese.RULE_TO_GATE["C5-034.mixed.bare-latin-annotate"] == chinese.RULE_PROSE_FOREIGN
    assert (
        chinese.RULE_TO_GATE["CUS-015.custom.allow-complement-repo"] == chinese.RULE_PROSE_FOREIGN
    )
    assert chinese.RULE_TO_GATE["CUS-005.custom.container-mixing"] == chinese.RULE_PROSE_GLOSS_MIXED
    assert (
        chinese.RULE_TO_GATE["C2-029.punctuation.bracket-unclosed"]
        == chinese.RULE_PROSE_GLOSS_UNPAIRED
    )
    assert (
        chinese.RULE_TO_GATE["CUS-006.custom.gloss-anchor"] == chinese.RULE_PROSE_GLOSS_UNANCHORED
    )
    assert chinese.RULE_TO_GATE["CUS-013.custom.pangu-registered"] == chinese.RULE_PROSE_PANGU
    assert (
        chinese.RULE_TO_GATE["C1-026.character.traditional-chars"] == chinese.RULE_PROSE_TRADITIONAL
    )
    assert chinese.RULE_TO_GATE["CUS-007.custom.gloss-coherence"] == chinese.RULE_PROSE_ANCHOR


def test_unmapped_rules_fold_into_prose_norm() -> None:
    assert chinese.RULE_TO_GATE.get("C2-002.punctuation.period-run") is None
    assert chinese.RULE_TO_GATE.get("C3-001.numeral.measure-arabic") is None


# ---- 折算与折叠 ----


def test_translate_maps_identifiers_and_channels(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    stub = write_stub_bin(
        str(tmp_path / "plumb-stub"),
        stub_echoing(
            json.dumps(
                [
                    {"rule": "C2-029.punctuation.bracket-unclosed", "start": 0, "end": 1},
                    {"rule": "CUS-007.custom.gloss-coherence", "start": 2, "end": 8},
                    {"rule": "C2-002.punctuation.period-run", "start": 10, "end": 12},
                ]
            )
        ),
    )
    monkeypatch.setenv("PLUMB_BIN", stub)
    with chinese.engine_session():
        chinese.body_problems("t.md", 3, "（中文）正文。", "text")
        findings = chinese.flush_pending()
    assert [f.rule for f in findings] == [
        "PROSE-GLOSS-UNPAIRED",
        "PROSE-ANCHOR",
        "PROSE-NORM",
    ]
    assert [f.advisory for f in findings] == [False, True, True]
    assert findings[0].path == "t.md" and findings[0].line == 3
    assert findings[0].evidence == "（"


def test_same_segment_same_identifier_collapses(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    stub = write_stub_bin(
        str(tmp_path / "plumb-stub"),
        stub_echoing(
            json.dumps(
                [
                    {"rule": "C1-007.character.comma-halfwidth", "start": 3, "end": 4},
                    {"rule": "C1-008.character.period-halfwidth", "start": 4, "end": 5},
                ]
            )
        ),
    )
    monkeypatch.setenv("PLUMB_BIN", stub)
    with chinese.engine_session():
        chinese.body_problems("t", 1, "一句，两句。三句", "text")
        findings = chinese.flush_pending()
    # 表外规则折入提示级：同段同标识折叠为一条
    assert [f.rule for f in findings] == ["PROSE-NORM"]


# ---- 提示级基线 ----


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
    with chinese.engine_session():
        chinese.body_problems("t", 1, "句句。。连连。。", "text")
        findings = chinese.flush_pending()
    assert [f.rule for f in findings] == ["PROSE-NORM"]
    assert findings[0].advisory is True


# ---- 失败关闭 ----


def test_engine_unavailable_fails_closed(monkeypatch: pytest.MonkeyPatch) -> None:
    def absent(repo_root: str | None = None) -> str:
        raise plumb_engine.EngineUnavailable("plumb binary not found (fixture)")

    monkeypatch.setattr(plumb_engine, "resolve_binary", absent)
    with chinese.engine_session():
        chinese.body_problems("t", 1, "中文正文行", "text")
        with pytest.raises(SystemExit) as exc:
            chinese.flush_pending()
    assert exc.value.code == gate_report.EXIT_INFRA


# ---- 表面政策面与字符事实仍单源派生 ----


def test_surface_policy_faces_stay_exported() -> None:
    assert chinese.is_command_seg("cargo build --release")
    assert not chinese.is_command_seg("标题加参数 --release")
    assert chinese.DIRECTIVE_SEG.match("noqa: E402") is not None
    assert chinese.CJK.match("中") is not None and chinese.CJK.match("a") is None
    assert chinese.CJKWISE.match("中") is not None and chinese.CJKWISE.match("（") is not None
    assert (chinese._GLOSS_OPEN, chinese._GLOSS_CLOSE) == ("（", "）")
    assert chinese.SEGMENT_SPLIT.split("一，二。三") == ["一", "二", "三"]
