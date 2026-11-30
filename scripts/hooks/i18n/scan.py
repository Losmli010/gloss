"""文案域的共享扫描面：行清单读取（装入器在场走共享缓存，缺省自行读取）、
本语言（rs）与清单格式（TOML）文件的全树枚举，供域内各检查模块复用；遍历
剪去构建产物与版本库目录并排序，保证输出确定。"""

from __future__ import annotations

import os
from collections.abc import Iterator
from typing import Any


def read_lines(path: str, loader: Any = None) -> list[str]:
    if loader is not None:
        return loader.read_text(path, errors="replace").split("\n")
    with open(path, encoding="utf-8", errors="replace") as fh:
        return fh.read().split("\n")


def scan_all_rs(root: str) -> Iterator[str]:
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = sorted(d for d in dirnames if d not in ("target", ".git"))
        for name in sorted(filenames):
            if name.endswith(".rs"):
                yield os.path.join(dirpath, name)


def scan_all_toml(root: str) -> Iterator[str]:
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = sorted(d for d in dirnames if d not in ("target", ".git"))
        for name in sorted(filenames):
            if name.endswith(".toml"):
                yield os.path.join(dirpath, name)
