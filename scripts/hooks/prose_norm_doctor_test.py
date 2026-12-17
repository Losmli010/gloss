"""散文规范基线体检入口的单测：计数实跑的失败关闭（门禁退出码折算）、重
置旗标按现计数整体重写、清理旗标只删陈旧条目、缺清理对象时的空转出口与
旗标互斥的用法错误。门禁实跑用替身替换，不起真实引擎。"""

from __future__ import annotations

from pathlib import Path

import gate_report
import prose_norm
import prose_norm_doctor
import pytest


@pytest.fixture
def baseline(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> str:
    path = str(tmp_path / "prose_norm_baseline.toml")
    monkeypatch.setattr(prose_norm, "BASELINE_PATH", path)
    return path


def _tally(monkeypatch: pytest.MonkeyPatch, tally: dict[tuple[str, str], int]) -> None:
    monkeypatch.setattr(prose_norm_doctor, "collect_tally", lambda root: dict(tally))


# ---- 用法 ----


def test_fix_and_write_are_mutually_exclusive(baseline: str, tmp_path: Path) -> None:
    assert prose_norm_doctor.main(["prose_norm_doctor.py", "--fix", "--write", str(tmp_path)]) == (
        gate_report.EXIT_USAGE
    )


def test_absent_repo_root_is_usage_error(baseline: str, tmp_path: Path) -> None:
    assert prose_norm_doctor.main(["prose_norm_doctor.py", str(tmp_path / "gone")]) == (
        gate_report.EXIT_USAGE
    )


# ---- 重置 ----


def test_write_rewrites_baseline_from_the_current_tally(
    baseline: str, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _tally(monkeypatch, {("a.md", "C2-002.punctuation.period-run"): 3})
    assert prose_norm_doctor.main(["prose_norm_doctor.py", "--write", str(tmp_path)]) == (
        gate_report.EXIT_PASS
    )
    entries = prose_norm.load(baseline)
    assert [(entry.path, entry.rule, entry.max) for entry in entries] == [
        ("a.md", "C2-002.punctuation.period-run", 3)
    ]


def test_write_skips_zero_count_keys(
    baseline: str, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _tally(monkeypatch, {("a.md", "C2-002.punctuation.period-run"): 0})
    assert prose_norm_doctor.main(["prose_norm_doctor.py", "--write", str(tmp_path)]) == (
        gate_report.EXIT_PASS
    )
    assert prose_norm.load(baseline) == []


# ---- 清理 ----


def test_fix_prunes_stale_entries_only(
    baseline: str, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    prose_norm.write(
        [
            prose_norm.Entry(
                path="a.md", rule="C2-002.punctuation.period-run", max=2, registered="2026-12-18"
            ),
            prose_norm.Entry(
                path="b.md",
                rule="C3-032.numeral.arabic-ordinal-dunhao",
                max=1,
                registered="2026-12-18",
            ),
        ],
        baseline,
    )
    _tally(monkeypatch, {("a.md", "C2-002.punctuation.period-run"): 2})
    assert prose_norm_doctor.main(["prose_norm_doctor.py", "--fix", str(tmp_path)]) == (
        gate_report.EXIT_PASS
    )
    entries = prose_norm.load(baseline)
    assert [entry.path for entry in entries] == ["a.md"]


def test_fix_without_stale_entries_is_a_pass(
    baseline: str, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    prose_norm.write(
        [
            prose_norm.Entry(
                path="a.md", rule="C2-002.punctuation.period-run", max=1, registered="2026-12-18"
            )
        ],
        baseline,
    )
    _tally(monkeypatch, {("a.md", "C2-002.punctuation.period-run"): 2})
    assert prose_norm_doctor.main(["prose_norm_doctor.py", "--fix", str(tmp_path)]) == (
        gate_report.EXIT_PASS
    )
    assert len(prose_norm.load(baseline)) == 1


# ---- 核对 ----


def test_report_mode_fails_on_stale_entries(
    baseline: str, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    prose_norm.write(
        [
            prose_norm.Entry(
                path="a.md", rule="C2-002.punctuation.period-run", max=2, registered="2026-12-18"
            )
        ],
        baseline,
    )
    _tally(monkeypatch, {("a.md", "C2-002.punctuation.period-run"): 0})
    assert (
        prose_norm_doctor.main(["prose_norm_doctor.py", str(tmp_path)])
        == gate_report.EXIT_VIOLATION
    )


def test_report_mode_passes_when_baseline_matches(
    baseline: str, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    prose_norm.write(
        [
            prose_norm.Entry(
                path="a.md", rule="C2-002.punctuation.period-run", max=2, registered="2026-12-18"
            )
        ],
        baseline,
    )
    _tally(monkeypatch, {("a.md", "C2-002.punctuation.period-run"): 2})
    assert prose_norm_doctor.main(["prose_norm_doctor.py", str(tmp_path)]) == gate_report.EXIT_PASS
