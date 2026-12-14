"""异形词复算脚本的单测：表文解析的双栏行、换行拼音、随文注释与区段字母，
排除规则的清单项与扩展区机械排除，方向一致性与同变体双向冲突，规范字节串
与入库表装载。

夹具是几行合成表文与临时目录里的小样本表，不读真原件；真件的端到端由复算
配方本体在原件在场时判定。
"""

from __future__ import annotations

from pathlib import Path

import facts_variants
import pytest

TABLE_BODY = (
    "第一批异形词整理表\n"
    "\n"
    "A \n"
    "按捺—按纳  ànnà \n"
    "按语—案语  ànyǔ \n"
    "B \n"
    "斑白—班白、颁白  bānbái \n"
    "订单—定单  dìngdān  ⑤ 复信—覆信  fùxìn \n"
    "跌宕—跌荡  diēdàng 服输—伏输  fúshū \n"
    "肠衣 \n"
    "盘陀—盘陁 pántuó 落寞—落漠、落莫 \n"
    "正经八百—正经八摆 \n"
    "  zhèngjīng-bābǎi \n"
    "G 订婚—定婚  dìnghūn \n"
    "溃脓—殨脓  huìnóng（“殨”的简体） \n"
    "榔头—狼头、𨱍头  lángtou \n"
    "双簧—双𨱑  shuānghuáng \n"
    "标志—标识  biāozhì \n"
    "关联—关连  guānlián \n"
    "\n"
    "【注释】\n"
    "①注释里的“沉思—沈思”不算组，不进解析面。\n"
)


def test_parse_groups_reads_both_columns_and_strips_prose_noise() -> None:
    groups = facts_variants.parse_groups(TABLE_BODY)
    assert groups["按纳"] == "按捺"
    assert groups["颁白"] == "斑白", "同组多变体逐个收录"
    assert groups["定单"] == "订单", "双栏行的左栏照常收录"
    assert groups["覆信"] == "复信", "随文的注号与空格不进词形"
    assert groups["伏输"] == "服输", "单空格分栏的右栏照常收录"
    assert groups["落漠"] == "落寞" and groups["落莫"] == "落寞"
    assert groups["定婚"] == "订婚", "行首区段字母不进词形"
    assert groups["殨脓"] == "溃脓", "随文括注整段剥离"
    assert "肠衣" not in groups, "没有破折号分隔的词不成组"
    assert "沉思" not in groups, "注释段整段切出解析面"
    assert "zhèngjīng" not in "".join(groups), "换行的拼音串不进词形"


def test_recompute_applies_the_listed_and_mechanical_exclusions() -> None:
    recomputed = facts_variants.recompute(TABLE_BODY)
    assert recomputed["班白"] == "斑白", "清单外的变体照常收录"
    for variant in facts_variants.GOVERNED:
        assert variant not in recomputed, f"治理与带注号清单排除 {variant}"
    for variant in facts_variants.CYCLE_PRUNES:
        assert variant not in recomputed, f"组合环清单排除 {variant}"
    assert "𨱍头" not in recomputed, "扩展区生僻字变体机械排除"
    assert "狼头" in recomputed, "同组的普通变体保留"
    assert "双𨱑" not in recomputed and "双簧" not in recomputed, "唯一变体被机械排除后整组无收录"


def test_recompute_rejects_one_variant_pointing_at_two_forms() -> None:
    conflicting = TABLE_BODY.replace("【注释】", "纠合—关连  jiūhé\n\n【注释】")
    with pytest.raises(facts_variants.TableUnavailable, match="两个推荐词形"):
        facts_variants.parse_groups(conflicting)


def test_parse_groups_reports_a_body_without_the_table_anchor() -> None:
    with pytest.raises(facts_variants.TableUnavailable, match="词条"):
        facts_variants.parse_groups("前言里没有表。\n")


def test_canonical_folds_mappings_in_codepoint_order() -> None:
    folded = facts_variants.canonical({"按语": "按捺", "班白": "斑白"})
    assert folded == "按语\t按捺\n班白\t斑白\n".encode("utf-8")


def test_load_shipped_reads_the_mapping_and_reports_missing_or_broken(tmp_path: Path) -> None:
    table = tmp_path / "heteronyms.toml"
    table.write_text(
        'kind = "terms"\n\n[meta]\nname = "heteronyms"\n\n[mappings]\n"按纳" = "按捺"\n',
        encoding="utf-8",
    )
    assert facts_variants.load_shipped(str(table)) == {"按纳": "按捺"}
    with pytest.raises(facts_variants.TableUnavailable, match="缺席"):
        facts_variants.load_shipped(str(tmp_path / "absent.toml"))
    broken = tmp_path / "broken.toml"
    broken.write_text('kind = "terms"\n\n[meta]\nname = "broken"\n', encoding="utf-8")
    with pytest.raises(facts_variants.TableUnavailable, match="映射段"):
        facts_variants.load_shipped(str(broken))
