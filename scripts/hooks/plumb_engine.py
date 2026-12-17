#!/usr/bin/env python3
"""规范引擎命令行客户端·仓库门禁侧：门禁的字符级判定统一经本模块调规范分
包的命令行（plumb）——二进制定位、输入行拼装与输出行解析三点收口，形态沿
正则检索共享引擎（rg_engine）。二进制按序找三处：环境变量指认的路径、共享
构建目录（构建目录变量在场时优走）与仓库构建目录，同一目录内先发布版后开
发版，全部缺席带修复指引抛运行时错误。审计一次子进程吃进一批输入行，逐行
进出行列式数据交换格式（JSON）按输入行身份回配；退出码非零、输出行解不
开、身份对不上（缺行、多行、输入重名）一律抛错，门禁失败即关闭，绝不带病
继续。判定的正文与发现不进错误消息，错误只带身份与协议细节；输入行正文
须是与原行逐位对齐的等长掩蔽文本，发现跨度按字符下标直接落回原行。新鲜度
由配方保证：文本门禁配方开头构建一次，本客户端直接调二进制，不逐门禁套任
务运行器。取舍见记录文件。
"""

from __future__ import annotations

import json
import os
import subprocess
from typing import Any

TIMEOUT_SECONDS = 600
USAGE_EXIT = 64
INTERNAL_EXIT = 2


class EngineUnavailable(RuntimeError):
    """引擎缺席与协议破损的统一出口：门禁调用方收到即按失败关闭处置。"""


def _artifact_names(os_name: str = os.name) -> tuple[str, ...]:
    """构建产物的文件名清单：系统（Windows）带可执行后缀，其余平台裸名。"""
    return ("plumb.exe", "plumb") if os_name == "nt" else ("plumb",)


def resolve_binary(repo_root: str | None = None) -> str:
    """按序定位规范引擎二进制：环境变量、共享构建目录、仓库构建目录三处逐
    一探测，同处先发布版后开发版，命中即返回首个存在的路径；全部缺席抛带
    修复指引的引擎错误。仓库根可传入替身目录供单测隔离探测面。"""
    if repo_root is None:
        repo_root = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
    searched = [os.environ.get("PLUMB_BIN", "").strip() or None]
    roots = []
    shared_target = os.environ.get("CARGO_TARGET_DIR", "").strip()
    if shared_target:
        roots.append(shared_target)
    roots.append(os.path.join(repo_root, "target"))
    for root in roots:
        for profile in ("release", "debug"):
            for name in _artifact_names():
                searched.append(os.path.join(root, profile, name))
    for candidate in searched:
        if candidate and os.path.isfile(candidate):
            return candidate
    raise EngineUnavailable(
        "plumb binary not found; the text gates build it first (cargo build"
        " --release -p gloss-plumb --bin plumb) — or point PLUMB_BIN at an"
        " existing one"
    )


def check(binary: str, profile: str, rows: list[dict[str, Any]]) -> dict[str, list[dict]]:
    """一次子进程审计一批输入行，返回身份到发现清单的映射。输入行只带身份、
    正文、目标语言与可选的外部区域，逐行序列化送进标准输入；协议破损（非
    零退出、输出行解不开、身份集合对不上）抛引擎错误，空清单不起子进程。"""
    if not rows:
        return {}
    seen: set[str] = set()
    for row in rows:
        row_id = row["id"]
        if row_id in seen:
            raise EngineUnavailable("input rows repeat the id %r" % row_id)
        seen.add(row_id)
    cmd = [binary, "check", "--profile", profile]
    payload = "".join(json.dumps(row, ensure_ascii=False) + "\n" for row in rows)
    try:
        proc = subprocess.run(
            cmd, input=payload.encode("utf-8"), capture_output=True, timeout=TIMEOUT_SECONDS
        )
    except FileNotFoundError:
        raise EngineUnavailable("plumb binary is gone: %s" % binary) from None
    except subprocess.TimeoutExpired:
        raise EngineUnavailable("plumb audit exceeded %ds" % TIMEOUT_SECONDS) from None
    if proc.returncode != 0:
        detail = proc.stderr.decode("utf-8", "replace").strip()
        if proc.returncode == USAGE_EXIT:
            kind = "usage"
        elif proc.returncode == INTERNAL_EXIT:
            kind = "internal"
        else:
            kind = "unexpected exit %d" % proc.returncode
        raise EngineUnavailable("plumb check aborted (%s): %s" % (kind, detail))
    # 输出流按换行符逐字切：通用按行切分另认统一码行分隔符等边界，会撕裂行
    answers: dict[str, list[dict]] = {}
    for line in proc.stdout.decode("utf-8", "replace").split("\n"):
        if not line:
            continue
        try:
            parsed = json.loads(line)
            row_id = parsed["id"]
            findings = parsed["findings"]
        except (ValueError, KeyError, TypeError) as exc:
            raise EngineUnavailable("plumb emitted an unreadable output line (%r)" % exc) from None
        if row_id in answers:
            raise EngineUnavailable("plumb answered id %r twice" % row_id)
        answers[row_id] = findings
    if set(answers) != seen:
        raise EngineUnavailable(
            "plumb answered a mismatched id set: unasked %r unanswered %r"
            % (sorted(set(answers) - seen)[:5], sorted(seen - set(answers))[:5])
        )
    return answers
