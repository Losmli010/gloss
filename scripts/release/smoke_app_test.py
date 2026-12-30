"""冒烟脚本被测对象定位的单测：应用包（.app）取包内固定半路径，裸可执行文件原样返回。

夹具在（pytest）临时目录里摆两种形态的目录结构；运行方式沉记录文件。
"""

from __future__ import annotations

from pathlib import Path

import smoke_app


def test_app_bundle_resolves_to_the_inner_executable(tmp_path: Path) -> None:
    bundle = tmp_path / "Gloss.app"
    inner = bundle / "Contents" / "MacOS"
    inner.mkdir(parents=True)
    exe = inner / "gloss"
    exe.write_bytes(b"exe")
    assert smoke_app.resolve_executable(str(bundle)) == str(exe)


def test_bare_executable_is_returned_unchanged(tmp_path: Path) -> None:
    exe = tmp_path / "gloss"
    exe.write_bytes(b"exe")
    assert smoke_app.resolve_executable(str(exe)) == str(exe)
