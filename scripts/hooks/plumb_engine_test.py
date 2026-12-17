"""规范引擎门禁客户端的单测：二进制定位的次序（环境变量优先、共享构建目
录优先于仓库目录、发布版优先于开发版）与缺席修复指引、批审计的返回映射与
输入行序列化、协议破损的失败关闭（非零退出的三档归因、输出行解不开、缺
行、多行、重名）。子进程交互用假完成态替换与可执行的小脚本替身，不起真实
引擎；身份对不上只报身份集合的差样例，判定正文不进错误消息的口径由失败消
息断言锁定。"""

from __future__ import annotations

import json
import os
import stat
import subprocess
import textwrap
from pathlib import Path

import plumb_engine
import pytest


def fake_completed(returncode: int, stdout: bytes = b"", stderr: bytes = b""):
    return subprocess.CompletedProcess([], returncode, stdout, stderr)


def write_stub_bin(target: str, body: str) -> str:
    """可执行的行协议替身落盘：正文决定吃进什么、回什么、什么退出码。"""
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


def test_resolve_prefers_env_path_over_build_dirs(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    shared = tmp_path / "shared"
    (shared / "release").mkdir(parents=True)
    (shared / "release" / "plumb").write_text("", encoding="utf-8")
    env_bin = tmp_path / "pointed"
    env_bin.write_text("", encoding="utf-8")
    monkeypatch.setenv("CARGO_TARGET_DIR", str(shared))
    monkeypatch.setenv("PLUMB_BIN", str(env_bin))
    empty = tmp_path / "empty"
    empty.mkdir()
    assert plumb_engine.resolve_binary(repo_root=str(empty)) == str(env_bin)


def test_resolve_prefers_shared_target_dir_over_repo_target(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    shared = tmp_path / "shared"
    (shared / "debug").mkdir(parents=True)
    (shared / "debug" / "plumb").write_text("", encoding="utf-8")
    monkeypatch.setenv("CARGO_TARGET_DIR", str(shared))
    monkeypatch.delenv("PLUMB_BIN", raising=False)
    repo = tmp_path / "repo"
    (repo / "target" / "release").mkdir(parents=True)
    (repo / "target" / "release" / "plumb").write_text("", encoding="utf-8")
    assert plumb_engine.resolve_binary(repo_root=str(repo)) == str(shared / "debug" / "plumb")


def test_resolve_prefers_release_over_debug_in_same_root(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("PLUMB_BIN", raising=False)
    monkeypatch.delenv("CARGO_TARGET_DIR", raising=False)
    repo = tmp_path / "repo"
    for profile in ("release", "debug"):
        (repo / "target" / profile).mkdir(parents=True)
        (repo / "target" / profile / "plumb").write_text("", encoding="utf-8")
    assert plumb_engine.resolve_binary(repo_root=str(repo)) == str(
        repo / "target" / "release" / "plumb"
    )


def test_artifact_names_follow_platform() -> None:
    assert plumb_engine._artifact_names("nt") == ("plumb.exe", "plumb")
    assert plumb_engine._artifact_names("posix") == ("plumb",)


def test_resolve_fails_with_build_remedy_when_binary_absent(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("PLUMB_BIN", raising=False)
    monkeypatch.delenv("CARGO_TARGET_DIR", raising=False)
    empty = tmp_path / "empty"
    empty.mkdir()
    with pytest.raises(plumb_engine.EngineUnavailable) as raised:
        plumb_engine.resolve_binary(repo_root=str(empty))
    assert "PLUMB_BIN" in str(raised.value)
    assert "cargo build" in str(raised.value)


def test_check_sends_command_shape_and_row_lines(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    captured: dict[str, object] = {}

    def fake_run(cmd, input=None, capture_output=True, timeout=None):
        captured["cmd"] = cmd
        captured["input"] = input
        captured["timeout"] = timeout
        return fake_completed(0, stdout=b'{"id":"a","findings":[]}\n')

    monkeypatch.setattr(plumb_engine.subprocess, "run", fake_run)
    rows = [{"id": "a", "text": "甲", "opaque": [[1, 3]], "target": "zh"}]
    assert plumb_engine.check("plumb-stub", "repo_zh", rows) == {"a": []}
    assert captured["cmd"] == ["plumb-stub", "check", "--profile", "repo_zh"]
    assert captured["timeout"] == plumb_engine.TIMEOUT_SECONDS
    sent = captured["input"].decode("utf-8").splitlines()
    assert json.loads(sent[0]) == rows[0]


def test_check_short_circuits_on_empty_rows(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def boom(*_args: object, **_kwargs: object) -> None:
        raise AssertionError("empty rows must not spawn a process")

    monkeypatch.setattr(plumb_engine.subprocess, "run", boom)
    assert plumb_engine.check(str(tmp_path / "absent"), "repo_zh", []) == {}


def test_check_passes_findings_through_verbatim(tmp_path: Path) -> None:
    body = textwrap.dedent(
        """\
        #!/usr/bin/env python3
        import json
        import sys
        for line in sys.stdin:
            row = json.loads(line)
            findings = [{
                "rule": "CUS-002.custom.x",
                "category": "PROSE-FOREIGN",
                "start": 0,
                "end": 3,
                "severity": "warning",
                "advisory": False,
            }]
            print(json.dumps({"id": row["id"], "findings": findings}))
        """
    )
    target = write_stub_bin(str(tmp_path / "plumb"), body)
    rows = [{"id": "行一", "text": "甲乙丙", "target": "zh"}]
    (out,) = plumb_engine.check(target, "repo_zh", rows)["行一"]
    assert out == {
        "rule": "CUS-002.custom.x",
        "category": "PROSE-FOREIGN",
        "start": 0,
        "end": 3,
        "severity": "warning",
        "advisory": False,
    }


def test_check_raises_with_usage_label_on_exit_sixty_four(tmp_path: Path) -> None:
    body = ECHO_BIN + "import sys\nsys.exit(64)\n"
    target = write_stub_bin(str(tmp_path / "plumb"), body)
    with pytest.raises(plumb_engine.EngineUnavailable) as raised:
        plumb_engine.check(target, "repo_zh", [{"id": "a", "text": "甲", "target": "zh"}])
    assert "usage" in str(raised.value)


def test_check_raises_with_internal_label_on_exit_two(tmp_path: Path) -> None:
    body = ECHO_BIN + "import sys\nsys.exit(2)\n"
    target = write_stub_bin(str(tmp_path / "plumb"), body)
    with pytest.raises(plumb_engine.EngineUnavailable) as raised:
        plumb_engine.check(target, "repo_zh", [{"id": "a", "text": "甲", "target": "zh"}])
    assert "internal" in str(raised.value)


def test_check_raises_on_unexpected_nonzero_exit(tmp_path: Path) -> None:
    body = ECHO_BIN + "import sys\nsys.exit(3)\n"
    target = write_stub_bin(str(tmp_path / "plumb"), body)
    with pytest.raises(plumb_engine.EngineUnavailable) as raised:
        plumb_engine.check(target, "repo_zh", [{"id": "a", "text": "甲", "target": "zh"}])
    assert "unexpected exit 3" in str(raised.value)


def test_check_raises_when_an_answer_is_missing(tmp_path: Path) -> None:
    body = textwrap.dedent(
        """\
        #!/usr/bin/env python3
        import json
        import sys
        for line in sys.stdin:
            row = json.loads(line)
            if row["id"] == "gone":
                continue
            print(json.dumps({"id": row["id"], "findings": []}))
        """
    )
    target = write_stub_bin(str(tmp_path / "plumb"), body)
    rows = [
        {"id": "kept", "text": "甲", "target": "zh"},
        {"id": "gone", "text": "乙", "target": "zh"},
    ]
    with pytest.raises(plumb_engine.EngineUnavailable) as raised:
        plumb_engine.check(target, "repo_zh", rows)
    assert "'gone'" in str(raised.value)


def test_check_raises_when_an_answer_id_was_never_asked(tmp_path: Path) -> None:
    body = textwrap.dedent(
        """\
        #!/usr/bin/env python3
        import json
        import sys
        for line in sys.stdin:
            row = json.loads(line)
            print(json.dumps({"id": row["id"], "findings": []}))
        print(json.dumps({"id": "phantom", "findings": []}))
        """
    )
    target = write_stub_bin(str(tmp_path / "plumb"), body)
    rows = [{"id": "a", "text": "甲", "target": "zh"}]
    with pytest.raises(plumb_engine.EngineUnavailable) as raised:
        plumb_engine.check(target, "repo_zh", rows)
    assert "'phantom'" in str(raised.value)


def test_check_raises_on_repeated_answer_for_one_id(tmp_path: Path) -> None:
    body = textwrap.dedent(
        """\
        #!/usr/bin/env python3
        import json
        import sys
        for line in sys.stdin:
            row = json.loads(line)
            print(json.dumps({"id": row["id"], "findings": []}))
            break
        print(json.dumps({"id": "a", "findings": []}))
        """
    )
    target = write_stub_bin(str(tmp_path / "plumb"), body)
    rows = [{"id": "a", "text": "甲", "target": "zh"}, {"id": "b", "text": "乙", "target": "zh"}]
    with pytest.raises(plumb_engine.EngineUnavailable) as raised:
        plumb_engine.check(target, "repo_zh", rows)
    assert "twice" in str(raised.value)


def test_check_raises_on_repeated_input_ids(tmp_path: Path) -> None:
    target = write_stub_bin(str(tmp_path / "plumb"), ECHO_BIN)
    rows = [{"id": "a", "text": "甲", "target": "zh"}, {"id": "a", "text": "乙", "target": "zh"}]
    with pytest.raises(plumb_engine.EngineUnavailable) as raised:
        plumb_engine.check(target, "repo_zh", rows)
    assert "repeat the id" in str(raised.value)


def test_check_raises_on_unparsable_output_line(tmp_path: Path) -> None:
    body = textwrap.dedent(
        """\
        #!/usr/bin/env python3
        import sys
        sys.stdin.readline()
        print("{broken")
        """
    )
    target = write_stub_bin(str(tmp_path / "plumb"), body)
    with pytest.raises(plumb_engine.EngineUnavailable) as raised:
        plumb_engine.check(target, "repo_zh", [{"id": "a", "text": "甲", "target": "zh"}])
    assert "unreadable output line" in str(raised.value)
