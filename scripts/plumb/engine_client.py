#!/usr/bin/env python3
"""规范引擎的命令行客户端：语料工具链对引擎的全部调用收在此处，逐行进出
（JSON Lines）按输入行的身份回配，本语言（Rust）侧不进任何导入——接法与
仓库门禁的引擎客户端同一形态。二进制定位按序找三处：环境变量、构建目录
（构建目录变量在场的走构建目录）、仓库构建目录；都缺席就带修复指引抛
运行时错误。审计一次子进程跑一批输入行，退出码非零、输出行解不开、身份
对不上（缺行、多行、重名）一律抛错——门禁失败即关闭，绝不带病继续。
判例正文不进错误消息，错误只带身份与规则号。
"""

from __future__ import annotations

import json
import os
import subprocess
from typing import Any

TIMEOUT_SECONDS = 600
USAGE_EXIT = 64
INTERNAL_EXIT = 2


class EngineError(RuntimeError):
    """引擎调用失败的统一出口：定位、协议与内部错共用一个异常类型。"""


def resolve_bin(explicit: str = "", repo_root: str | None = None) -> str:
    """按序定位规范引擎二进制：显式旗标、环境变量、构建目录变量下的构建目
    录、仓库构建目录（先发布版后开发版）；全部缺席抛带修复指引的错误。仓
    库根可传替身供单测定位到临时目录。"""
    if repo_root is None:
        repo_root = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
    candidates = []
    if explicit:
        candidates.append(explicit)
    env_bin = os.environ.get("PLUMB_BIN", "")
    if env_bin:
        candidates.append(env_bin)
    cargo_target = os.environ.get("CARGO_TARGET_DIR", "")
    if cargo_target:
        for profile in ("release", "debug"):
            for name in _binary_names():
                candidates.append(os.path.join(cargo_target, profile, name))
    for profile in ("release", "debug"):
        for name in _binary_names():
            candidates.append(os.path.join(repo_root, "target", profile, name))
    for candidate in candidates:
        if candidate and os.path.isfile(candidate):
            return candidate
    raise EngineError(
        "plumb binary not found; build it first (cargo build -p gloss-plumb"
        " --bin plumb) or point PLUMB_BIN at it"
    )


def _binary_names(os_name: str = os.name) -> tuple[str, ...]:
    """构建产物的文件名清单：平台（Windows）带可执行后缀，其余平台裸名。"""
    return ("plumb.exe", "plumb") if os_name == "nt" else ("plumb",)


def audit(bin_path: str, profile: str, rows: list[dict[str, Any]]) -> dict[str, list[dict]]:
    """一次子进程跑一批审计行，返回身份到发现清单的映射。输入行只带身份、
    正文与目标语言；外部区域留给调用方扩展时不经此入口。协议破损（非零退
    出、输出行解不开、身份集合对不上）抛引擎错误。"""
    if not rows:
        return {}
    seen: set[str] = set()
    for row in rows:
        row_id = row["id"]
        if row_id in seen:
            raise EngineError("duplicate input id: %s" % row_id)
        seen.add(row_id)
    cmd = [bin_path, "check", "--profile", profile]
    payload = "\n".join(json.dumps(row, ensure_ascii=False) for row in rows) + "\n"
    try:
        proc = subprocess.run(
            cmd, input=payload.encode("utf-8"), capture_output=True, timeout=TIMEOUT_SECONDS
        )
    except FileNotFoundError:
        raise EngineError("plumb binary vanished: %s" % bin_path) from None
    except subprocess.TimeoutExpired:
        raise EngineError("plumb audit timed out after %ds" % TIMEOUT_SECONDS) from None
    if proc.returncode != 0:
        stderr = proc.stderr.decode("utf-8", "replace").strip()
        kind = "usage" if proc.returncode == USAGE_EXIT else "internal"
        if proc.returncode not in (USAGE_EXIT, INTERNAL_EXIT):
            kind = "unexpected exit %d" % proc.returncode
        raise EngineError("plumb check failed (%s): %s" % (kind, stderr))
    out: dict[str, list[dict]] = {}
    # 事件流按换行符逐字切：通用换行语义会把行文里的同类字符当切点撕裂行
    for line in proc.stdout.decode("utf-8", "replace").split("\n"):
        if not line:
            continue
        try:
            parsed = json.loads(line)
            row_id = parsed["id"]
            findings = parsed["findings"]
        except (ValueError, KeyError, TypeError) as exc:
            raise EngineError(
                "plumb produced an unparsable output line (%r); refusing to continue" % exc
            ) from None
        if row_id in out:
            raise EngineError("plumb answered id twice: %s" % row_id)
        out[row_id] = findings
    if set(out) != seen:
        missing = sorted(seen - set(out))[:5]
        extra = sorted(set(out) - seen)[:5]
        raise EngineError("plumb answered the wrong id set; missing %r extra %r" % (missing, extra))
    return out
