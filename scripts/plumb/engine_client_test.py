"""规范引擎命令行客户端的单测：二进制定位的次序与缺席指引、批审计的返回
映射、协议破损的失败关闭（非零退出、缺行、重名、输入重名、输出行解不
开）。子进程交互用假完成态与可执行的小脚本替身，不起真实引擎。"""

from __future__ import annotations

import os
import stat
import subprocess
import textwrap
from pathlib import Path

import engine_client
import pytest


def fake_completed(returncode: int, stdout: bytes = b"", stderr: bytes = b""):
    return subprocess.CompletedProcess([], returncode, stdout, stderr)


def write_echo_bin(target: str, body: str) -> str:
    """可执行的行协议脚本落盘：正文决定回什么输出、什么退出码。"""
    with open(target, "w", encoding="utf-8") as handle:
        handle.write(body)
    mode = os.stat(target).st_mode
    os.chmod(target, mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    return target


ECHO_BIN = textwrap.dedent(
    """\
    #!/usr/bin/env python3
    import json
    import sys
    for line in sys.stdin:
        if not line.strip():
            continue
        row = json.loads(line)
        print(json.dumps({"id": row["id"], "findings": []}))
    """
)


def test_resolve_bin_prefers_explicit_path(tmp_path: Path) -> None:
    target = tmp_path / "plumb"
    target.write_text("", encoding="utf-8")
    assert engine_client.resolve_bin(str(target), repo_root=str(tmp_path)) == str(target)


def test_resolve_bin_honours_env_and_shared_target(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    shared = tmp_path / "shared"
    (shared / "debug").mkdir(parents=True)
    (shared / "debug" / "plumb").write_text("", encoding="utf-8")
    monkeypatch.setenv("CARGO_TARGET_DIR", str(shared))
    monkeypatch.delenv("PLUMB_BIN", raising=False)
    empty = tmp_path / "empty"
    empty.mkdir()
    assert engine_client.resolve_bin(repo_root=str(empty)) == str(shared / "debug" / "plumb")


def test_resolve_bin_prefers_env_over_shared_target(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    shared = tmp_path / "shared"
    (shared / "release").mkdir(parents=True)
    (shared / "release" / "plumb").write_text("", encoding="utf-8")
    env_bin = tmp_path / "env-plumb"
    env_bin.write_text("", encoding="utf-8")
    monkeypatch.setenv("CARGO_TARGET_DIR", str(shared))
    monkeypatch.setenv("PLUMB_BIN", str(env_bin))
    empty = tmp_path / "empty"
    empty.mkdir()
    assert engine_client.resolve_bin(repo_root=str(empty)) == str(env_bin)


def test_resolve_bin_fails_with_remedy_when_absent(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("PLUMB_BIN", raising=False)
    monkeypatch.delenv("CARGO_TARGET_DIR", raising=False)
    empty = tmp_path / "empty"
    empty.mkdir()
    with pytest.raises(engine_client.EngineError) as raised:
        engine_client.resolve_bin(repo_root=str(empty))
    assert "PLUMB_BIN" in str(raised.value)


def test_audit_maps_findings_by_id(tmp_path: Path) -> None:
    target = write_echo_bin(str(tmp_path / "plumb"), ECHO_BIN)
    rows = [{"id": "a", "text": "甲", "target": "zh"}, {"id": "b", "text": "乙", "target": "zh"}]
    assert engine_client.audit(target, "p", rows) == {"a": [], "b": []}


def test_audit_short_circuits_on_empty_rows(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def boom(*_args: object, **_kwargs: object) -> None:
        raise AssertionError("empty rows must not spawn a process")

    monkeypatch.setattr(engine_client.subprocess, "run", boom)
    assert engine_client.audit(str(tmp_path / "absent"), "p", []) == {}


def test_audit_raises_on_nonzero_exit(tmp_path: Path) -> None:
    body = ECHO_BIN + "import sys\nsys.exit(2)\n"
    target = write_echo_bin(str(tmp_path / "plumb"), body)
    with pytest.raises(engine_client.EngineError) as raised:
        engine_client.audit(target, "p", [{"id": "a", "text": "甲", "target": "zh"}])
    assert "internal" in str(raised.value)


def test_audit_raises_when_an_id_is_missing(tmp_path: Path) -> None:
    body = textwrap.dedent(
        """\
        #!/usr/bin/env python3
        import json
        import sys
        for line in sys.stdin:
            if not line.strip():
                continue
            row = json.loads(line)
            if row["id"] == "drop":
                continue
            print(json.dumps({"id": row["id"], "findings": []}))
        """
    )
    target = write_echo_bin(str(tmp_path / "plumb"), body)
    rows = [
        {"id": "keep", "text": "甲", "target": "zh"},
        {"id": "drop", "text": "乙", "target": "zh"},
    ]
    with pytest.raises(engine_client.EngineError) as raised:
        engine_client.audit(target, "p", rows)
    assert "'drop'" in str(raised.value)


def test_audit_raises_on_duplicate_answered_id(tmp_path: Path) -> None:
    body = textwrap.dedent(
        """\
        #!/usr/bin/env python3
        import json
        import sys
        for line in sys.stdin:
            if not line.strip():
                continue
            row = json.loads(line)
            print(json.dumps({"id": row["id"], "findings": []}))
            break
        for line in sys.stdin:
            print(json.dumps({"id": "a", "findings": []}))
        """
    )
    target = write_echo_bin(str(tmp_path / "plumb"), body)
    rows = [{"id": "a", "text": "甲", "target": "zh"}, {"id": "b", "text": "乙", "target": "zh"}]
    with pytest.raises(engine_client.EngineError) as raised:
        engine_client.audit(target, "p", rows)
    assert "twice" in str(raised.value)


def test_audit_raises_on_duplicate_input_ids(tmp_path: Path) -> None:
    target = write_echo_bin(str(tmp_path / "plumb"), ECHO_BIN)
    rows = [{"id": "a", "text": "甲", "target": "zh"}, {"id": "a", "text": "乙", "target": "zh"}]
    with pytest.raises(engine_client.EngineError) as raised:
        engine_client.audit(target, "p", rows)
    assert "duplicate input id" in str(raised.value)


def test_audit_raises_on_unparsable_output_line(tmp_path: Path) -> None:
    body = textwrap.dedent(
        """\
        #!/usr/bin/env python3
        import sys
        sys.stdin.readline()
        print("not-json")
        """
    )
    target = write_echo_bin(str(tmp_path / "plumb"), body)
    with pytest.raises(engine_client.EngineError) as raised:
        engine_client.audit(target, "p", [{"id": "a", "text": "甲", "target": "zh"}])
    assert "unparsable" in str(raised.value)


def test_binary_names_follow_platform() -> None:
    assert engine_client._binary_names("posix") == ("plumb",)
    assert engine_client._binary_names("nt") == ("plumb.exe", "plumb")
