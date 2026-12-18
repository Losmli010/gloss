"""文档门禁（check_docs）的测试：表述区路由与书写纪律改接的契约锁定。

被测入口是文档子门禁的模块函数：区归属按路径分派（提示词目录下英文模板目
录落英文区，其余标记语言文档落中文区）；字符级主体判定经中英两区适配器整
批审计——判罚入口登记即刻返回、会话收尾整批解析回填，引擎发现按映射表折
回门禁标识并落回文档路径与行号；会话未开即受检当场报错，失败关闭不静默降
级。引擎交互用注入应答的客户端替身，不起真实引擎；判定语义归规范包的规则
用例与全仓散文对拍，子进程协议归客户端单测，本件只锁文档门禁的改接契约。
"""

from __future__ import annotations

import os

import plumb_engine
import pytest
from language_spec import chinese, english
from language_spec.coderef import ZONE_CHINESE, ZONE_ENGLISH

from comments import check_docs


def stub_audit(monkeypatch: pytest.MonkeyPatch, findings: list[dict]) -> None:
    """审计客户端替身：二进制定位给桩路径，审计批送出的每行回同一份注入发
    现清单——发现按行身份回配的回填链照真走，子进程层不在本件。"""

    def check(binary: str, profile: str, rows: list[dict]) -> dict[str, list[dict]]:
        return {row["id"]: [dict(item) for item in findings] for row in rows}

    monkeypatch.setattr(plumb_engine, "resolve_binary", lambda repo_root=None: "plumb-stub")
    monkeypatch.setattr(plumb_engine, "check", check)


def test_prose_zone_routes_prompts_en_templates_to_english_zone() -> None:
    assert (
        check_docs.prose_zone(os.path.join("crates", "gloss-core", "prompts", "en", "word_card.md"))
        == ZONE_ENGLISH
    )
    assert (
        check_docs.prose_zone(os.path.join("crates", "gloss-core", "prompts", "zh", "word_card.md"))
        == ZONE_CHINESE
    )
    assert check_docs.prose_zone(os.path.join("docs", "tests", "bdd.md")) == ZONE_CHINESE


def test_chinese_discipline_findings_arrive_at_session_flush(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    stub_audit(
        monkeypatch, [{"rule": "C2-029.punctuation.bracket-unclosed", "start": 9, "end": 10}]
    )
    with chinese.engine_session(), english.engine_session():
        immediate = check_docs.check("docs/demo.md", "划词翻译的顶层注记（未收束一例。\n")
        findings = chinese.flush_pending() + english.flush_pending()
    assert immediate == []
    assert [(f.rule, f.path, f.line) for f in findings] == [
        ("PROSE-GLOSS-UNPAIRED", "docs/demo.md", 1)
    ]
    assert findings[0].evidence == "（"
    assert findings[0].advisory is False


def test_english_zone_findings_arrive_at_session_flush(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    rel = os.path.join("crates", "gloss-core", "prompts", "en", "word_card.md")
    stub_audit(monkeypatch, [{"rule": "C5-035.mixed.hanzi-residue", "start": 9, "end": 11}])
    with chinese.engine_session(), english.engine_session():
        immediate = check_docs.check(rel, "Reply in 英文 only.\n")
        findings = chinese.flush_pending() + english.flush_pending()
    assert immediate == []
    assert [(f.rule, f.path, f.line) for f in findings] == [("PROSE-ENGLISH", rel, 1)]
    assert findings[0].evidence == "英文"
    assert findings[0].advisory is False


def test_check_outside_engine_session_fails_closed() -> None:
    with pytest.raises(RuntimeError):
        check_docs.check("docs/demo.md", "中文正文一例。")
    with pytest.raises(RuntimeError):
        check_docs.check(
            os.path.join("crates", "gloss-core", "prompts", "en", "word_card.md"),
            "Reply in English only.",
        )
