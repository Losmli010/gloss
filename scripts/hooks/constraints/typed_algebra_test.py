"""约束门禁·类型化代数域的单测：线格式解码单点的放行与判罚两侧——放行表
函数体内、测试与基准目录、测试门控属性（cfg test）标注块内的调用放行，字
符串与注释内的形态不误报，其余调用点、登记函数缺席与登记文件缺席都判罚，
行号来自命中行自身。"""

from __future__ import annotations

from pathlib import Path

from constraints import fixtures, typed_algebra

DECODE_FILE = "crates/gloss-app/src/flow/task.rs"


def write_decode(root: Path, body: str) -> None:
    (root / DECODE_FILE).write_text(
        "//! 编排用例·任务段桩。\n" + body + "fn accept_event() {}\n", encoding="utf-8"
    )


def test_call_inside_the_registered_decode_function_is_allowed(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        write_decode(
            root,
            "fn drain_events() {\n"
            "    let session = Generation::from_wire(raw);\n"
            "    let probe = ProbeId::from_wire(raw);\n"
            "}\n",
        )

    fixtures.assert_pass(typed_algebra, tmp_path, mutate, "wire decode locality")


def test_call_outside_the_registered_decode_function_is_rejected(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        write_decode(
            root,
            "fn drain_events() {}\nfn other() {\n    Generation::from_wire(raw);\n}\n",
        )

    fixtures.assert_fail(typed_algebra, tmp_path, mutate, "outside the registered decode function")


def test_violation_line_points_at_the_call_itself(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        write_decode(
            root,
            "fn drain_events() {}\nfn first() {}\nfn second() {\n    ProbeId::from_wire(raw);\n}\n",
        )

    _, fails = fixtures.run_case(typed_algebra, tmp_path, mutate)
    assert any(f"{DECODE_FILE}:5" in f for f in fails), fails


def test_call_in_a_test_directory_is_exempt(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        tests_dir = root / "crates/gloss-app/tests"
        tests_dir.mkdir(parents=True, exist_ok=True)
        (tests_dir / "pipeline.rs").write_text("Generation::from_wire(raw);\n", encoding="utf-8")

    fixtures.assert_pass(typed_algebra, tmp_path, mutate)


def test_call_in_a_bench_directory_is_exempt(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        bench_dir = root / "benches"
        bench_dir.mkdir(parents=True, exist_ok=True)
        (bench_dir / "clone.rs").write_text(
            "fn drive() {\n    Generation::from_wire(raw);\n}\n", encoding="utf-8"
        )

    fixtures.assert_pass(typed_algebra, tmp_path, mutate)


def test_call_inside_a_cfg_test_block_is_exempt(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        write_decode(
            root,
            "fn drain_events() {}\n"
            "#[cfg(test)]\n"
            "mod tests {\n"
            "    fn t() {\n"
            "        Generation::from_wire(raw);\n"
            "    }\n"
            "}\n",
        )

    fixtures.assert_pass(typed_algebra, tmp_path, mutate)


def test_definition_and_non_code_forms_do_not_hit(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        write_decode(
            root,
            "fn drain_events() {}\n"
            "fn from_wire(raw: u64) -> Self {\n"
            "    Self(raw)\n"
            "}\n"
            "fn shapes() {\n"
            '    let s = "Generation::from_wire(x)";\n'
            "    // Generation::from_wire(x)\n"
            "    let gen: fn(u64) -> Generation = Generation::from_wire;\n"
            "}\n",
        )
        types_dir = root / "crates/gloss-app/src/machine"
        types_dir.mkdir(parents=True, exist_ok=True)
        (types_dir / "types.rs").write_text(
            "//! 状态词汇表桩。\n"
            "impl Generation {\n"
            "    pub fn from_wire(raw: u64) -> Self {\n"
            "        Self(raw)\n"
            "    }\n"
            "}\n",
            encoding="utf-8",
        )

    fixtures.assert_pass(typed_algebra, tmp_path, mutate)


def test_lifetime_apostrophe_does_not_break_the_scan(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        write_decode(
            root,
            "fn drain_events() {}\n"
            "fn other<'a>(x: &'a str) {\n"
            "    Generation::from_wire(raw);\n"
            "}\n",
        )

    fixtures.assert_fail(typed_algebra, tmp_path, mutate, "outside the registered decode function")


def test_registered_decode_function_missing_is_rejected(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        write_decode(root, "fn renamed_away() {}\n")

    fixtures.assert_fail(typed_algebra, tmp_path, mutate, "registered decode function")


def test_registered_decode_file_missing_is_rejected(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        (root / DECODE_FILE).unlink()

    fixtures.assert_fail(typed_algebra, tmp_path, mutate, "registered decode file")
