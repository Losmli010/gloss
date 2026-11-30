"""文案域命令入口的反馈契约单测：报告格式（统一诊断出口行形态）、汇总计数
一致、输出确定性与退出码（子进程端到端跑包入口），另含用法错误的退出码。

夹具建在测试框架（pytest）的临时目录，不落版本库；共享夹具住本包支撑模
块；用法见持续集成的钩子工作流。"""

from __future__ import annotations

import re
import shutil
import subprocess
import sys
from pathlib import Path

from i18n.support import make_baseline

GATE = str(Path(__file__).with_name("__main__.py"))


def run_gate(
    tmp_path: Path, files: dict[str, str], *extra: str
) -> subprocess.CompletedProcess[bytes]:
    make_baseline(tmp_path)
    for name, text in files.items():
        p = tmp_path / name
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text + "\n", encoding="utf-8")
    return subprocess.run([sys.executable, GATE, str(tmp_path)] + list(extra), capture_output=True)


def violation_fixture() -> dict[str, str]:
    return {
        "crates/gloss-app/src/hardcoded.rs": 'fn label() -> String {\n    "打开设置".to_owned()\n}',
        "crates/gloss-core/src/alias.rs": 'const P: &str = include_str!("../i18n/zh.toml");',
        "extra.toml": 'gloss_extra_foo = "x"',
    }


def test_gate_reports_rule_ids_and_violation_exit_code(tmp_path):
    proc = run_gate(tmp_path, violation_fixture())
    assert proc.returncode == 1
    text = proc.stderr.decode("utf-8")
    heads = [line for line in text.splitlines() if line.startswith("error[")]
    ids = {re.match(r"^error\[([A-Z0-9-]+)\]:", line).group(1) for line in heads}
    assert ids == {"I18N-LITERAL", "I18N-LOADPOINT", "I18N-CATALOG"}
    for line in heads:
        assert re.match(r"^error\[[A-Z0-9-]+\]: .+ \(.+:\d+\)$", line)
    assert "    evidence: " in text
    assert "    help: " in text


def test_gate_summary_count_matches_printed_details(tmp_path):
    proc = run_gate(tmp_path, violation_fixture())
    text = proc.stderr.decode("utf-8")
    details = sum(1 for line in text.splitlines() if line.startswith("error["))
    match = re.search(r"^error: (\d+) violations? found \(see above\)$", text, re.M)
    assert match
    assert int(match.group(1)) == details == 3


def test_gate_allow_reason_rule_id_and_exit_code(tmp_path):
    proc = run_gate(tmp_path, {"crates/gloss-app/src/bare.rs": 'let s = "打开"; // i18n:allow'})
    assert proc.returncode == 1
    text = proc.stderr.decode("utf-8")
    heads = [line for line in text.splitlines() if line.startswith("error[")]
    assert len(heads) == 1
    assert re.match(r"^error\[ALLOW-REASON\]: .+ \(.+:\d+\)$", heads[0])
    match = re.search(r"^error: (\d+) violations? found \(see above\)$", text, re.M)
    assert match
    assert int(match.group(1)) == 1


def test_gate_output_deterministic_across_runs(tmp_path):
    first = run_gate(tmp_path, violation_fixture())
    second = subprocess.run([sys.executable, GATE, str(tmp_path)], capture_output=True)
    assert first.returncode == second.returncode == 1
    assert first.stderr == second.stderr
    assert first.stdout == second.stdout


def test_gate_clean_fixture_passes_with_exit_zero(tmp_path):
    proc = run_gate(tmp_path, {"crates/gloss-app/src/clean.rs": "let x = compute(input);"})
    assert proc.returncode == 0
    assert "  ok: " in proc.stdout.decode("utf-8")


def test_gate_missing_scan_dir_fails_closed_with_exit_three(tmp_path):
    make_baseline(tmp_path)
    shutil.rmtree(tmp_path / "crates/gloss-platform/src")
    proc = subprocess.run([sys.executable, GATE, str(tmp_path)], capture_output=True)
    assert proc.returncode == 3
    assert "error[EMPTY-SURFACE]:" in proc.stderr.decode("utf-8")


def test_gate_extra_argument_is_a_usage_error(tmp_path):
    proc = run_gate(tmp_path, {}, "extra-arg")
    assert proc.returncode == 2
    assert b"usage:" in proc.stderr


def test_gate_missing_root_is_a_usage_error(tmp_path):
    proc = subprocess.run([sys.executable, GATE, str(tmp_path / "nowhere")], capture_output=True)
    assert proc.returncode == 2
    assert b"usage:" in proc.stderr
