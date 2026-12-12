#!/usr/bin/env python3
"""标准原件取回：按标准登记表补齐本地缓存，一份标准一个目录，摘要值是认件
的唯一判据，对不上即拒绝使用。三种取回形态：直链直接下载；附件页先取页面、
解析候选链接逐个下载、按摘要认出正确的一份；人工取回的只核对在场件、缺件
报出缺哪几份并给步骤指引（步骤在测试行为清单的人工取回条目），不算失败。
在场文件一律先验摘要：一致即视为在册不再下载，不一致即删除重取或拒绝。

本脚本只经路径参数读登记表与缓存，不以缓存目录为工作目录启动解释器；下载
走纯标准库，仅收受超文本传送协议两种方案、限单件体积上限、不执行缓存里的
任何内容。退出码按全仓约定：零为跑完（人工取回缺件照常报出）、一为取回报
废（直链失配、附件页认不出、在场件指纹不符）、二为用法错、三为无法完成判
定（登记表缺席或解析失败）。

用法：python3 scripts/plumb/fetch_standards.py，无参数即按登记表补齐缓存；
登记表路径、缓存目录与只核对不下载三样都以旗标传入，缺省取登记表在册位置
与构建目录下的缓存根。
"""

from __future__ import annotations

import argparse
import hashlib
import os
import re
import sys
import tempfile
import urllib.parse
import urllib.request
from typing import Any

_HOOKS_PLUMB = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.abspath(os.path.join(_HOOKS_PLUMB, "..", ".."))

DEFAULT_REGISTRY = os.path.join(
    REPO_ROOT, "crates", "gloss-plumb", "pack", "standards", "registry.toml"
)
DEFAULT_CACHE = os.path.join(REPO_ROOT, "target", "plumb", "standards")

MAX_BYTES = 256 * 1024 * 1024
MAX_CANDIDATES = 8
TIMEOUT_SECONDS = 60
ALLOWED_SCHEMES = frozenset({"http", "https"})
DOC_SUFFIXES = (".pdf", ".txt")
# 锚元素整体截取：地址与锚文本成对取出，端点式下载地址靠锚文本里的后缀认
CANDIDATE_LINK = re.compile(
    r"""<a\s[^>]*href\s*=\s*["']([^"'#]+)["'][^>]*>(.*?)</a>""",
    re.IGNORECASE | re.DOTALL,
)
MANUAL_STEPS_HINT = (
    "manual fetch steps live in docs/tests/bdd.md (manual retrieval entry);"
    " place the file at the path above and rerun"
)


def sha256_file(path: str) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def load_registry(path: str) -> dict[str, Any]:
    import tomllib

    with open(path, "rb") as fh:
        return tomllib.load(fh)


def entries_of(registry: dict[str, Any]) -> list[dict[str, Any]]:
    out = [dict(row, kind="standard") for row in registry.get("standards") or []]
    out += [dict(row, kind="text-source") for row in registry.get("text_source") or []]
    return out


def fetch_url(url: str, referer: str = "", cap_bytes: int = MAX_BYTES) -> bytes:
    """一次受控取回：仅收两种超文本方案、限时、限体积，超限即中止读取；
    端点式下载地址多带防盗链，候选一律携带所在页面作引用页头。"""
    scheme = urllib.parse.urlsplit(url).scheme
    if scheme not in ALLOWED_SCHEMES:
        raise ValueError("unsupported url scheme: %s" % scheme)
    headers = {"User-Agent": "Mozilla/5.0 (compatible; gloss-fetch-standards/1)"}
    if referer:
        headers["Referer"] = referer
    request = urllib.request.Request(url, headers=headers)
    with urllib.request.urlopen(request, timeout=TIMEOUT_SECONDS) as resp:
        declared = resp.headers.get("Content-Length")
        if declared is not None and int(declared) > cap_bytes:
            raise ValueError("content larger than the %d byte cap: %s" % (cap_bytes, url))
        body = resp.read(cap_bytes + 1)
    if len(body) > cap_bytes:
        raise ValueError("content larger than the %d byte cap: %s" % (cap_bytes, url))
    return body


def page_links(page_url: str, body: bytes) -> list[str]:
    """附件页的候选清单：页内链接按文档后缀过滤——地址本身带后缀的直取，
    端点式下载地址（后缀只在锚文本里）按锚文本认——相对形态并回页面地址、
    去重保序。"""
    text = body.decode("utf-8", "replace")
    seen: list[str] = []
    for raw, label in CANDIDATE_LINK.findall(text):
        joined = urllib.parse.urljoin(page_url, raw.strip())
        path = urllib.parse.urlsplit(joined).path
        text_form = re.sub(r"<[^>]+>", "", label)
        if not path.lower().endswith(DOC_SUFFIXES) and not text_form.lower().endswith(DOC_SUFFIXES):
            continue
        if joined not in seen:
            seen.append(joined)
    return seen[:MAX_CANDIDATES]


def store(body: bytes, dest: str) -> None:
    os.makedirs(os.path.dirname(dest), exist_ok=True)
    handle, temp = tempfile.mkstemp(dir=os.path.dirname(dest), suffix=".part")
    try:
        with os.fdopen(handle, "wb") as fh:
            fh.write(body)
        os.replace(temp, dest)
    except BaseException:
        try:
            os.unlink(temp)
        except OSError:
            pass
        raise


def verify_present(entry: dict[str, Any], dest: str) -> str | None:
    """在场件核对：在场且指纹一致返回空；在场但失配返回失配说明；不在场返回空，
    由调用方用在场判定区分两种空。"""
    if not os.path.isfile(dest):
        return None
    actual = sha256_file(dest)
    if actual == entry["sha256"]:
        return None
    return "digest mismatch: %s (registered %s…, found %s…)" % (
        dest,
        entry["sha256"][:12],
        actual[:12],
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(add_help=True)
    parser.add_argument("--registry", default=DEFAULT_REGISTRY, help="标准登记表路径")
    parser.add_argument("--cache", default=DEFAULT_CACHE, help="本地缓存根目录")
    parser.add_argument("--check", action="store_true", help="只核对在场件，不联网下载")
    args = parser.parse_args(argv)

    try:
        registry = load_registry(args.registry)
    except OSError as exc:
        print("error: registry unreadable: %s (%s)" % (args.registry, exc), file=sys.stderr)
        return 3
    except ValueError as exc:
        print("error: registry unparsable: %s (%s)" % (args.registry, exc), file=sys.stderr)
        return 3

    failures: list[str] = []
    missing_manual: list[str] = []
    ok_count = 0
    all_entries = entries_of(registry)
    for entry in all_entries:
        key = str(entry["key"])
        dest = os.path.join(args.cache, key, str(entry["file"]))
        problem = verify_present(entry, dest)
        if problem is None and os.path.isfile(dest):
            ok_count += 1
            continue
        if problem is not None:
            if str(entry.get("fetch")) == "manual":
                print("manual-retrieval file has the wrong digest:", file=sys.stderr)
                print("    %s" % problem, file=sys.stderr)
                print("    help: %s" % MANUAL_STEPS_HINT, file=sys.stderr)
                failures.append("%s: wrong digest on manually placed file" % key)
            else:
                try:
                    os.unlink(dest)
                except OSError:
                    pass
                failures.append("%s: %s" % (key, problem))
            continue
        if str(entry.get("fetch")) == "manual":
            missing_manual.append(
                "manual retrieval missing: %s (%s)\n    place it at: %s\n    %s"
                % (key, entry["file"], dest, MANUAL_STEPS_HINT)
            )
            continue
        if args.check:
            failures.append("%s: file missing (rerun without --check to fetch)" % key)
            continue
        url = str(entry.get("url") or "")
        try:
            if str(entry.get("fetch")) == "attachment-page":
                candidates = page_links(url, fetch_url(url))
                if not candidates:
                    failures.append("%s: attachment page lists no document links" % key)
                    continue
                placed = False
                for candidate in candidates:
                    body = fetch_url(candidate, referer=url)
                    if hashlib.sha256(body).hexdigest() == entry["sha256"]:
                        store(body, dest)
                        placed = True
                        break
                if not placed:
                    failures.append(
                        "%s: none of %d page candidates matched the registered digest"
                        % (key, len(candidates))
                    )
            else:
                body = fetch_url(url)
                if hashlib.sha256(body).hexdigest() != entry["sha256"]:
                    failures.append(
                        "%s: downloaded bytes do not match the registered digest, rejected (%s)"
                        % (key, url)
                    )
                    continue
                store(body, dest)
        except (OSError, ValueError) as exc:
            failures.append("%s: fetch failed (%s)" % (key, exc))
            continue
        ok_count += 1

    for line in missing_manual:
        print(line, file=sys.stderr)
    for line in failures:
        print("error: %s" % line, file=sys.stderr)
    print(
        "standards cache: %d/%d in place, %d manual-missing, %d failed"
        % (ok_count, len(all_entries), len(missing_manual), len(failures))
    )
    if failures:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
