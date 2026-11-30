"""文案域检查五（措辞注册表）的单测：键完整性的两侧分别报告、逐条语言规
范随区判定、锚点与登记词裸用规则贯通、非单行双引号值与坏解析的判罚、介
质豁免（行内代码放行）与注册表缺失的失败关闭守卫。

被测入口是门禁的运行函数与聚合入口；夹具建在测试框架（pytest）的临时目
录，不落版本库；共享夹具住本包支撑模块；用法见持续集成的钩子工作流。"""

from __future__ import annotations

import gate_report
import pytest

from i18n import collect, run
from i18n.support import (
    REGISTRY_DIR,
    REGISTRY_EN_BASELINE,
    REGISTRY_ZH_BASELINE,
    make_baseline,
    scan,
)


def run_with_registry(tmp_path, zh: str, en: str):
    """写入注册表两份语言表后运行门禁，返回（通过与违规条目）。"""
    make_baseline(tmp_path)
    registry = tmp_path / REGISTRY_DIR
    (registry / "zh.toml").write_text(zh, encoding="utf-8")
    (registry / "en.toml").write_text(en, encoding="utf-8")
    return collect(str(tmp_path))


def test_registry_inline_code_passes_both_tables(tmp_path):
    """注册表介质豁免锁定：措辞注册表渲染进提示词文档供模型阅读，行内代码
    是承重记号——中文、英文两表值携带反引号段继续放行，不随词条面分诊收敛
    而误伤（注册表入口不动，走文档行判据）。"""
    zh = REGISTRY_ZH_BASELINE + '[repair.lang.CodeRef]\naction = "保留 `note` 记号原样"\n'
    en = REGISTRY_EN_BASELINE + '[repair.lang.CodeRef]\naction = "Keep the `note` token as is"\n'
    oks, findings = run_with_registry(tmp_path, zh, en)
    assert findings == []


def test_registry_clean_pair_passes_with_entry_count(tmp_path):
    oks, findings = scan(tmp_path, "", "")
    assert findings == []
    assert "registry entries key-and-language-checked" in "\n".join(oks)


def test_registry_key_mismatch_is_reported_per_side(tmp_path):
    zh = '[repair.frame]\nheader = "违约清单："\n[repair.lang.ForeignRun]\naction = "移入括号"\n'
    en = (
        '[repair.frame]\nheader = "Violations:"\n'
        '[repair.lang.TraditionalChar]\naction = "Convert to simplified"\n'
    )
    _, findings = run_with_registry(tmp_path, zh, en)
    rules = {finding.rule for finding in findings}
    assert rules == {"I18N-REGISTRY"}, findings
    joined = "\n".join(finding.message for finding in findings)
    assert "only in the zh table" in joined, joined
    assert "only in the en table" in joined, joined


def test_registry_language_violation_rides_the_zone_judgment(tmp_path):
    zh = '[repair.frame]\nheader = "出现 bare 英文词要拦"\n'
    en = '[repair.frame]\nheader = "汉字混进 the en table"\n'
    _, findings = run_with_registry(tmp_path, zh, en)
    rules = {finding.rule for finding in findings}
    assert "PROSE-FOREIGN" in rules, findings
    assert "PROSE-ENGLISH" in rules, findings


def test_registry_unanchored_bracket_rides_the_anchor_rule(tmp_path):
    # 词条路径随注记括号锚点硬规则判罚：塞括号退化形态在措辞注册表同样现形
    zh = '[repair.frame]\nheader = "只输出一个以花括号开头结尾的（JSON）对象"\n'
    en = '[repair.frame]\nheader = "Output only the JSON object wrapped in braces"\n'
    _, findings = run_with_registry(tmp_path, zh, en)
    assert any(finding.rule == "PROSE-GLOSS-UNANCHORED" for finding in findings), findings


def test_registry_registered_bare_term_passes_the_entry_scan(tmp_path):
    # 登记词裸用随两侧同源登记面放行：措辞表里的 JSON 裸用不再逼进括号
    zh = '[repair.frame]\nheader = "只输出一个 JSON 对象"\n'
    en = '[repair.frame]\nheader = "Output only one JSON object"\n'
    oks, findings = run_with_registry(tmp_path, zh, en)
    assert findings == [], findings
    assert any("key-and-language-checked" in line for line in oks)


def test_registry_non_plain_value_is_reported(tmp_path):
    zh = "[repair.frame]\nheader = '违约清单：'\n"
    en = '[repair.frame]\nheader = "Violations:"\n'
    _, findings = run_with_registry(tmp_path, zh, en)
    assert all(finding.rule == "I18N-REGISTRY" for finding in findings), findings
    joined = "\n".join(finding.message for finding in findings)
    assert "not a single-line double-quoted string" in joined, joined


def test_registry_broken_toml_is_reported(tmp_path):
    zh = "not [ valid toml\n"
    en = REGISTRY_EN_BASELINE
    _, findings = run_with_registry(tmp_path, zh, en)
    assert all(finding.rule == "I18N-REGISTRY" for finding in findings), findings
    joined = "\n".join(finding.message for finding in findings)
    assert "does not parse" in joined, joined


def test_registry_missing_file_fails_closed(tmp_path):
    make_baseline(tmp_path)
    (tmp_path / REGISTRY_DIR / "en.toml").unlink()
    with pytest.raises(SystemExit) as exc:
        run(str(tmp_path))
    assert exc.value.code == gate_report.EXIT_INFRA
