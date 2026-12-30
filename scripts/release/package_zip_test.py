"""打包脚本的单测：载荷清单只收可执行文件与放行名单内的同目录旁置动态库。

旁置动态库按扩展名识别（两平台各自传参），名单外与放行而缺位的动态库都
按系统退出异常终止不打包；夹具在（pytest）临时目录里摆可执行文件与动态库。
运行方式沉记录文件。
"""

from __future__ import annotations

from pathlib import Path

import package_zip
import pytest


def test_payload_is_the_executable_alone_without_dlls(tmp_path: Path) -> None:
    exe = tmp_path / "gloss.exe"
    exe.write_bytes(b"exe")
    assert package_zip.payload_files(str(exe), "dll", []) == [str(exe)]


def test_allowed_dlls_join_the_payload_and_stray_docs_stay_out(tmp_path: Path) -> None:
    (tmp_path / "gloss.exe").write_bytes(b"exe")
    (tmp_path / "helper.dll").write_bytes(b"dll")
    (tmp_path / "readme.txt").write_bytes(b"stray doc")
    files = package_zip.payload_files(str(tmp_path / "gloss.exe"), "dll", ["helper.dll"])
    assert [Path(path).name for path in files] == ["gloss.exe", "helper.dll"]


def test_dll_allowlist_matches_case_insensitively(tmp_path: Path) -> None:
    (tmp_path / "gloss.exe").write_bytes(b"exe")
    (tmp_path / "Helper.DLL").write_bytes(b"dll")
    files = package_zip.payload_files(str(tmp_path / "gloss.exe"), "dll", ["helper.dll"])
    assert [Path(path).name for path in files] == ["gloss.exe", "Helper.DLL"]


def test_stray_dll_is_rejected_without_packaging(tmp_path: Path) -> None:
    (tmp_path / "gloss.exe").write_bytes(b"exe")
    (tmp_path / "legacy_helper.dll").write_bytes(b"stray")
    with pytest.raises(SystemExit, match="legacy_helper.dll"):
        package_zip.payload_files(str(tmp_path / "gloss.exe"), "dll", [])


def test_stray_dll_is_rejected_even_when_others_are_allowed(tmp_path: Path) -> None:
    (tmp_path / "gloss.exe").write_bytes(b"exe")
    (tmp_path / "helper.dll").write_bytes(b"dll")
    (tmp_path / "legacy_helper.dll").write_bytes(b"stray")
    with pytest.raises(SystemExit, match="legacy_helper.dll"):
        package_zip.payload_files(str(tmp_path / "gloss.exe"), "dll", ["helper.dll"])


def test_duplicate_allow_flags_yield_a_single_payload_item(tmp_path: Path) -> None:
    (tmp_path / "gloss.exe").write_bytes(b"exe")
    (tmp_path / "helper.dll").write_bytes(b"dll")
    files = package_zip.payload_files(
        str(tmp_path / "gloss.exe"), "dll", ["helper.dll", "Helper.DLL", "helper.dll"]
    )
    assert [Path(path).name for path in files] == ["gloss.exe", "helper.dll"]


def test_allowed_but_missing_dll_is_rejected(tmp_path: Path) -> None:
    (tmp_path / "gloss.exe").write_bytes(b"exe")
    with pytest.raises(SystemExit, match="helper.dll"):
        package_zip.payload_files(str(tmp_path / "gloss.exe"), "dll", ["helper.dll"])


def test_bare_binary_alone_is_the_linux_payload(tmp_path: Path) -> None:
    (tmp_path / "gloss").write_bytes(b"exe")
    files = package_zip.payload_files(str(tmp_path / "gloss"), "so", [])
    assert [Path(path).name for path in files] == ["gloss"]


def test_so_sidecar_joins_the_payload_when_allowed(tmp_path: Path) -> None:
    (tmp_path / "gloss").write_bytes(b"exe")
    (tmp_path / "helper.so").write_bytes(b"so")
    files = package_zip.payload_files(str(tmp_path / "gloss"), "so", ["helper.so"])
    assert [Path(path).name for path in files] == ["gloss", "helper.so"]


def test_dll_files_stay_out_of_the_linux_payload(tmp_path: Path) -> None:
    (tmp_path / "gloss").write_bytes(b"exe")
    (tmp_path / "legacy_helper.dll").write_bytes(b"windows shape")
    files = package_zip.payload_files(str(tmp_path / "gloss"), "so", [])
    assert [Path(path).name for path in files] == ["gloss"]


def test_stray_so_is_rejected_on_linux(tmp_path: Path) -> None:
    (tmp_path / "gloss").write_bytes(b"exe")
    (tmp_path / "stray.so").write_bytes(b"stray")
    with pytest.raises(SystemExit, match="stray.so"):
        package_zip.payload_files(str(tmp_path / "gloss"), "so", [])
