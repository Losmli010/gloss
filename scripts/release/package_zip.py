#!/usr/bin/env python3
"""把发布构建的可执行文件压成便携压缩包（zip）。
用法：python3 scripts/release/package_zip.py <gloss-executable> <output.zip> [--sidecar-ext <ext>] [--allow-sidecar <name>]... [--icon <png>]
可执行文件与同目录旁置的动态库压进压缩包根；旁置动态库按扩展名识别，
扩展名经旗标（--sidecar-ext）指定，收不带点与分隔符的裸词形态；缺省
动态库扩展名（dll）对应系统（Windows）形态，系统（Linux）传共享库
扩展名（so）。旁置动态库按显式放行名单收口（--allow-sidecar），名单
可重复、缺省为空；名单外的动态库与放行而缺位的动态库都显式报错不打包
——构建目录里的杂散动态库会随自更新换装落到用户安装位。桌面入口图标
经旗标（--icon）随包携带，包内名固定为桌面入口指向名（gloss.png），即
与可执行文件同目录的该位图，源文件缺席显式报错。自更新按可执行文件名
在解包现场定位载荷，旁置文件随行换装（载荷结构契约见更新模块的共享核
心）。
"""

from __future__ import annotations

import os
import re
import sys
import zipfile

SIDE_EXT_RE = re.compile(r"[a-z0-9]+")

# 桌面入口图标的包内名：入口文件指向与可执行文件同目录的该位图
DESKTOP_ICON_ARC_NAME = "gloss.png"


def payload_files(
    exe: str, sidecar_ext: str, allowed_sidecars: list[str], icon: str | None = None
) -> list[tuple[str, str]]:
    """载荷清单（源路径加包内名）：可执行文件本体、放行名单内的同目录旁置动态库（按给定扩展名识别）与可选的桌面入口图标，本体在前、旁置按名排序、图标殿后保证清单稳定；扩展名收不带点与分隔符的裸词，图标源文件缺席显式报错——静默缺位让用户桌面入口恒退回主题图标。"""
    ext = sidecar_ext.lower()
    if not SIDE_EXT_RE.fullmatch(ext):
        raise SystemExit(
            "error: sidecar extension must be a bare word like dll or so"
            " (no dots or separators): %s" % sidecar_ext
        )
    directory = os.path.dirname(os.path.abspath(exe))
    exe_name = os.path.basename(exe)
    allowed = {name.lower() for name in allowed_sidecars}
    suffix = ".%s" % ext
    on_disk = {
        name.lower(): name
        for name in sorted(os.listdir(directory))
        if name.lower().endswith(suffix)
    }
    stray = sorted(name for lower, name in on_disk.items() if lower not in allowed)
    if stray:
        raise SystemExit(
            "error: unexpected sidecar file(s) beside the executable: %s"
            " (allow-list them with --allow-sidecar or remove them from the"
            " build directory)" % ", ".join(stray)
        )
    missing = sorted(lower for lower in allowed if lower not in on_disk)
    if missing:
        raise SystemExit(
            "error: allowed sidecar file(s) not found beside the executable: %s"
            % ", ".join(missing)
        )
    names = [exe_name]
    names.extend(on_disk[lower] for lower in sorted(allowed))
    entries = [(os.path.join(directory, name), name) for name in names]
    if icon is not None:
        if not os.path.isfile(icon):
            raise SystemExit("error: icon file not found: %s" % icon)
        entries.append((icon, DESKTOP_ICON_ARC_NAME))
    return entries


def main() -> int:
    argv = sys.argv[1:]
    sidecar_ext = "dll"
    icon: str | None = None
    allowed: list[str] = []
    rest: list[str] = []
    while argv:
        arg = argv.pop(0)
        if arg == "--sidecar-ext":
            if not argv:
                print("error: --sidecar-ext needs a value", file=sys.stderr)
                return 2
            sidecar_ext = argv.pop(0)
            if not SIDE_EXT_RE.fullmatch(sidecar_ext.lower()):
                print(
                    "error: --sidecar-ext takes a bare word like dll or so (no dots or separators)",
                    file=sys.stderr,
                )
                return 2
        elif arg == "--allow-sidecar":
            if not argv:
                print("error: --allow-sidecar needs a value", file=sys.stderr)
                return 2
            allowed.append(argv.pop(0))
        elif arg == "--icon":
            if not argv:
                print("error: --icon needs a value", file=sys.stderr)
                return 2
            icon = argv.pop(0)
        else:
            rest.append(arg)
    if len(rest) != 2:
        print(
            "usage: %s <path/to/gloss-executable> <output.zip>"
            " [--sidecar-ext <ext>] [--allow-sidecar <name>]... [--icon <png>]" % sys.argv[0],
            file=sys.stderr,
        )
        return 2
    # 名单可重复传参；解析边界即去重，载荷清单不因重复旗标出重复条目
    allowed = sorted(set(allowed))
    exe, out = rest
    if not os.path.isfile(exe):
        print(
            "error: executable not found: %s (run cargo build --release --target <triple> first)"
            % exe,
            file=sys.stderr,
        )
        return 1
    try:
        files = payload_files(exe, sidecar_ext, allowed, icon=icon)
    except SystemExit as failure:
        print(failure.code, file=sys.stderr)
        return 1
    for path, _ in files:
        if not os.path.isfile(path):
            print("error: payload file missing: %s" % path, file=sys.stderr)
            return 1
    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
    # 覆盖同名旧产物；压缩（deflate）与解压端（更新模块）的能力面对齐
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as bundle:
        for path, arcname in files:
            bundle.write(path, arcname=arcname)
    print("ok: %s (%s)" % (out, ", ".join(arcname for _, arcname in files)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
