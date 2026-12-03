"""约束门禁·类型化代数域的单测：线格式解码单点的放行与判罚两侧——放行表
函数体内、测试与基准目录、测试门控属性（cfg test）标注块内的调用放行；属
性贴分号终结条目不吞并后续生产代码，原始字符串整段遮罩，高阶传参与函数指
针别名同在判罚面；字符串与注释内的形态不误报，其余调用点、登记函数缺席
（含只在测试块内同名）与登记文件缺席都判罚，行号来自命中行自身。"""

from __future__ import annotations

from pathlib import Path

from constraints import fixtures, typed_algebra

DECODE_FILE = "crates/gloss-app/src/flow/task.rs"

HEADER = "//! 编排用例·任务段桩。\n"
DRAIN_STUB = "fn drain_events() {\n    while let Some(event) = next() {\n        dispatch(event);\n    }\n}\n"


def write_decode(root: Path, accept_body: str = "fn accept_event() {}\n", extra: str = "") -> None:
    (root / DECODE_FILE).write_text(HEADER + DRAIN_STUB + accept_body + extra, encoding="utf-8")


def test_call_inside_the_registered_decode_function_is_allowed(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        write_decode(
            root,
            "fn accept_event() {\n"
            "    let session = Generation::from_wire(raw);\n"
            "    let probe = ProbeId::from_wire(raw);\n"
            "}\n",
        )

    fixtures.assert_pass(typed_algebra, tmp_path, mutate, "wire decode locality")


def test_call_outside_the_registered_decode_function_is_rejected(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        write_decode(root, extra="fn other() {\n    Generation::from_wire(raw);\n}\n")

    fixtures.assert_fail(typed_algebra, tmp_path, mutate, "outside the registered decode function")


def test_violation_line_points_at_the_call_itself(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        (root / DECODE_FILE).write_text(
            "//! 编排用例·任务段桩。\n"
            "fn drain_events() {}\n"
            "fn accept_event() {}\n"
            "fn first() {}\n"
            "fn second() {\n"
            "    ProbeId::from_wire(raw);\n"
            "}\n",
            encoding="utf-8",
        )

    _, fails = fixtures.run_case(typed_algebra, tmp_path, mutate)
    assert any(f"{DECODE_FILE}:6" in f for f in fails), fails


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
            extra=(
                "#[cfg(test)]\n"
                "mod tests {\n"
                "    fn t() {\n"
                "        Generation::from_wire(raw);\n"
                "    }\n"
                "}\n"
            ),
        )

    fixtures.assert_pass(typed_algebra, tmp_path, mutate)


def test_semicolon_terminated_cfg_test_entry_exempts_nothing(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        write_decode(
            root,
            extra=(
                "#[cfg(test)] use crate::machine::ProbeId;\n"
                "pub fn prod_bypass() {\n"
                "    Generation::from_wire(raw);\n"
                "}\n"
            ),
        )

    fixtures.assert_fail(typed_algebra, tmp_path, mutate, "outside the registered decode function")


def test_semicolon_terminated_const_with_attribute_chain_exempts_nothing(
    tmp_path: Path,
) -> None:
    def mutate(root: Path) -> None:
        write_decode(
            root,
            extra=(
                "#[cfg(test)]\n"
                "#[allow(dead_code)]\n"
                "const X: u8 = 0;\n"
                "pub fn prod_bypass() {\n"
                "    ProbeId::from_wire(raw);\n"
                "}\n"
            ),
        )

    fixtures.assert_fail(typed_algebra, tmp_path, mutate, "outside the registered decode function")


def test_attribute_chain_into_a_fn_body_still_exempts(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        write_decode(
            root,
            extra=(
                "#[cfg(test)]\n#[allow(dead_code)]\nfn t() {\n    Generation::from_wire(raw);\n}\n"
            ),
        )

    fixtures.assert_pass(typed_algebra, tmp_path, mutate)


def test_cfg_test_struct_field_exempts_nothing(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        write_decode(
            root,
            extra=(
                "struct Holder {\n"
                "    live: u64,\n"
                "    #[cfg(test)] counter: usize,\n"
                "}\n"
                "impl Holder {\n"
                "    pub fn prod_bypass() {\n"
                "        let _ = Generation::from_wire(42);\n"
                "    }\n"
                "}\n"
            ),
        )

    fixtures.assert_fail(typed_algebra, tmp_path, mutate, "outside the registered decode function")


def test_cfg_test_literal_field_exempts_nothing(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        write_decode(
            root,
            extra=(
                "fn make() -> Holder {\n"
                "    Holder {\n"
                "        live: 0,\n"
                "        #[cfg(test)] counter: 0,\n"
                "    }\n"
                "}\n"
                "pub fn prod_bypass() {\n"
                "    let _ = Generation::from_wire(42);\n"
                "}\n"
            ),
        )

    fixtures.assert_fail(typed_algebra, tmp_path, mutate, "outside the registered decode function")


def test_cfg_test_fn_with_array_param_is_exempt(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        write_decode(
            root,
            extra=(
                "#[cfg(test)]\n"
                "fn helper(arr: [u8; 4]) {\n"
                "    let _ = Generation::from_wire(1);\n"
                "}\n"
            ),
        )

    fixtures.assert_pass(typed_algebra, tmp_path, mutate)


def test_registered_decode_function_directly_attr_cfg_test_is_rejected(
    tmp_path: Path,
) -> None:
    def mutate(root: Path) -> None:
        write_decode(
            root,
            accept_body="",
            extra=("#[cfg(test)]\nfn accept_event() {}\n"),
        )

    fixtures.assert_fail(typed_algebra, tmp_path, mutate, "registered decode function")


def test_raw_string_is_masked_without_false_report(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        write_decode(
            root,
            extra=(
                'const DOC: &str = r#"quote " and Generation::from_wire(0) inside raw"#;\n'
                'const RE: &str = r#""(?:[^"\\\\\\n]|\\\\.)*""#;\n'
            ),
        )

    fixtures.assert_pass(typed_algebra, tmp_path, mutate)


def test_raw_string_does_not_shadow_the_following_code(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        write_decode(
            root,
            extra=(
                'const RE: &str = r#""(?:[^"\\\\\\n]|\\\\.)*""#;\n'
                "pub fn prod_bypass() {\n"
                "    let _ = Generation::from_wire(42);\n"
                "}\n"
            ),
        )

    fixtures.assert_fail(typed_algebra, tmp_path, mutate, "outside the registered decode function")


def test_higher_order_passing_of_the_wire_decoder_is_rejected(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        write_decode(
            root,
            extra=("pub fn prod_hof(raw: &[u64]) {\n    raw.map(Generation::from_wire);\n}\n"),
        )

    fixtures.assert_fail(typed_algebra, tmp_path, mutate, "outside the registered decode function")


def test_function_pointer_alias_of_the_wire_decoder_is_rejected(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        write_decode(
            root,
            extra=(
                "fn other() {\n    let alias: fn(u64) -> Generation = Generation::from_wire;\n}\n"
            ),
        )

    fixtures.assert_fail(typed_algebra, tmp_path, mutate, "outside the registered decode function")


def test_definition_and_non_code_forms_do_not_hit(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        write_decode(
            root,
            extra=(
                "fn from_wire(raw: u64) -> Self {\n"
                "    Self(raw)\n"
                "}\n"
                "fn shapes() {\n"
                '    let s = "Generation::from_wire(x)";\n'
                "    // Generation::from_wire(x)\n"
                "}\n"
            ),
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
            extra=("fn other<'a>(x: &'a str) {\n    Generation::from_wire(raw);\n}\n"),
        )

    fixtures.assert_fail(typed_algebra, tmp_path, mutate, "outside the registered decode function")


def test_registered_decode_function_missing_is_rejected(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        write_decode(root, accept_body="fn renamed_away() {}\n")

    fixtures.assert_fail(typed_algebra, tmp_path, mutate, "registered decode function")


def test_registered_decode_function_shadowed_by_cfg_test_block_is_rejected(
    tmp_path: Path,
) -> None:
    def mutate(root: Path) -> None:
        write_decode(
            root,
            accept_body="",
            extra=("#[cfg(test)]\nmod shadow {\n    fn accept_event() {}\n}\n"),
        )

    fixtures.assert_fail(typed_algebra, tmp_path, mutate, "registered decode function")


def test_registered_decode_file_missing_is_rejected(tmp_path: Path) -> None:
    def mutate(root: Path) -> None:
        (root / DECODE_FILE).unlink()

    fixtures.assert_fail(typed_algebra, tmp_path, mutate, "registered decode file")
