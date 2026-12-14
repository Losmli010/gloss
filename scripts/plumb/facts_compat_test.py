"""兼容汉字复算脚本的单测：收录条件三判据的正反面、规范字节串的升序折算、
入库表装载的合法与缺席面，与真表端到端一致（解释器统一码版本对上才跑）。

夹具用替身归一函数与小样本表，不依赖真原件；真表端到端读的是入库事实表
（仓库内数据），解释器的统一码数据与表钉版本不一致时跳过——那趟比对由
复算配方本体按版本守卫判定。
"""

from __future__ import annotations

import unicodedata
from pathlib import Path

import facts_compat
import pytest
import tomllib

FAKE_DECOMPOSITIONS = {
    "⼀": "一",
    "欄": "欄",
    "﨑": "﨑",  # 分解结果与原码点相同：不收
    "𪜊": "AB",  # 分解结果不是一个字符：不收
    "ㇰ": "ᄀ",  # 分解结果落在统一汉字区之外：不收
}


def fake_normalize(ch: str) -> str:
    return FAKE_DECOMPOSITIONS.get(ch, ch)


def test_recompute_applies_the_three_acceptance_conditions() -> None:
    recomputed = facts_compat.recompute(fake_normalize)
    assert recomputed == {"⼀": "一", "欄": "欄"}


def test_recompute_matches_the_real_table_when_the_unicode_version_pins() -> None:
    if unicodedata.unidata_version != facts_compat.EXPECTED_UNICODE:
        pytest.skip(f"解释器统一码 {unicodedata.unidata_version} 与表钉版本不一致")
    shipped = facts_compat.load_shipped(facts_compat.DEFAULT_TABLE)
    recomputed = facts_compat.recompute(lambda ch: unicodedata.normalize("NFKC", ch))
    assert recomputed == shipped


def test_canonical_folds_mappings_in_codepoint_order() -> None:
    folded = facts_compat.canonical({"乙": "一", "⼀": "一"})
    assert folded == "⼀\t一\n乙\t一\n".encode("utf-8")


def test_load_shipped_reads_the_mapping_and_reports_missing_or_broken(tmp_path: Path) -> None:
    table = tmp_path / "compat_chars.toml"
    table.write_text(
        'kind = "chars"\n\n[meta]\nname = "compat_chars"\n\n[mappings]\n"⼀" = "一"\n',
        encoding="utf-8",
    )
    assert facts_compat.load_shipped(str(table)) == {"⼀": "一"}
    with pytest.raises(facts_compat.TableUnavailable, match="缺席"):
        facts_compat.load_shipped(str(tmp_path / "absent.toml"))
    broken = tmp_path / "broken.toml"
    broken.write_text('kind = "chars"\n\n[meta]\nname = "broken"\n', encoding="utf-8")
    with pytest.raises(facts_compat.TableUnavailable, match="映射段"):
        facts_compat.load_shipped(str(broken))
    with open(table, "rb") as handle:
        assert tomllib.load(handle)["mappings"] == {"⼀": "一"}


def test_main_fails_loudly_when_the_interpreter_carries_another_unicode(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    table = tmp_path / "compat_chars.toml"
    table.write_text(
        'kind = "chars"\n\n[meta]\nname = "compat_chars"\n\n[mappings]\n"⼀" = "一"\n',
        encoding="utf-8",
    )
    monkeypatch.setattr(unicodedata, "unidata_version", "16.0.0")
    monkeypatch.setattr("sys.argv", ["facts_compat.py", "--table", str(table)])
    assert facts_compat.main() == facts_compat.EXIT_MISMATCH
