"""散文规范基线库的单测：装入的四字段核对与坏条目当场失败、同键上限取最
小、过滤旗标的冻结口径（上限之内静默、上限缺省全报、多出照报）、陈旧条目
判定、落盘文本的往返一致。全部走临时目录与纯函数，不起引擎不跑门禁。"""

from __future__ import annotations

from pathlib import Path

import prose_norm
import pytest


@pytest.fixture
def baseline(tmp_path: Path) -> str:
    return str(tmp_path / "prose_norm_baseline.toml")


def _entry(
    path: str = "a.md", rule: str = "C2-002.punctuation.period-run", max: int = 2
) -> prose_norm.Entry:
    return prose_norm.Entry(path=path, rule=rule, max=max, registered="2026-12-18")


# ---- 装入 ----


def test_load_absent_file_yields_empty(baseline: str) -> None:
    assert prose_norm.load(baseline) == []


def test_load_rejects_entries_missing_fields(baseline: str) -> None:
    with open(baseline, "w", encoding="utf-8") as handle:
        handle.write('[[entry]]\npath = "a.md"\nrule = "C2-002"\nmax = 1\n')
    with pytest.raises(ValueError):
        prose_norm.load(baseline)


def test_load_roundtrips_rendered_entries(baseline: str) -> None:
    entries = [_entry(), _entry(path="b.md", rule="C3-032.numeral.arabic-ordinal-dunhao", max=5)]
    prose_norm.write(entries, baseline)
    assert prose_norm.load(baseline) == sorted(entries, key=lambda item: (item.path, item.rule))


# ---- 上限与过滤 ----


def test_limits_take_the_minimum_for_repeated_keys() -> None:
    entries = [_entry(max=3), _entry(max=1)]
    assert prose_norm.limits(entries) == {("a.md", "C2-002.punctuation.period-run"): 1}


def test_report_flags_freeze_the_first_max_and_report_excess() -> None:
    entries = [_entry(max=2)]
    keys = [("a.md", "C2-002.punctuation.period-run")] * 4
    assert prose_norm.report_flags(keys, entries) == [False, False, True, True]


def test_report_flags_report_everything_without_entries() -> None:
    keys = [("a.md", "C2-002.punctuation.period-run")] * 2
    assert prose_norm.report_flags(keys, []) == [True, True]


# ---- 陈旧条目 ----


def test_stale_entries_need_a_current_tally_below_the_cap() -> None:
    entries = [
        _entry(max=3),
        _entry(path="b.md", rule="C3-032.numeral.arabic-ordinal-dunhao", max=1),
    ]
    tally = {("a.md", "C2-002.punctuation.period-run"): 3}
    assert prose_norm.stale(entries, tally) == [entries[1]]


# ---- 落盘 ----


def test_write_produces_parsable_toml_with_the_header(baseline: str) -> None:
    prose_norm.write([_entry(max=7)], baseline)
    text = open(baseline, encoding="utf-8").read()
    assert text.startswith("#")
    assert 'path = "a.md"' in text and "max = 7" in text
    assert prose_norm.load(baseline) == [_entry(max=7)]
