"""发布清单生成脚本的单测：正常生成、缺产物拒绝、版本单点复用；体积与摘要
哈希（sha256）实测自产物文件，条目字段与产物齐备口径按平台条件化。

被测入口吃标签、产物目录与仓库根三个参数，成功返回清单字典，失败以系统
退出异常终止；夹具在（pytest）临时目录里放已知内容的产物文件。运行方式
沉记录文件。
"""

from __future__ import annotations

import hashlib
import json
import shutil
import subprocess
import sys
from pathlib import Path
from typing import Any

import gen_manifest
import pytest

SCRIPT_DIR = Path(__file__).parent

MANIFEST_OK = '[workspace.package]\nversion = "0.1.0"\nedition = "2024"'
ARTIFACT_PAYLOADS = {
    "gloss-0.1.0-aarch64-apple-darwin.zip": "arm64-zip-payload",
    "gloss-0.1.0-aarch64-apple-darwin.dmg": "arm64-dmg-payload",
    "gloss-0.1.0-x86_64-apple-darwin.zip": "x64-zip-payload",
    "gloss-0.1.0-x86_64-apple-darwin.dmg": "x64-dmg-payload",
    "gloss-0.1.0-x86_64-pc-windows-msvc.zip": "win-zip-payload",
    "gloss-0.1.0-x86_64-unknown-linux-gnu.zip": "linux-zip-payload",
}


def build_fixture(tmp_path: Path, manifest: str = MANIFEST_OK, drop: str | None = None) -> Path:
    (tmp_path / "Cargo.toml").write_text(manifest + "\n", encoding="utf-8")
    artifacts = tmp_path / "artifacts"
    artifacts.mkdir()
    for name, payload in ARTIFACT_PAYLOADS.items():
        if name != drop:
            (artifacts / name).write_text(payload, encoding="utf-8")
    return artifacts


def run_ok(tmp_path: Path, tag: str = "v0.1.0", drop: str | None = None) -> dict[str, Any]:
    artifacts = build_fixture(tmp_path, drop=drop)
    return gen_manifest.run(tag, str(artifacts), str(tmp_path))


def test_manifest_generated(tmp_path: Path) -> None:
    manifest = run_ok(tmp_path)
    assert manifest["schema"] == 1
    assert manifest["version"] == "0.1.0"
    assert set(manifest["channels"]["stable"]) == set(gen_manifest.TARGETS)


def test_zip_url(tmp_path: Path) -> None:
    manifest = run_ok(tmp_path)
    entry = manifest["channels"]["stable"]["aarch64-apple-darwin"]
    assert entry["url"] == (
        "https://losmli010.github.io/gloss/latest/gloss-0.1.0-aarch64-apple-darwin.zip"
    )


def test_dmg_url(tmp_path: Path) -> None:
    manifest = run_ok(tmp_path)
    entry = manifest["channels"]["stable"]["x86_64-apple-darwin"]
    assert entry["dmg_url"] == (
        "https://losmli010.github.io/gloss/latest/gloss-0.1.0-x86_64-apple-darwin.dmg"
    )


def test_windows_entry_carries_no_installer_field(tmp_path: Path) -> None:
    manifest = run_ok(tmp_path)
    entry = manifest["channels"]["stable"]["x86_64-pc-windows-msvc"]
    assert entry["url"] == (
        "https://losmli010.github.io/gloss/latest/gloss-0.1.0-x86_64-pc-windows-msvc.zip"
    )
    assert set(entry) == {"url", "size", "sha256"}


def test_linux_entry_carries_no_installer_field(tmp_path: Path) -> None:
    manifest = run_ok(tmp_path)
    entry = manifest["channels"]["stable"]["x86_64-unknown-linux-gnu"]
    assert entry["url"] == (
        "https://losmli010.github.io/gloss/latest/gloss-0.1.0-x86_64-unknown-linux-gnu.zip"
    )
    assert set(entry) == {"url", "size", "sha256"}


def test_size_and_sha256_measured_from_artifacts(tmp_path: Path) -> None:
    artifacts = build_fixture(tmp_path)
    zip_path = artifacts / "gloss-0.1.0-aarch64-apple-darwin.zip"
    expected_size = zip_path.stat().st_size
    expected_sha = hashlib.sha256(zip_path.read_bytes()).hexdigest()
    manifest = gen_manifest.run("v0.1.0", str(artifacts), str(tmp_path))
    entry = manifest["channels"]["stable"]["aarch64-apple-darwin"]
    assert entry["size"] == expected_size
    assert entry["sha256"] == expected_sha


def run_cli(tmp_path: Path, artifacts: Path, *args: str) -> tuple[int, str, str]:
    """把被测脚本与版本单点校验脚本拷进夹具再跑命令行（CLI）——脚本按自身位置
    定位仓库根，返回三元组（returncode、stdout、stderr）。"""
    cli_dir = tmp_path / "scripts" / "release"
    cli_dir.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(SCRIPT_DIR / "gen_manifest.py", cli_dir / "gen_manifest.py")
    shutil.copyfile(SCRIPT_DIR / "check_release_tag.py", cli_dir / "check_release_tag.py")
    proc = subprocess.run(
        [sys.executable, str(cli_dir / "gen_manifest.py"), *args],
        cwd=str(tmp_path),
        capture_output=True,
        text=True,
    )
    return proc.returncode, proc.stdout, proc.stderr


def test_json_output_is_valid(tmp_path: Path) -> None:
    build_fixture(tmp_path)
    rc, out, err = run_cli(tmp_path, tmp_path / "artifacts", "v0.1.0", "artifacts")
    assert rc == 0, err
    assert json.loads(out)["version"] == "0.1.0"


def test_missing_zip_rejected(tmp_path: Path) -> None:
    with pytest.raises(SystemExit, match="missing artifact file"):
        run_ok(tmp_path, drop="gloss-0.1.0-aarch64-apple-darwin.zip")


def test_missing_dmg_rejected(tmp_path: Path) -> None:
    with pytest.raises(SystemExit, match="missing artifact file"):
        run_ok(tmp_path, drop="gloss-0.1.0-x86_64-apple-darwin.dmg")


def test_missing_windows_zip_rejected(tmp_path: Path) -> None:
    with pytest.raises(SystemExit, match="missing artifact file"):
        run_ok(tmp_path, drop="gloss-0.1.0-x86_64-pc-windows-msvc.zip")


def test_missing_linux_zip_rejected(tmp_path: Path) -> None:
    with pytest.raises(SystemExit, match="missing artifact file"):
        run_ok(tmp_path, drop="gloss-0.1.0-x86_64-unknown-linux-gnu.zip")


def test_version_mismatch_rejected(tmp_path: Path) -> None:
    with pytest.raises(SystemExit, match="version mismatch"):
        run_ok(tmp_path, tag="v0.2.0")


def test_missing_v_prefix_rejected(tmp_path: Path) -> None:
    with pytest.raises(SystemExit, match="lacks the v prefix"):
        run_ok(tmp_path, tag="0.1.0")


def test_missing_arguments_usage_exit_2(tmp_path: Path) -> None:
    build_fixture(tmp_path)
    rc, _, err = run_cli(tmp_path, tmp_path / "artifacts")
    assert rc == 2
    assert "usage" in err
