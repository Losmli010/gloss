"""约束门禁单测的共享夹具：最小工作区基线、清单与文本变异助手、按领域模块
驱动的用例助手；各领域单测经用例助手建夹具、变异后运行被测模块，断言通过
与失败两个清单。夹具建在测试框架（pytest）的临时目录，残留标记用例另建一
次性版本库。
"""

from __future__ import annotations

import shutil
from collections.abc import Callable
from pathlib import Path
from types import ModuleType


def insert_after_section(path: Path, section: str, text: str) -> None:
    lines = path.read_text(encoding="utf-8").split("\n")
    out = []
    for line in lines:
        out.append(line)
        if line == section:
            out.append(text)
    path.write_text("\n".join(out), encoding="utf-8")


def replace_line(path: Path, old: str, new: str) -> None:
    lines = path.read_text(encoding="utf-8").split("\n")
    lines = [new if line == old else line for line in lines]
    path.write_text("\n".join(lines), encoding="utf-8")


def write_manifest(path: Path, name: str, deps: str = "") -> None:
    content = (
        '[package]\nname = "%s"\nversion.workspace = true\n'
        "edition.workspace = true\n\n[dependencies]\n\n[lints]\nworkspace = true" % name
    )
    path.write_text(content, encoding="utf-8")
    if deps:
        insert_after_section(path, "[dependencies]", deps)


def new_fixture(root: Path, agents_body: str | None = None) -> None:
    (root / "crates/gloss-core/src").mkdir(parents=True)
    (root / "crates/gloss-platform").mkdir()
    (root / "crates/gloss-app").mkdir()

    (root / "Cargo.toml").write_text(
        '[package]\nname = "gloss"\nversion.workspace = true\nedition.workspace = true\n'
        "\n[dependencies]\n\n[workspace]\n"
        'members = ["crates/gloss-core", "crates/gloss-platform", "crates/gloss-app"]\n'
        '\n[workspace.package]\nversion = "0.1.0"\nedition = "2024"',
        encoding="utf-8",
    )
    insert_after_section(
        root / "Cargo.toml", "[dependencies]", 'gloss-core = { path = "crates/gloss-core" }'
    )

    write_manifest(
        root / "crates/gloss-core/Cargo.toml",
        "gloss-core",
        'serde = { version = "1", default-features = false }\n'
        'tracing = { version = "0.1", default-features = false }',
    )
    write_manifest(
        root / "crates/gloss-platform/Cargo.toml",
        "gloss-platform",
        'gloss-core = { path = "../gloss-core" }\n'
        'toml = { version = "0.8", default-features = false }',
    )
    write_manifest(
        root / "crates/gloss-app/Cargo.toml",
        "gloss-app",
        'gloss-core = { path = "../gloss-core" }',
    )
    plumb_src = root / "crates/gloss-plumb/src"
    (plumb_src / "core").mkdir(parents=True)
    (plumb_src / "scan").mkdir(parents=True)
    write_manifest(root / "crates/gloss-plumb/Cargo.toml", "gloss-plumb")
    (plumb_src / "lib.rs").write_text("mod core;\nmod scan;\n", encoding="utf-8")
    (plumb_src / "core/mod.rs").write_text("pub fn val() -> u32 { 1 }\n", encoding="utf-8")
    (plumb_src / "scan/mod.rs").write_text("use crate::core::val;\n", encoding="utf-8")

    (root / "crates/gloss-core/src/log.rs").write_text('tracing::info!("ready");\n')
    # 语言规范判罚树的夹具：语言规范域按判罚树扫描，判罚面为空按失败关闭退出，
    # 基线夹具须携带最小判罚文件（无字符面字面量，字符事实自数据面派生）
    judge_file = root / "crates/gloss-core/src/pipeline/lang_gate.rs"
    judge_file.parent.mkdir(parents=True)
    judge_file.write_text(
        "//! 正文判定桩：字符事实自数据源派生。\npub fn judge(c: char) -> bool {\n"
        "    c.is_alphabetic()\n}\n",
        encoding="utf-8",
    )
    # 语言规范事实表夹具：语言规范域的判罚模式自事实表面动态构建，事实表目
    # 录缺席即失败关闭，基线夹具须携带最小判据面（面成员只作扫描面，不判语
    # 言）；注记括号锚点判定面是必读面，缺席按损坏处置
    facts_dir = root / "crates/gloss-plumb/pack/facts"
    facts_dir.mkdir(parents=True)
    for name, kind, face in (
        ("zh_chars", "char_sets", '[faces]\npunct = "，。"\n'),
        ("en_chars", "char_sets", '[faces]\npunct = "."\n'),
        (
            "digit_attached",
            "char_sets",
            '[faces]\nafter_shared = "%"\nafter_zh = "℃"\n'
            'before_shared = "¥"\nbefore_zh = "￥"\nbetween = "."\n',
        ),
        ("gloss_anchor", "char_sets", 'runs = ["目的"]\n\n[faces]\nfunction_words = "的"\n'),
        ("shared_math", "char_sets", '[faces]\nmath = "="\n'),
        ("curly_pair", "curly_pair", 'open = "“"\nclose = "”"\n'),
        ("sentence_finals", "char_sets", '[faces]\nfinals = "。!"\n'),
        ("dash_ellipsis", "char_sets", '[faces]\nfamily = "…"\n'),
    ):
        (facts_dir / f"{name}.toml").write_text(
            f'kind = "{kind}"\n\n{face}\n[meta]\nname = "{name}"\ntitle = "{name}"\n',
            encoding="utf-8",
        )
    # 第三方依赖的使用证据（依赖无死条目检查的基线）：
    # 核心库（gloss-core）的序列化库（serde）经派生宏使用，平台适配层（gloss-platform）的配置解析经完整路径使用。
    (root / "crates/gloss-core/src/lib.rs").write_text(
        "#[derive(serde::Deserialize)]\npub struct Config;\n"
    )
    (root / "crates/gloss-platform/src").mkdir()
    (root / "crates/gloss-platform/src/lib.rs").write_text(
        'let _v: String = toml::from_str("k = 1").unwrap();\n'
    )

    # 类型化代数域的放行表基线：解码单点登记文件在场且函数体内无还原调用，
    # 登记物缺席按放行表漂移判罚
    decode_file = root / "crates/gloss-app/src/flow/task.rs"
    decode_file.parent.mkdir(parents=True)
    decode_file.write_text(
        "//! 编排用例·任务段桩。\nfn drain_events() {}\nfn accept_event() {}\n",
        encoding="utf-8",
    )

    # 桩副本目录夹具：让“桩副本一致”检查有可比对象
    for crate in ("gloss-core", "gloss-app"):
        (root / "crates" / crate / "tests/stubs").mkdir(parents=True)
    engine = root / "crates/gloss-core/tests/stubs/engine.rs"
    engine.write_text("engine stub\n")
    shutil.copyfile(engine, root / "crates/gloss-app/tests/stubs/engine.rs")
    for crate in ("gloss-core", "gloss-app"):
        (root / "crates" / crate / "tests/stubs/ports.rs").write_text(
            "/// 内存版配置存储桩\npub struct MemoryConfigStore;\n"
        )

    if agents_body is not None:
        (root / "AGENTS.md").write_text(agents_body + "\n", encoding="utf-8")
    else:
        (root / "AGENTS.md").write_text(
            "gloss、gloss-core、gloss-platform、gloss-app、gloss-plumb 的依赖方向见下。\n",
            encoding="utf-8",
        )


def add_dep(path: Path, text: str) -> None:
    insert_after_section(path, "[dependencies]", text)


def run_case(
    module: ModuleType, tmp_path: Path, mutate: Callable[[Path], None] | None = None
) -> tuple[list[str], list[str]]:
    new_fixture(tmp_path)
    if mutate is not None:
        mutate(tmp_path)
    return module.run(str(tmp_path))


def assert_pass(
    module: ModuleType,
    tmp_path: Path,
    mutate: Callable[[Path], None] | None = None,
    needle: str | None = None,
) -> None:
    oks, fails = run_case(module, tmp_path, mutate)
    assert fails == []
    if needle is not None:
        assert any(needle in o for o in oks)


def assert_fail(
    module: ModuleType,
    tmp_path: Path,
    mutate: Callable[[Path], None] | None = None,
    needle: str | None = None,
) -> None:
    oks, fails = run_case(module, tmp_path, mutate)
    assert fails
    if needle is not None:
        assert needle in "\n".join(fails)
