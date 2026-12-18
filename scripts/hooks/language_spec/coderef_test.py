"""代码引用规则的单测：结构性记号豁免、代码段残留判罚与标记语言遍历。

被测入口是行级判定与文档遍历函数，直接传路径、行号与文本，返回带规则标识
的违规条目，不落进程；断言取条目消息核对判罚片段；用法见注释门禁与提交信
息门禁的单测入口。
"""

from __future__ import annotations

import check_pr_prose
import gate_report

from language_spec import chinese, coderef, english
from language_spec.coderef import MARKER


def prose_line_problems(*args, **kwargs):
    """行级判定的会话化包装：中英两区主体判定经适配器整批解析回填，签名与
    被测入口一致，测试与门禁同走两相。"""
    with chinese.engine_session(), english.engine_session():
        out = list(coderef.prose_line_problems(*args, **kwargs))
        out += chinese.flush_pending() + english.flush_pending()
    return out


def markdown_problems(*args, **kwargs):
    """标记语言遍历的会话化包装：围栏注释与散文行的中英两区判定经适配器整
    批解析回填，签名与被测入口一致。"""
    with chinese.engine_session(), english.engine_session():
        out = list(coderef.markdown_problems(*args, **kwargs))
        out += chinese.flush_pending() + english.flush_pending()
    return out


def messages(findings: list[gate_report.Finding]) -> list[str]:
    return [finding.message for finding in findings]


def test_backticked_identifier_exempt() -> None:
    assert prose_line_problems("t", 1, "改动见 `docs/tests/bdd.md`") == []


def test_bare_identifier_flagged() -> None:
    problems = prose_line_problems("t", 1, "改动见 docs/tests/bdd.md")
    assert any("outside the derived whitelist" in p for p in messages(problems))


def test_unpaired_backtick_flagged() -> None:
    problems = prose_line_problems("t", 1, "标题 ` 残缺")
    assert any("code segment" in p for p in messages(problems))


def test_pure_identifier_exempt() -> None:
    assert prose_line_problems("t", 1, "some_test_name") == []


def test_backtick_span_traditional_glyphs_flagged_as_chinese_code() -> None:
    # 段内容规则贯通后繁体字形随宽度网判英文规则（反引号只装英文代码），
    # 简体判定不进段内——豁免仅代码引用的口径不变，判罚类别落段内容规则
    problems = prose_line_problems("t", 1, "对照 `軟體` 术语。")
    assert rules(problems) == ["COMMENT-DOC-CODE-ENGLISH"]


def test_english_line_flagged() -> None:
    problems = prose_line_problems("t", 1, "Just run the tests.")
    assert any("must be written in Chinese" in p for p in messages(problems))


def test_list_and_task_markers_exempt() -> None:
    assert prose_line_problems("t", 1, "- [x] 已完成的条目") == []


def test_bold_and_date_exempt() -> None:
    assert prose_line_problems("t", 1, "**克制**——2026-09-19 起。") == []


def test_link_and_badge_exempt() -> None:
    assert prose_line_problems("t", 1, "[![CI](a.svg)](b)") == []


def test_structural_masking_is_equal_length_and_in_place() -> None:
    samples = (
        (coderef.LIST_MARKER, "- 已完成的条目"),
        (coderef.CHECKBOX_MARK, "[x] 已完成的条目"),
        (coderef.CODE_SPAN, "改动见 `docs/a.md` 收尾"),
        (coderef.PLACEHOLDER_SPAN, "占位 {{name}} 收尾"),
        (coderef.MATH_SPAN, "算式 $x^2$ 收尾"),
        (coderef.DATE_RE, "日期 2026-09-19 收尾"),
        (coderef.QUOTE_PREFIX, "> 引用行"),
    )
    for pattern, text in samples:
        masked = coderef.mask_matches(pattern, text)
        assert len(masked) == len(text), pattern.pattern
        assert all(a == b or a == " " for a, b in zip(masked, text)), pattern.pattern


def test_mask_fills_whole_segment_with_spaces() -> None:
    assert coderef.mask("记号ab") == "    "


def test_strip_links_masks_nested_badge_without_shifting_offsets() -> None:
    text = "徽章 [![封面](a.svg)](b) 与 [站点](http://x) 收尾。"
    masked = coderef.strip_links(text)
    assert len(masked) == len(text)
    assert masked[:3] == "徽章 "
    assert masked.endswith("收尾。")


def test_allow_marker_regex() -> None:
    assert MARKER.search("let x = 1; # secrets:allow")


def test_markdown_fence_exempt() -> None:
    src = "# 标题\n\n```sh\njust test\n```\n\n中文正文。\n"
    assert markdown_problems("d.md", src) == []


def test_markdown_bare_word_flagged() -> None:
    problems = markdown_problems("d.md", "中文正文带 generic 词。\n")
    assert any("outside the derived whitelist" in p for p in messages(problems))


def test_markdown_table_first_cell_exempt() -> None:
    src = "| some_test_name | 中文场景 |\n| --- | --- |\n| other_name | generic 词 |\n"
    problems = markdown_problems("d.md", src)
    assert any("outside the derived whitelist" in p for p in messages(problems))


def rules(findings: list[gate_report.Finding]) -> list[str]:
    return [finding.rule for finding in findings]


def test_heading_annotation_tail_strips_to_test_name() -> None:
    src = "# some_test_name（chinese_test）\n\n中文正文。\n"
    assert markdown_problems("d.md", src) == []


def test_heading_unclosed_annotation_still_flagged() -> None:
    problems = markdown_problems("d.md", "# some_test_name（chinese_test\n")
    assert "PROSE-LANGUAGE" in rules(problems)


# ---- 围栏内整行注释（文档检查子项）----


def test_markdown_bash_fence_chinese_comment_allowed() -> None:
    src = "```bash\n# 按改动面挑选，完整清单看任务配方文件（justfile）。\njust fmt\n```\n"
    assert markdown_problems("d.md", src) == []


def test_markdown_bash_fence_english_comment_flagged() -> None:
    problems = markdown_problems("d.md", "```sh\n# pick by change surface\njust fmt\n```\n")
    assert rules(problems) == ["COMMENT-DOC-CODE-LANGUAGE"]
    assert problems[0].line == 2


def test_markdown_rust_fence_english_comment_flagged() -> None:
    problems = markdown_problems("d.md", "```rust\n// english tail comment\nlet x = 1;\n```\n")
    assert rules(problems) == ["COMMENT-DOC-CODE-LANGUAGE"]


def test_markdown_fence_foreign_word_flagged() -> None:
    src = "```bash\n# 按改动面挑选，完整配方见 justfile。\n```\n"
    problems = markdown_problems("d.md", src)
    assert any("outside the derived whitelist" in m for m in messages(problems))


def test_markdown_fence_backtick_comment_flagged() -> None:
    # 围栏注释累计化后记罚剥反引号字符、余下判定照跑：段内词落回主体派生
    # 外文罚（剥反引号留词的落地路径），与整词删除的定稿改法互指
    problems = markdown_problems("d.md", "```bash\n# 参考 `just fmt` 运行。\n```\n")
    assert rules(problems) == ["COMMENT-DOC-CODE-CODEREF", "PROSE-FOREIGN"]


def test_markdown_unknown_fence_language_not_checked() -> None:
    src = "```\n# english line in plain fence\n```\n\n```text\n# another english line\n```\n"
    assert markdown_problems("d.md", src) == []


def test_markdown_fence_trailing_comment_not_checked() -> None:
    assert markdown_problems("d.md", "```sh\njust test -- core # 尾注不收\n```\n") == []


def test_markdown_fence_command_comment_allowed() -> None:
    assert (
        markdown_problems("d.md", "```sh\n# python3 scripts/hooks/check.py <repo-root>\n```\n")
        == []
    )


def test_markdown_fence_safety_comment_allowed() -> None:
    assert (
        markdown_problems("d.md", "```rust\n// SAFETY: the pointer outlives the call\n```\n") == []
    )


def test_markdown_fence_bare_marker_flagged() -> None:
    problems = markdown_problems("d.md", "```sh\n# secrets:allow\n```\n")
    assert rules(problems) == ["ALLOW-REASON"]


def test_markdown_fence_shebang_line_not_comment() -> None:
    assert markdown_problems("d.md", "```python\n#!/usr/bin/env python3\n```\n") == []


def test_markdown_rust_doc_comment_allowed() -> None:
    src = "```rust\n/// 中文文档示例说明。\n//! 中文内部文档示例。\nlet _ = 1;\n```\n"
    assert markdown_problems("d.md", src) == []


def test_markdown_html_fence_comment_checked() -> None:
    problems = markdown_problems("d.md", "```html\n<!-- english note -->\n<div></div>\n```\n")
    assert rules(problems) == ["COMMENT-DOC-CODE-LANGUAGE"]
    assert markdown_problems("d.md", "```html\n<!-- 中文注释 -->\n```\n") == []
    assert markdown_problems("d.md", "```html\n<!-- 跨行未闭合的注释\n```\n") == []


def test_markdown_fence_info_with_title_parses_language() -> None:
    src = '```bash title="demo"\n# english note\n```\n'
    assert any(p.rule == "COMMENT-DOC-CODE-LANGUAGE" for p in markdown_problems("d.md", src))


def test_markdown_braced_fence_info_is_unregistered_language() -> None:
    # 花括号信息串取不到语言名，落进未登记语言盲区，围栏内容不检
    assert markdown_problems("d.md", "```{rust}\n// 中文围栏注释说明。\n```\n") == []


# ---- 解析树遍历的块级豁免 ----


def test_markdown_indented_code_block_exempt() -> None:
    src = "中文正文。\n\n    generic word in code\n    another line\n"
    assert markdown_problems("d.md", src) == []


def test_markdown_tilde_fence_exempt() -> None:
    src = "中文正文。\n\n~~~\ngeneric word\n~~~\n"
    assert markdown_problems("d.md", src) == []


def test_markdown_tilde_fence_comment_checked() -> None:
    problems = markdown_problems("d.md", "~~~sh\n# pick by change surface\n~~~\n")
    assert rules(problems) == ["COMMENT-DOC-CODE-LANGUAGE"]
    assert problems[0].line == 2


def test_markdown_reference_definition_exempt() -> None:
    assert markdown_problems("d.md", "[引用定义]: https://example.com\n") == []


def test_markdown_html_block_exempt() -> None:
    src = "中文正文。\n\n<div>\nenglish note inside html\n</div>\n"
    assert markdown_problems("d.md", src) == []


def test_markdown_math_block_and_span_exempt() -> None:
    src = "中文正文。\n\n$$\nE = mc^2\n$$\n\n能耗按 $E = mc^2$ 折算。\n"
    assert markdown_problems("d.md", src) == []


def test_markdown_single_dollar_text_not_exempt() -> None:
    problems = markdown_problems("d.md", "价格 $5 与 $8 不等。\n")
    assert any("outside the derived whitelist" in m for m in messages(problems))


def test_markdown_setext_heading_judged() -> None:
    problems = markdown_problems("d.md", "中文标题\n===\n\n正文带 generic 词。\n")
    assert problems[0].line == 4


def test_markdown_softbreak_paragraph_judged_per_line() -> None:
    problems = markdown_problems("d.md", "第一行中文。\n第二行 generic 词。\n")
    assert problems[0].line == 2


def test_markdown_unclosed_registered_fence_still_checked() -> None:
    problems = markdown_problems("d.md", "```sh\n# pick by change surface\n")
    assert rules(problems) == ["COMMENT-DOC-CODE-LANGUAGE"]


def test_markdown_math_span_in_prose_exempt() -> None:
    assert prose_line_problems("t", 1, "满足 $a^2 + b^2 = c^2$ 即勾股定理。") == []


def test_markdown_unicode_line_separator_keeps_line_model() -> None:
    src = "中文。\u2028\n正文段有 generic 词。\n```\nencoded\n```\n"
    problems = markdown_problems("d.md", src)
    assert {p.line for p in problems} == {2}


def test_markdown_blockquote_fence_comment_checked() -> None:
    problems = markdown_problems("d.md", "> ```sh\n> # pick by change surface\n> ```\n")
    assert rules(problems) == ["COMMENT-DOC-CODE-LANGUAGE"]


def test_markdown_bash_fence_math_span_allowed() -> None:
    assert markdown_problems("d.md", "```bash\n# 满足 $r^2 >= 0$ 即通过。\n```\n") == []


def test_math_double_dollar_with_chinese_not_exempt() -> None:
    problems = prose_line_problems("t", 1, "记作 $$中文混排$$ 即散文。")
    assert any("outside the derived whitelist" in m for m in messages(problems))


# ---- 模板占位符段豁免 ----


def test_placeholder_span_exempt_in_prose() -> None:
    assert prose_line_problems("t", 1, "正文用{{target}}书写，逐条修正 {{violations}} 清单。") == []


def test_whole_line_placeholder_exempt() -> None:
    assert prose_line_problems("t", 1, "{{violations}}") == []


def test_placeholder_with_prose_still_checked() -> None:
    problems = prose_line_problems("t", 1, "正文用{{target}}书写带 generic 词。")
    assert any("outside the derived whitelist" in m for m in messages(problems))


def test_placeholder_with_spaces_not_exempt() -> None:
    problems = prose_line_problems("t", 1, "正文用 {{ some value }} 书写。")
    assert any("outside the derived whitelist" in m for m in messages(problems))


# ---- 表述区路由：英文区判据由使用方按路径分派 ----


def test_english_zone_prose_checked_as_english() -> None:
    assert prose_line_problems("t", 1, "Reply in English only.", zone="english") == []
    problems = prose_line_problems("t", 1, "Reply in 英文 only.", zone="english")
    assert any("pure English" in m for m in messages(problems))


def test_english_zone_keeps_structural_rules() -> None:
    problems = prose_line_problems("t", 1, "use ` note here", zone="english")
    assert any("code segment" in m for m in messages(problems))


def test_markdown_english_zone_routes_lines() -> None:
    src = "### Output Shape\n\nOutput a single JSON object.\n"
    assert markdown_problems("d.md", src, zone="english") == []
    problems = markdown_problems("d.md", "Output a 英文 object.\n", zone="english")
    assert any("pure English" in m for m in messages(problems))


# ---- 行内反引号内容只许英文 ----


def test_markdown_inline_code_chinese_flagged() -> None:
    problems = markdown_problems("d.md", "使用 `快速取词` 功能。\n")
    assert rules(problems) == ["COMMENT-DOC-CODE-ENGLISH"]
    assert problems[0].line == 1


def test_markdown_inline_code_fullwidth_flagged() -> None:
    problems = markdown_problems("d.md", "键 `（注）` 与 `allowed` 同行。\n")
    assert rules(problems) == ["COMMENT-DOC-CODE-ENGLISH"]


def test_markdown_inline_code_english_allowed() -> None:
    # 反引号掩蔽后行内代码不产任何违规；掩蔽空格落在标点前的体例诊断是仓
    # 库档的新覆盖，走提示级基线，不计违规
    problems = markdown_problems("d.md", "运行 `just fmt` 与 `cargo test --workspace`。\n")
    assert [f for f in problems if not f.advisory] == []


def test_commit_message_backtick_chinese_flagged() -> None:
    # 段内容规则贯通提交信息面：段内中文不再静默，落英文规则
    problems = prose_line_problems("t", 1, "见 ` 说明段 ` 一处。")
    assert rules(problems) == ["COMMENT-DOC-CODE-ENGLISH"]


def test_markdown_table_first_column_chinese_code_flagged() -> None:
    problems = markdown_problems("d.md", "| `中文键` | 场景 |\n| --- | --- |\n")
    assert rules(problems) == ["COMMENT-DOC-CODE-ENGLISH"]


def test_markdown_table_later_column_chinese_code_flagged() -> None:
    problems = markdown_problems("d.md", "| 参数 | `中文值` |\n| --- | --- |\n")
    assert rules(problems) == ["COMMENT-DOC-CODE-ENGLISH"]


def test_markdown_reference_definition_backtick_still_checked() -> None:
    problems = markdown_problems("d.md", "[键]: `中文值` 备注\n")
    assert rules(problems) == ["COMMENT-DOC-CODE-ENGLISH"]


# ---- 行内反引号数字形态 ----


# 第 1.1 节对版清单的判罚行：数字主导记号（token）逐例命中数字形态规则
NUMERIC_PENALTY_SPANS = (
    "0",
    "404",
    "1,024",
    "5%",
    "+4.2%",
    "-0.4%",
    "±3.2%",
    "~7%",
    "≤27%",
    "12‰",
    "120ms",
    "120s",
    "27.5MB",
    "8192MiB",
    "15bp",
    "4x",
    "1e-3",
    "1.75.0",
    "0.8.28",
    "0..=100",
    "3:2",
    "1/3",
    "2026-10-30",
    "15:23",
    "#123",
)

# 第 1.1 节对版清单的放行行：标识符与结构记号形态逐例放行；进制字面量与
# 下划线分隔数字是机器记号本体，随规格收窄移出判罚面落放行行
NUMERIC_ALLOWED_SPANS = (
    "just check",
    "u32::MAX",
    "E0599",
    "v1.2",
    "x86_64",
    "utf-8",
    "L1",
    "sha256",
    "cache_key/text_short",
    "#NNN",
    "#[derive]",
    "0x1F",
    "0b1010",
    "30_000",
)


def test_markdown_numeric_spans_flagged() -> None:
    for span in NUMERIC_PENALTY_SPANS:
        problems = markdown_problems("d.md", "数值 `%s` 记录在案。\n" % span)
        assert rules(problems) == ["COMMENT-DOC-CODE-NUMERIC"], span


def test_markdown_numeric_span_surrounding_space_stripped_then_flagged() -> None:
    problems = markdown_problems("d.md", "占比 ` 5% ` 过半。\n")
    assert rules(problems) == ["COMMENT-DOC-CODE-NUMERIC"]
    assert problems[0].evidence == "5%"


def test_markdown_identifier_and_hash_token_spans_allowed() -> None:
    for span in NUMERIC_ALLOWED_SPANS:
        assert markdown_problems("d.md", "记号 `%s` 对照。\n" % span) == [], span


def test_markdown_empty_code_span_allowed() -> None:
    assert markdown_problems("d.md", "空段 `` 不判。\n") == []


def test_numeric_and_english_rules_exclusive_on_one_span() -> None:
    # 含汉字的代码段（span）只落英文规则，纯数字代码段（span）只落数字规则，同段无双条目
    problems = markdown_problems("d.md", "键 `中文0` 混排。\n")
    assert rules(problems) == ["COMMENT-DOC-CODE-ENGLISH"]
    problems = markdown_problems("d.md", "退出码为 `0` 落盘。\n")
    assert rules(problems) == ["COMMENT-DOC-CODE-NUMERIC"]


def test_spans_judged_independently_on_one_line() -> None:
    problems = markdown_problems("d.md", "键 `中文` 与退出码 `0` 同行。\n")
    assert rules(problems) == ["COMMENT-DOC-CODE-ENGLISH", "COMMENT-DOC-CODE-NUMERIC"]


def test_markdown_table_cell_numeric_span_flagged() -> None:
    src = "| 场景 | 数值 |\n| --- | --- |\n| 时延 | `120ms` |\n"
    problems = markdown_problems("d.md", src)
    assert rules(problems) == ["COMMENT-DOC-CODE-NUMERIC"]
    assert problems[0].line == 3


def test_markdown_reference_definition_numeric_span_still_checked() -> None:
    problems = markdown_problems("d.md", "[键]: `120ms` 备注\n")
    assert rules(problems) == ["COMMENT-DOC-CODE-NUMERIC"]


def test_markdown_fence_numeric_span_not_judged() -> None:
    # 未登记语言的围栏整段豁免；已登记语言的围栏注释走代码段规则，数字形态不跟入
    assert markdown_problems("d.md", "```\n数值 `0` 记录在案。\n```\n") == []
    problems = markdown_problems("d.md", "```bash\n# 重试 `3` 次后停止。\n```\n")
    assert rules(problems) == ["COMMENT-DOC-CODE-CODEREF"]


def test_pull_request_body_numeric_span_flagged() -> None:
    findings = check_pr_prose.body_findings("退出码为 `0` 落盘。\n")
    assert len(findings) == 1
    assert findings[0].rule == "PR-PROSE"
    assert "bare number" in findings[0].message
    assert not findings[0].advisory


def test_numeric_span_exempts_machine_forms() -> None:
    # 进制字面量与下划线分隔数字是机器记号本体，落段放行（判罚规格收窄）
    assert markdown_problems("d.md", "进制 `0x1F` 与 `0b1010` 记录在案。\n") == []
    assert markdown_problems("d.md", "分隔 `30_000` 记录在案。\n") == []


def test_coderef_remedy_texts_match_the_stage_one_wording() -> None:
    # 代码引用域的定稿改法文本锁定：补配对、删孤记号与挪记录三路条条收敛，
    # 围栏注释写明整词删除（剥反引号留词落地会派生外文罚），数字形态补比值
    # 与日期的正当形指路，语言改法按行文面口径先译中文、括号只装外文原名并
    # 紧贴译名、机器记号进行内代码、通行词可申请登记裸用
    assert coderef.CODEREF_REMEDY == (
        "complete the pair around the reference (exempt on prose surfaces),"
        " drop the stray mark, or move the sample to the record file"
    )
    assert coderef.CODE_CODEREF_REMEDY == (
        "delete the reference wording or move the sample to the record file"
    )
    assert coderef.CODE_NUMERIC_REMEDY == (
        "move numbers and percentages to the prose; reword what the prose cannot"
        " hold (ratios, dates) with a fullwidth separator, a connected date, or"
        " Chinese wording"
    )
    assert coderef.LANGUAGE_REMEDY == (
        "rewrite the text in Chinese first; hold foreign originals in fullwidth"
        " bracket annotations tight to their translated names, write machine"
        " symbols in inline code, and apply for registered bare use for common"
        " terms"
    )


def test_span_content_rules_apply_on_commit_and_i18n_surfaces() -> None:
    # 段内容判定下沉行级判定单点：提交信息与界面文案表（i18n）词条面自动贯通，
    # 段内中文与数字形态不再静默
    problems = prose_line_problems("commit subject", 1, "键 `中文值` 说明")
    assert rules(problems) == ["COMMENT-DOC-CODE-ENGLISH"]
    problems = prose_line_problems("i18n entry", 1, "退出码 `0` 落盘")
    assert rules(problems) == ["COMMENT-DOC-CODE-NUMERIC"]


def test_unit_whitelist_boundary() -> None:
    # 白名单内后缀判罚（含秒记号，评审补充例）；白名单外字母尾与大小写变体放行（宁漏勿误）
    assert rules(markdown_problems("d.md", "时延 `120ms` 达标。\n")) == ["COMMENT-DOC-CODE-NUMERIC"]
    assert rules(markdown_problems("d.md", "时长 `120s` 达标。\n")) == ["COMMENT-DOC-CODE-NUMERIC"]
    assert rules(markdown_problems("d.md", "提速 `4x` 达标。\n")) == ["COMMENT-DOC-CODE-NUMERIC"]
    assert markdown_problems("d.md", "路程 `120km` 记录在案。\n") == []
    assert markdown_problems("d.md", "倍率 `4y` 记录在案。\n") == []
    assert markdown_problems("d.md", "时延 `120MS` 记录在案。\n") == []


def test_stray_backtick_reports_independent_lesions_same_round() -> None:
    # 孤反引号与章节记号记罚后剥记号字符、余下判定照跑：独立病灶同轮上报，
    # 修完一处不再冒新违规（早退屏蔽消除）；纯英文行的语言早退保留——英文区
    # 的英文判罚不再被孤反引号吞
    problems = prose_line_problems("t", 1, "性能达标由`wgpu合成，通道3收尾。")
    assert rules(problems) == ["PROSE-CODEREF", "PROSE-FOREIGN", "PROSE-PANGU"]
    problems = prose_line_problems("t", 1, "规格见 §2.4 由wgpu驱动。")
    assert rules(problems) == ["PROSE-SECTION-REF", "PROSE-FOREIGN"]
    problems = prose_line_problems("t", 1, "see ` 注释 here", zone="english")
    assert rules(problems) == ["PROSE-CODEREF", "PROSE-ENGLISH"]
