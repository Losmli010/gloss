"""打包脚本的单测：载荷清单只收可执行文件、放行名单内的同目录旁置动态库与可选的桌面入口图标。

旁置动态库按扩展名识别（两平台各自传参），名单外与放行而缺位的动态库都
按系统退出异常终止不打包；畸形扩展名（带点、分隔符、空值）同样显式拒绝
——畸形值会静默匹配不到任何旁置文件，绕过名单外的显式报错不变量。图标
随旗标入包且包内名固定为桌面入口指向的名字，图标源缺席显式拒绝——静默
缺位让用户桌面入口恒退回主题图标。夹具在（pytest）临时目录里摆可执行
文件与动态库。运行方式沉记录文件。
"""

from __future__ import annotations

import subprocess
import sys
import zipfile
from pathlib import Path

import package_zip
import pytest

SCRIPT_DIR = Path(__file__).parent


def test_payload_is_the_executable_alone_without_dlls(tmp_path: Path) -> None:
    exe = tmp_path / "gloss.exe"
    exe.write_bytes(b"exe")
    assert package_zip.payload_files(str(exe), "dll", []) == [(str(exe), "gloss.exe")]


def test_allowed_dlls_join_the_payload_and_stray_docs_stay_out(tmp_path: Path) -> None:
    (tmp_path / "gloss.exe").write_bytes(b"exe")
    (tmp_path / "helper.dll").write_bytes(b"dll")
    (tmp_path / "readme.txt").write_bytes(b"stray doc")
    files = package_zip.payload_files(str(tmp_path / "gloss.exe"), "dll", ["helper.dll"])
    assert [name for _, name in files] == ["gloss.exe", "helper.dll"]


def test_dll_allowlist_matches_case_insensitively(tmp_path: Path) -> None:
    (tmp_path / "gloss.exe").write_bytes(b"exe")
    (tmp_path / "Helper.DLL").write_bytes(b"dll")
    files = package_zip.payload_files(str(tmp_path / "gloss.exe"), "dll", ["helper.dll"])
    assert [name for _, name in files] == ["gloss.exe", "Helper.DLL"]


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
    assert [name for _, name in files] == ["gloss.exe", "helper.dll"]


def test_allowed_but_missing_dll_is_rejected(tmp_path: Path) -> None:
    (tmp_path / "gloss.exe").write_bytes(b"exe")
    with pytest.raises(SystemExit, match="helper.dll"):
        package_zip.payload_files(str(tmp_path / "gloss.exe"), "dll", ["helper.dll"])


def test_bare_binary_alone_is_the_linux_payload(tmp_path: Path) -> None:
    (tmp_path / "gloss").write_bytes(b"exe")
    files = package_zip.payload_files(str(tmp_path / "gloss"), "so", [])
    assert [name for _, name in files] == ["gloss"]


def test_so_sidecar_joins_the_payload_when_allowed(tmp_path: Path) -> None:
    (tmp_path / "gloss").write_bytes(b"exe")
    (tmp_path / "helper.so").write_bytes(b"so")
    files = package_zip.payload_files(str(tmp_path / "gloss"), "so", ["helper.so"])
    assert [name for _, name in files] == ["gloss", "helper.so"]


def test_dll_files_stay_out_of_the_linux_payload(tmp_path: Path) -> None:
    (tmp_path / "gloss").write_bytes(b"exe")
    (tmp_path / "legacy_helper.dll").write_bytes(b"windows shape")
    files = package_zip.payload_files(str(tmp_path / "gloss"), "so", [])
    assert [name for _, name in files] == ["gloss"]


def test_stray_so_is_rejected_on_linux(tmp_path: Path) -> None:
    (tmp_path / "gloss").write_bytes(b"exe")
    (tmp_path / "stray.so").write_bytes(b"stray")
    with pytest.raises(SystemExit, match="stray.so"):
        package_zip.payload_files(str(tmp_path / "gloss"), "so", [])


def test_dot_prefixed_extension_is_rejected(tmp_path: Path) -> None:
    (tmp_path / "gloss").write_bytes(b"exe")
    (tmp_path / "helper.so").write_bytes(b"so")
    with pytest.raises(SystemExit, match="bare word"):
        package_zip.payload_files(str(tmp_path / "gloss"), ".so", [])


def test_empty_extension_is_rejected(tmp_path: Path) -> None:
    (tmp_path / "gloss").write_bytes(b"exe")
    (tmp_path / "helper.so").write_bytes(b"so")
    with pytest.raises(SystemExit, match="bare word"):
        package_zip.payload_files(str(tmp_path / "gloss"), "", [])


def test_trailing_dot_extension_is_rejected(tmp_path: Path) -> None:
    (tmp_path / "gloss").write_bytes(b"exe")
    (tmp_path / "helper.so").write_bytes(b"so")
    with pytest.raises(SystemExit, match="bare word"):
        package_zip.payload_files(str(tmp_path / "gloss"), "so.", [])


def run_cli(*args: str) -> tuple[int, str, str]:
    """跑命令行（CLI）——脚本按参数取路径、不依赖自身位置，返回三元组（returncode、stdout、stderr）。"""
    proc = subprocess.run(
        [sys.executable, str(SCRIPT_DIR / "package_zip.py"), *args],
        capture_output=True,
        text=True,
    )
    return proc.returncode, proc.stdout, proc.stderr


def test_cli_rejects_malformed_extension_as_usage_error(tmp_path: Path) -> None:
    (tmp_path / "gloss").write_bytes(b"exe")
    rc, _, err = run_cli("--sidecar-ext", ".so", str(tmp_path / "gloss"), str(tmp_path / "out.zip"))
    assert rc == 2
    assert "bare word" in err


def test_cli_accepts_bare_extension_word(tmp_path: Path) -> None:
    (tmp_path / "gloss").write_bytes(b"exe")
    rc, out, err = run_cli(
        "--sidecar-ext", "so", str(tmp_path / "gloss"), str(tmp_path / "out.zip")
    )
    assert rc == 0, err
    assert "gloss" in out


def test_icon_joins_the_payload_under_the_desktop_entry_name(tmp_path: Path) -> None:
    (tmp_path / "gloss").write_bytes(b"exe")
    icon = tmp_path / "icons" / "gloss-icon-256.png"
    icon.parent.mkdir()
    icon.write_bytes(b"png")
    files = package_zip.payload_files(str(tmp_path / "gloss"), "so", [], icon=str(icon))
    assert files == [(str(tmp_path / "gloss"), "gloss"), (str(icon), "gloss.png")]


def test_missing_icon_file_is_rejected(tmp_path: Path) -> None:
    (tmp_path / "gloss").write_bytes(b"exe")
    with pytest.raises(SystemExit, match="icon file not found"):
        package_zip.payload_files(
            str(tmp_path / "gloss"), "so", [], icon=str(tmp_path / "absent.png")
        )


def test_without_icon_flag_the_archive_carries_no_desktop_icon(tmp_path: Path) -> None:
    (tmp_path / "gloss").write_bytes(b"exe")
    out = tmp_path / "out.zip"
    rc, _, err = run_cli(str(tmp_path / "gloss"), str(out))
    assert rc == 0, err
    with zipfile.ZipFile(out) as bundle:
        assert bundle.namelist() == ["gloss"]


def test_cli_icon_flag_lands_in_the_archive_under_the_entry_name(tmp_path: Path) -> None:
    (tmp_path / "gloss").write_bytes(b"exe")
    icon = tmp_path / "gloss-icon-256.png"
    icon.write_bytes(b"png")
    out = tmp_path / "out.zip"
    rc, out_text, err = run_cli("--icon", str(icon), str(tmp_path / "gloss"), str(out))
    assert rc == 0, err
    assert "gloss.png" in out_text
    with zipfile.ZipFile(out) as bundle:
        assert bundle.namelist() == ["gloss", "gloss.png"]
        assert bundle.read("gloss.png") == b"png"


def test_cli_missing_icon_file_fails_without_writing_the_archive(tmp_path: Path) -> None:
    (tmp_path / "gloss").write_bytes(b"exe")
    out = tmp_path / "out.zip"
    rc, _, err = run_cli("--icon", str(tmp_path / "absent.png"), str(tmp_path / "gloss"), str(out))
    assert rc == 1
    assert "icon file not found" in err
    assert not out.exists()
