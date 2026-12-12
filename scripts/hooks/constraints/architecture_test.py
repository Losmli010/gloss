"""约束门禁·架构域的单测：依赖方向允许边、核心库红线、包名登记、评测资产
隔离与规范分包治理（纯度白名单、模块分层方向）逐条覆盖——违规必须被拒，
合法形态必须放行，判罚行号必须来自条目自身。
"""

from __future__ import annotations

from pathlib import Path

from constraints import architecture, fixtures


def test_core_depends_on_platform_rejected(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        fixtures.add_dep(
            root / "crates/gloss-core/Cargo.toml", 'gloss-platform = { path = "../gloss-platform" }'
        )

    fixtures.assert_fail(architecture, tmp_path, mutate, "must not depend on gloss-platform")


def test_core_depends_on_winit_redline(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        fixtures.add_dep(
            root / "crates/gloss-core/Cargo.toml",
            'winit = { version = "0.30", default-features = false }',
        )

    fixtures.assert_fail(architecture, tmp_path, mutate, "red-line, forbidden")


def test_core_depends_on_wgpu_core_prefix_match(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        fixtures.add_dep(
            root / "crates/gloss-core/Cargo.toml",
            'wgpu-core = { version = "30", default-features = false }',
        )

    fixtures.assert_fail(architecture, tmp_path, mutate, "red-line, forbidden")


def test_platform_depends_on_app_rejected(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        fixtures.add_dep(
            root / "crates/gloss-platform/Cargo.toml", 'gloss-app = { path = "../gloss-app" }'
        )

    fixtures.assert_fail(architecture, tmp_path, mutate, "must not depend on gloss-app")


def test_app_depends_on_platform_rejected(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        fixtures.add_dep(
            root / "crates/gloss-app/Cargo.toml", 'gloss-platform = { path = "../gloss-platform" }'
        )

    fixtures.assert_fail(architecture, tmp_path, mutate, "must not depend on gloss-platform")


def test_depends_on_unregistered_crate(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        (root / "crates/gloss-util").mkdir()
        fixtures.write_manifest(root / "crates/gloss-util/Cargo.toml", "gloss-util")
        fixtures.add_dep(
            root / "crates/gloss-app/Cargo.toml", 'gloss-util = { path = "../gloss-util" }'
        )

    fixtures.assert_fail(architecture, tmp_path, mutate, "must not depend on gloss-util")


def test_crate_missing_from_agents_md(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        (root / "AGENTS.md").write_text("gloss 与 gloss-core 的依赖方向见下。\n", encoding="utf-8")

    fixtures.assert_fail(architecture, tmp_path, mutate, "missing from")


def test_production_crate_depends_on_eval_rejected(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        fixtures.add_dep(
            root / "crates/gloss-app/Cargo.toml", 'gloss-eval = { path = "../gloss-eval" }'
        )

    # 行号必须来自评测包（gloss-eval）条目自身（插在依赖段标题后的第 7 行），不是上游循环遗留的陈旧值
    _, fails = fixtures.run_case(architecture, tmp_path, mutate)
    assert any(
        "must stay out of the production dependency graph" in f
        and "crates/gloss-app/Cargo.toml:7" in f
        for f in fails
    )


def test_production_code_includes_eval_asset_rejected(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        (root / "crates/gloss-core/src/lib.rs").write_text(
            'const X: &str = include_str!("../../gloss-eval/datasets/lang_gate.jsonl");\n'
        )

    fixtures.assert_fail(
        architecture, tmp_path, mutate, "embeds a gloss-eval asset into production code"
    )


def test_plumb_third_party_dep_outside_whitelist_rejected(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        fixtures.add_dep(
            root / "crates/gloss-plumb/Cargo.toml",
            'tracing = { version = "0.1", default-features = false }',
        )

    _, fails = fixtures.run_case(architecture, tmp_path, mutate)
    assert any("outside the whitelist" in f and "tracing" in f for f in fails)


def test_plumb_dep_inside_whitelist_passes(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        fixtures.add_dep(
            root / "crates/gloss-plumb/Cargo.toml",
            'regex = { version = "1", default-features = false }',
        )

    fixtures.assert_pass(
        architecture,
        tmp_path,
        mutate,
        "plumb purity whitelist (1 third-party dependency declarations checked)",
    )


def test_plumb_depends_on_workspace_crate_rejected(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        fixtures.add_dep(
            root / "crates/gloss-plumb/Cargo.toml", 'gloss-core = { path = "../gloss-core" }'
        )

    fixtures.assert_fail(
        architecture, tmp_path, mutate, "gloss-plumb must not depend on gloss-core"
    )


def test_plumb_layer_direction_off_edge_rejected(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        (root / "crates/gloss-plumb/src/scan/mod.rs").write_text(
            "use crate::solve::schedule;\n", encoding="utf-8"
        )

    _, fails = fixtures.run_case(architecture, tmp_path, mutate)
    assert any("module layer direction: scan must not reference solve" in f for f in fails)


def test_plumb_layer_direction_unregistered_module_rejected(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        (root / "crates/gloss-plumb/src/scan/mod.rs").write_text(
            "let _x = crate::log::sink;\n", encoding="utf-8"
        )

    _, fails = fixtures.run_case(architecture, tmp_path, mutate)
    assert any("references unregistered top-level module log" in f for f in fails)


def test_plumb_layer_direction_lib_root_is_exempt(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        (root / "crates/gloss-plumb/src/lib.rs").write_text(
            "mod core;\nmod scan;\npub use crate::pack;\n", encoding="utf-8"
        )

    fixtures.assert_pass(architecture, tmp_path, mutate, "plumb module layer direction")


def test_plumb_layer_direction_same_layer_reference_passes(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        (root / "crates/gloss-plumb/src/scan/mod.rs").write_text(
            "use crate::scan::region;\nuse crate::core::val;\n", encoding="utf-8"
        )

    fixtures.assert_pass(architecture, tmp_path, mutate, "plumb module layer direction")


def test_plumb_dev_dependency_outside_whitelist_passes(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        fixtures.insert_after_section(
            root / "crates/gloss-plumb/Cargo.toml",
            "[dependencies]",
            '[dev-dependencies]\nproptest = { version = "1", default-features = false }\n',
        )

    fixtures.assert_pass(
        architecture,
        tmp_path,
        mutate,
        "plumb purity whitelist (0 third-party dependency declarations checked)",
    )


def test_plumb_build_dependency_outside_whitelist_rejected(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        fixtures.insert_after_section(
            root / "crates/gloss-plumb/Cargo.toml",
            "[dependencies]",
            '[build-dependencies]\nprost_build = { version = "0.13", default-features = false }\n',
        )

    _, fails = fixtures.run_case(architecture, tmp_path, mutate)
    assert any("outside the whitelist" in f and "prost_build" in f for f in fails)


def test_plumb_unregistered_module_file_rejected(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        (root / "crates/gloss-plumb/src/rogue.rs").write_text(
            "use crate::solve::schedule;\n", encoding="utf-8"
        )
        (root / "crates/gloss-plumb/src/lib.rs").write_text(
            "mod core;\nmod rogue;\nmod scan;\n", encoding="utf-8"
        )

    _, fails = fixtures.run_case(architecture, tmp_path, mutate)
    assert any("not registered in the layer table" in f and "rogue.rs" in f for f in fails)
