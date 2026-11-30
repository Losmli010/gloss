#!/usr/bin/env python3
"""文案表门禁的命令入口：按路径直接执行本文件即运行文案域的五条检查，与按
模块方式调用本包等价（对齐约束门禁子包的入口形态）；首参可选为仓库根，缺
省按本文件位置向上回溯。"""

import os
import sys

_HOOKS = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
if _HOOKS not in sys.path:
    sys.path.insert(0, _HOOKS)

import i18n  # noqa: E402

if __name__ == "__main__":
    sys.exit(i18n.main())
