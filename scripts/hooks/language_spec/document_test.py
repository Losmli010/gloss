"""文档适配器的单测：整篇输入面的构建（块级掩蔽与外部区域、标题标记、行内
掩蔽的行界、列举与序次记号保留、逐位对齐）、会话两相的守界（未开即登记、
未闭即解析、会话不嵌套）、引擎发现到门禁条目的折算（提示级标识与警告通道、
跨度落回文档行号、证据随掩蔽全文切取）、文档规范基线过滤（存量静默、多出
照报）与引擎缺席的失败关闭。引擎交互用可执行的行协议替身，不起真实引擎；
判定语义归规范包的规则用例与文档差分对拍，本件只锁适配器机制。"""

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

from language_spec import document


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


# ---- 整篇输入面 ----


def test_prose_stream_preserves_length_and_newlines() -> None:
    src = "# 标题一\n\n正文一段。\n\n```bash\n代码一\n```\n"
    stream = document.prose_stream(src)
    assert len(stream.text) == len(src.replace("\r\n", "\n").replace("\r", "\n"))
    assert stream.text.count("\n") == src.count("\n")


def test_prose_stream_masks_fences_and_reports_the_region_opaque() -> None:
    src = "正文一行。\n\n```text\n1.1.1 代码里的假标题\n如图 9 所示\n```\n\n正文二行。\n"
    stream = document.prose_stream(src)
    lines = stream.text.split("\n")
    assert lines[2].strip() == "" and lines[3].strip() == "" and lines[4].strip() == ""
    assert stream.opaque == ((7, 7 + len("```text\n1.1.1 代码里的假标题\n如图 9 所示\n```\n")),)


def test_prose_stream_marks_headings_with_levels_and_masks_the_marks() -> None:
    src = "# 1. 总则\n\n## 1.1 编制依据 ##\n\n正文一行。\n"
    stream = document.prose_stream(src)
    lines = stream.text.split("\n")
    assert lines[0].startswith("  ") and "1. 总则" in lines[0]
    assert lines[2].startswith("   ") and lines[2].rstrip().endswith("编制依据")
    assert stream.headings == ((2, 7, 1), (12, 20, 2))


def test_prose_stream_marks_setext_headings_and_blanks_the_underline() -> None:
    src = "2.1 总则\n========\n\n正文一行。\n"
    stream = document.prose_stream(src)
    lines = stream.text.split("\n")
    assert lines[1].strip() == ""
    assert stream.headings == ((0, 6, 1),)


def test_prose_stream_keeps_list_and_ordinal_markers_visible() -> None:
    src = "1、加强领导；\n\n（一）落实责任。\n\n- 甲项\n* 乙项\n\n1. 数字列举\n"
    stream = document.prose_stream(src)
    for line in stream.text.split("\n"):
        if line.strip():
            assert line.lstrip()[0] in "1（-*", "列举与序次记号不掩蔽：%r" % line


def test_prose_stream_masks_inline_structures_within_lines_only() -> None:
    src = "见[说明](x.md)与 `代码` 及 **强调** 与 *斜体*。\n\n* 单星列举\n"
    stream = document.prose_stream(src)
    lines = stream.text.split("\n")
    assert "[" not in lines[0] and "`" not in lines[0]
    assert "说明" not in lines[0], "链接连目标带标签整段掩蔽"
    assert "强调" in lines[0] and "斜体" in lines[0], "强调只剥定界符，内容保留"
    assert lines[2].lstrip().startswith("*"), "落单单星是列举记号，保留"


def test_prose_stream_blanks_table_frames_and_keeps_cell_content() -> None:
    src = "| 列一 | 列二 |\n| --- | --- |\n| 甲 | 乙 |\n"
    stream = document.prose_stream(src)
    lines = stream.text.split("\n")
    assert "|" not in stream.text
    assert lines[1].strip() == "", "目次分隔行整行掩蔽"
    assert "列一" in lines[0] and "甲" in lines[2]


def test_prose_stream_masks_blockquotes_and_reference_definitions() -> None:
    src = "> 引用一行。\n\n[label]: https://example.com\n"
    stream = document.prose_stream(src)
    lines = stream.text.split("\n")
    assert lines[0].lstrip().startswith("引用"), "引用条记号掩蔽"
    assert lines[2].strip() == "", "引用定义行整行掩蔽"


# ---- 会话两相守界 ----


def test_document_problems_outside_session_fails_closed() -> None:
    with pytest.raises(RuntimeError):
        document.document_problems("docs/demo.md", "# 标题\n\n正文。\n")


def test_flush_outside_session_fails_closed() -> None:
    with pytest.raises(RuntimeError):
        document.flush_pending()


def test_engine_session_refuses_nesting() -> None:
    with document.engine_session():
        with pytest.raises(RuntimeError):
            with document.engine_session():
                pass


def test_empty_stream_registers_nothing(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("PLUMB_BIN", "plumb-stub-absent")
    with document.engine_session():
        assert document.document_problems("docs/demo.md", "<!-- -->\n") == []
        assert document.flush_pending() == []


# ---- 折算与基线 ----


def test_document_findings_arrive_at_session_flush_as_advisory(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    stub = write_stub_bin(
        str(tmp_path / "plumb-stub"),
        stub_echoing(
            json.dumps(
                [
                    {
                        "rule": "C4-003.style.number-repeat",
                        "start": 2,
                        "end": 7,
                    }
                ]
            )
        ),
    )
    monkeypatch.setenv("PLUMB_BIN", stub)
    with document.engine_session():
        assert document.document_problems("docs/demo.md", "# 1. 总则\n\n正文。\n") == []
        findings = document.flush_pending()
    assert [(f.rule, f.path, f.advisory) for f in findings] == [
        ("PROSE-DOCUMENT", "docs/demo.md", True)
    ]
    assert findings[0].line == 1
    assert findings[0].evidence == "1. 总则"
    assert findings[0].message.startswith("document norm (C4-003.style.number-repeat)")


def test_document_findings_map_spans_back_to_document_lines(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    offset = len("# 1. 总则\n\n正文。\n\n第二段开头")
    stub = write_stub_bin(
        str(tmp_path / "plumb-stub"),
        stub_echoing(
            json.dumps([{"rule": "C4-015.style.xref-mismatch", "start": offset, "end": offset + 4}])
        ),
    )
    monkeypatch.setenv("PLUMB_BIN", stub)
    with document.engine_session():
        document.document_problems(
            "docs/demo.md", "# 1. 总则\n\n正文。\n\n第二段开头如图 9 所示。\n"
        )
        findings = document.flush_pending()
    assert findings[0].line == 5


def test_document_baseline_silences_stock_and_reports_excess(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    stub = write_stub_bin(
        str(tmp_path / "plumb-stub"),
        stub_echoing(
            json.dumps(
                [
                    {"rule": "C4-001.style.depth-skip", "start": 0, "end": 2},
                    {"rule": "C4-001.style.depth-skip", "start": 4, "end": 6},
                ]
            )
        ),
    )
    monkeypatch.setenv("PLUMB_BIN", stub)
    baseline = str(tmp_path / "prose_document_baseline.toml")
    monkeypatch.setattr(document, "BASELINE_PATH", baseline)
    prose_norm.write(
        [
            prose_norm.Entry(
                path="docs/demo.md",
                rule="C4-001.style.depth-skip",
                max=1,
                registered="2026-12-20",
            )
        ],
        baseline,
        prose_norm.DOCUMENT_HEADER,
    )
    with document.engine_session():
        document.document_problems("docs/demo.md", "# 标题\n\n正文。\n")
        findings = document.flush_pending()
    assert len(findings) == 1, "上限之内静默、多出照报"
    assert findings[0].advisory is True


def test_flush_accumulates_the_tally_for_the_doctor(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    stub = write_stub_bin(
        str(tmp_path / "plumb-stub"),
        stub_echoing(
            json.dumps(
                [
                    {"rule": "C4-001.style.depth-skip", "start": 0, "end": 2},
                    {"rule": "C4-001.style.depth-skip", "start": 4, "end": 6},
                ]
            )
        ),
    )
    monkeypatch.setenv("PLUMB_BIN", stub)
    monkeypatch.setattr(document, "LAST_TALLY", {})
    with document.engine_session():
        document.document_problems("docs/demo.md", "# 标题\n\n正文。\n")
        document.flush_pending()
    assert document.LAST_TALLY == {("docs/demo.md", "C4-001.style.depth-skip"): 2}


def test_engine_unavailable_fails_closed(monkeypatch: pytest.MonkeyPatch) -> None:
    def absent(repo_root: str | None = None) -> str:
        raise plumb_engine.EngineUnavailable("plumb binary not found (fixture)")

    monkeypatch.setattr(plumb_engine, "resolve_binary", absent)
    with document.engine_session():
        document.document_problems("docs/demo.md", "# 标题\n\n正文。\n")
        with pytest.raises(SystemExit) as exc:
            document.flush_pending()
    assert exc.value.code == gate_report.EXIT_INFRA
