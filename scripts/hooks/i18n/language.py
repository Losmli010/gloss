"""文案域检查四·词条语言规范：中英两表词条逐条值守分诊口径（与注释头同一
形状）——剥模板占位符、地址方案符与快捷键符号三类记号后，反引号与章节引
用两刀短路，未命中落区核心：中文表主体走中文区表述判定，无汉字即触语言刀
（比含拉丁字母即罚加严），英文表走英文区判定；词条经纯文本渲染进界面，行
内代码等记号会原样显示给用户，不设词条豁免。判据取语言规范库与文档门禁同
源的表述判定入口。"""

from __future__ import annotations

import os
import re
from typing import Any

import gate_report
from language_spec.coderef import ZONE_CHINESE, ZONE_ENGLISH
from language_spec.triage import TriageFace, triage_problems

from . import scan
from .catalog import CATALOG_DIR, CATALOG_FILES

RULE_I18N_LANGUAGE = "I18N-LANGUAGE"
RULE_I18N_ENTRY_CODEREF = "I18N-ENTRY-CODEREF"
RULE_I18N_ENTRY_SECTION_REF = "I18N-ENTRY-SECTION-REF"

ZH_LANGUAGE_REMEDY = (
    "rewrite the zh entry in Chinese, holding foreign originals in fullwidth"
    " bracket annotations tight to their translated names; placeholders,"
    " address schemes and shortcut glyphs stay as notation"
)
EN_LANGUAGE_REMEDY = "rewrite the en entry in English, keeping placeholders and symbol references"

LANGUAGE_MESSAGE_ZH = "the zh entry must be pure Chinese"

ENTRY_CODEREF_REMEDY = (
    "drop the backticks — entry values render as plain text, so the marks would"
    " show to the user; keep references and examples out of the copy"
)
ENTRY_SECTION_REF_REMEDY = "move the section citation to the record file"

# 词条面的三刀参数：反引号与章节引用两刀自设标识，语言刀沿用词条语言标识
ENTRY_FACE = TriageFace(
    coderef_rule=RULE_I18N_ENTRY_CODEREF,
    coderef_message="the entry contains a code segment — entry values render as plain text",
    coderef_remedy=ENTRY_CODEREF_REMEDY,
    section_rule=RULE_I18N_ENTRY_SECTION_REF,
    section_message='the entry contains a "§ section number" style external reference',
    section_remedy=ENTRY_SECTION_REF_REMEDY,
    language_rule=RULE_I18N_LANGUAGE,
    language_message=LANGUAGE_MESSAGE_ZH,
    language_remedy=ZH_LANGUAGE_REMEDY,
    english_remedy=EN_LANGUAGE_REMEDY,
)

ENTRY_LINE_RE = re.compile(r'^\s*(gloss_[A-Za-z0-9_]+)\s*=\s*"(.*)"\s*$')

TEMPLATE_RE = re.compile(r"\{\{[^}]*\}\}")
ADDRESS_SCHEME_RE = re.compile(r"[A-Za-z][A-Za-z0-9+.-]*://")
# 快捷键符号面：修饰键与常用键位字形是记号不是外文，剥离后随区核心判定；
# 剥离只认字形——带字母键位的组合（如 Cmd 加 S）会残留字母落外文判罚，界
# 面文案写组合键时须中文表述键位名，不写字形加字母
KEYBOARD_RE = re.compile("[⌘⌃⌥⇧⇪⏎⌫⎋⇥↩␣]")


def language_findings(root: str, loader: Any = None) -> tuple[int, list[gate_report.Finding]]:
    """检查四：词条语言规范——中英两表逐条值守分诊口径：剥模板占位符、地
    址方案符与快捷键符号三类记号后走共享分诊（词条面参数），中文表无汉字
    即触语言刀、主体走中文区表述判定，英文表走英文区判定，无任何词条豁
    免；逐行全量报告，返回扫描的词条数与违规条目。"""
    out: list[gate_report.Finding] = []
    scanned = 0
    for name in CATALOG_FILES:
        rel = "%s/%s" % (CATALOG_DIR, name)
        zone = ZONE_CHINESE if name.startswith("zh") else ZONE_ENGLISH
        label = "the zh entry" if zone == ZONE_CHINESE else "the en entry"
        for no, line in enumerate(scan.read_lines(os.path.join(root, rel), loader), 1):
            match = ENTRY_LINE_RE.match(line)
            if match is None:
                continue
            value = match.group(2)
            # 词条按正则原文截取基本串体：转义引号还原为引号，判罚与证据落
            # 渲染值而非转义序列
            value = value.replace('\\"', '"')
            scanned += 1
            value = TEMPLATE_RE.sub("", value)
            value = ADDRESS_SCHEME_RE.sub("", value)
            value = KEYBOARD_RE.sub("", value)
            out += triage_problems(rel, no, value, label, zone, ENTRY_FACE)
    return scanned, out
