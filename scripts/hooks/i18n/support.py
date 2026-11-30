"""文案域单测的共享夹具：守卫基线重建（四个源码目录加统一装入点、中英两
份词条表与注册表两份语言表）、写入即扫描的调用助手与放行标记常量，供各检
查族的测试文件复用；夹具建在测试框架（pytest）的临时目录，不落版本库。"""

from __future__ import annotations

from pathlib import Path

from i18n import run as _run

MARKER = "i18n:allow"

GUARD_BASES = ("src", "crates/gloss-core/src", "crates/gloss-platform/src")

REGISTRY_DIR = "crates/gloss-core/prompts/wordings"

# 注册表基线：键对齐的中英两份最小语言表，键值形态与判罚面无涉
REGISTRY_ZH_BASELINE = (
    "[repair.frame]\n"
    'header = "输出不符合要求，违约清单如下："\n'
    'row = "{{position}}：{{rule}}——{{action}}"\n'
    "[repair.lang.ForeignRun]\n"
    'action = "将外文词移入括号并补译名"\n'
)
REGISTRY_EN_BASELINE = (
    "[repair.frame]\n"
    'header = "The output does not meet the requirements. Violations:"\n'
    'row = "{{position}}: {{rule}} — {{action}}"\n'
    "[repair.lang.ForeignRun]\n"
    'action = "Move the words into parentheses with a gloss"\n'
)


def make_baseline(tmp_path: Path) -> None:
    """重建守卫基线：四个源码目录加统一装入点、中英两份词条表与注册表
    两份语言表。"""
    for d in GUARD_BASES:
        (tmp_path / d).mkdir(parents=True, exist_ok=True)
    base = tmp_path / "crates/gloss-app/src/ui"
    catalog = tmp_path / "crates/gloss-app/i18n"
    registry = tmp_path / REGISTRY_DIR
    base.mkdir(parents=True, exist_ok=True)
    catalog.mkdir(parents=True, exist_ok=True)
    registry.mkdir(parents=True, exist_ok=True)
    (base / "i18n.rs").write_text('const ZH: &str = include_str!("../../i18n/zh.toml");\n')
    (catalog / "zh.toml").write_text('gloss_app_title = "词汇"\n')
    (catalog / "en.toml").write_text('gloss_app_title = "Gloss"\n')
    (registry / "zh.toml").write_text(REGISTRY_ZH_BASELINE, encoding="utf-8")
    (registry / "en.toml").write_text(REGISTRY_EN_BASELINE, encoding="utf-8")


def scan(
    tmp_path: Path, rel: str, content: str, expect: str | None = None
) -> tuple[list[str], list[str]]:
    """写入夹具文件并运行门禁；入参（expect）为期望出现在输出里的片段（可选）。

    返回（oks、fails）两个清单。基线（四个源码目录、统一装入点（owner）与
    词条表）每次重建。"""
    make_baseline(tmp_path)

    p = tmp_path / rel
    if rel:
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(content + "\n" if content else "", encoding="utf-8")

    oks, fails = _run(str(tmp_path))
    out = "\n".join(oks + fails)
    if expect is not None:
        assert expect in out
    return oks, fails


def assert_pass(tmp_path: Path, rel: str, content: str) -> None:
    _, fails = scan(tmp_path, rel, content)
    assert fails == []


def assert_fail(tmp_path: Path, rel: str, content: str, expect: str | None = None) -> None:
    _, fails = scan(tmp_path, rel, content)
    assert fails
    if expect is not None:
        out = "\n".join(fails)
        assert expect in out
