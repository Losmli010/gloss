"""文案域检查四（词条语言规范）的单测：中英两表逐条值守分诊口径——语言刀、
锚点注记放行、记号剥离三族共用、反引号与章节引用两刀短路、注释与空行不入
词条面、通过行的实检词条数。

被测入口是门禁的运行函数与检查四的判定入口；夹具建在测试框架（pytest）的
临时目录，不落版本库；共享夹具住本包支撑模块；用法见持续集成的钩子工作流。"""

from __future__ import annotations

from language_spec import chinese, english

from i18n import language
from i18n.support import assert_fail, assert_pass, scan


def test_zh_entry_written_in_english_is_flagged(tmp_path):
    assert_fail(
        tmp_path,
        "crates/gloss-app/i18n/zh.toml",
        'gloss_popup_retry = "Retry"',
        "the zh entry must be pure Chinese",
    )


def test_en_entry_with_chinese_is_flagged(tmp_path):
    assert_fail(
        tmp_path,
        "crates/gloss-app/i18n/en.toml",
        'gloss_popup_retry = "重试"',
        "the en entry must be pure English",
    )


def test_en_entry_with_fullwidth_form_is_flagged(tmp_path):
    assert_fail(
        tmp_path,
        "crates/gloss-app/i18n/en.toml",
        'gloss_hint = "ｐｉｃｋ one here"',
        "the en entry must be pure English",
    )


def test_en_entry_with_curly_quotes_passes(tmp_path):
    # 弯引号是英文引语的正确形态：英文区判罚随引擎切换停用，直引号与直角
    # 引号才是违约形态（设计 5.9）
    assert_pass(
        tmp_path,
        "crates/gloss-app/i18n/en.toml",
        'gloss_hint = "pick “Save” here"',
    )


def test_en_entry_with_straight_quotes_warns_only(tmp_path):
    # 直引号是违约形态但随档案只报通道走警告：改法按引导判断语境，不判违规
    oks, fails = scan(
        tmp_path,
        "crates/gloss-app/i18n/en.toml",
        'gloss_hint = "pick "Save" here"',
    )
    assert fails == []


def test_self_named_language_entry_in_zh_is_flagged(tmp_path):
    assert_fail(
        tmp_path,
        "crates/gloss-app/i18n/zh.toml",
        'gloss_app_title = "词汇"\ngloss_ui_language_en = "English"\n',
        "the zh entry must be pure Chinese",
    )


def test_zh_entry_anchored_foreign_annotation_passes(tmp_path):
    """分诊口径下外文原文收进紧跟译名的全角括号注记即放行：语言刀只罚无汉
    字的词条，带汉字的主体交核心判据，锚点注记合法。"""
    assert_pass(
        tmp_path,
        "crates/gloss-app/i18n/zh.toml",
        'gloss_app_title = "词汇"\ngloss_ui_language_en = "英语（English）"\n',
    )


def test_zh_entry_with_corner_brackets_is_flagged(tmp_path):
    """含直角引号的中文词条必须罚：直角引号在核心判据落外文判罚（同文同
    判，族规则与注释头一致），文案表是直角引号入词条的收敛面。"""
    _, fails = scan(
        tmp_path,
        "crates/gloss-app/i18n/zh.toml",
        'gloss_app_title = "词汇"\ngloss_update_hint = "把应用拖入「应用程序」文件夹"\n',
    )
    assert fails
    _, findings = language_findings(str(tmp_path))
    assert "PROSE-FOREIGN" in [f.rule for f in findings]


def test_zh_entry_shortcut_glyphs_pass(tmp_path):
    """快捷键符号是记号不是外文：修饰键字形剥离后不落外文判罚，界面文案
    里的快捷键写法不回退。"""
    content = 'gloss_app_title = "词汇"\ngloss_screenshot_hint = "按 ⌘⌃⇧4 直接把截图存进剪贴板"\n'
    assert_pass(tmp_path, "crates/gloss-app/i18n/zh.toml", content)


def test_en_entry_notation_strips_are_shared(tmp_path):
    """记号剥离两区共用：英文表词条的模板占位符、地址方案与快捷键字形同
    样剥离，不因区不同而漂移。"""
    content = (
        'gloss_app_title = "Gloss"\n'
        'gloss_hint = "Open {{name}} at https://example.com or press ⌘⇧5"\n'
    )
    assert_pass(tmp_path, "crates/gloss-app/i18n/en.toml", content)


def test_en_entry_with_backtick_hits_the_coderef_knife(tmp_path):
    """英文表词条反引号触刀 1：词条不继承文档记号豁免，反引号即单例条目。"""
    _, fails = scan(
        tmp_path,
        "crates/gloss-app/i18n/en.toml",
        'gloss_app_title = "Gloss"\ngloss_hint = "press `Cmd` to quit"\n',
    )
    assert fails
    _, findings = language_findings(str(tmp_path))
    assert len(findings) == 1
    assert findings[0].rule == "I18N-ENTRY-CODEREF"


def test_zh_entry_with_section_ref_hits_the_section_knife(tmp_path):
    """中文表词条章节号引用触刀 2：单例条目，不再跑核心判据。"""
    _, fails = scan(
        tmp_path,
        "crates/gloss-app/i18n/zh.toml",
        'gloss_app_title = "词汇"\ngloss_hint = "详见 §3 的说明"\n',
    )
    assert fails
    _, findings = language_findings(str(tmp_path))
    assert len(findings) == 1
    assert findings[0].rule == "I18N-ENTRY-SECTION-REF"


def test_backtick_knife_short_circuits_char_level_findings(tmp_path):
    """短路顺序：反引号在场时只报刀 1 单例条目，字符级病灶不并发——同一
    文本改清反引号后，余下病灶才会在核心判据下显形。"""
    _, fails = scan(
        tmp_path,
        "crates/gloss-app/i18n/zh.toml",
        'gloss_app_title = "词汇"\ngloss_hint = "用「`设置`」面板"\n',
    )
    assert fails
    _, findings = language_findings(str(tmp_path))
    assert len(findings) == 1
    assert findings[0].rule == "I18N-ENTRY-CODEREF"


def test_zh_entry_placeholder_token_passes(tmp_path):
    content = (
        'gloss_app_title = "词汇"\n'
        'gloss_settings_invalid_summary = "有 {{count}} 处输入未通过校验，已就地标红"\n'
    )
    assert_pass(tmp_path, "crates/gloss-app/i18n/zh.toml", content)


def test_zh_entry_address_scheme_passes(tmp_path):
    content = (
        'gloss_app_title = "词汇"\n'
        'gloss_settings_error_base_url_invalid = "不是合法地址：应以 https:// 开头"\n'
    )
    assert_pass(tmp_path, "crates/gloss-app/i18n/zh.toml", content)


def test_catalog_comments_and_blanks_are_not_entries(tmp_path):
    content = '# 词条说明\n\ngloss_app_title = "词汇"\n'
    assert_pass(tmp_path, "crates/gloss-app/i18n/zh.toml", content)


def test_language_rule_reports_clean_ok_line_with_entry_count(tmp_path):
    oks, fails = scan(tmp_path, "", "")
    assert fails == []
    assert "entries language-checked" in "\n".join(oks)


def language_findings(root: str, loader=None):
    """词条语言检查的会话化包装：中英两区主体判定经适配器整批解析回填，测
    试与门禁同走两相。"""
    with chinese.engine_session(), english.engine_session():
        items, findings = language.language_findings(root, loader)
        findings = list(findings) + chinese.flush_pending() + english.flush_pending()
        return items, findings
