#!/usr/bin/env python3
"""注释纪律门禁·文档：标记语言（Markdown）文档逐行受检——自述、说明、安
全政策、测试清单与提示词模板；豁免面与行级判罚由语言规范库的代码引用规则
承载，其中书写纪律的字符级主体判定经中英两区适配器整批审计规范引擎命令
行（会话由注释门禁路由开关、收尾解析回填，引擎缺席失败关闭），三刀短路
与文档代码四标识按仓库表面政策留在本侧；文档的结构判罚（标题层级、重名
标题、围栏闭合）移交排版门禁工具（rumdl），本门禁只管书写纪律。违规以带
规则标识的条目返回。受检面策略：注释记录目录与使用手册目录不在书写受检
面，由标点门禁单独受检；提示词模板入受检面，英文模板目录的行文按路径分
派英文区判据。由注释门禁路由调用，与语言规范库同源共用；本模块自身注释
同规。
"""

from __future__ import annotations

import os
import sys

_HOOKS = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
if _HOOKS not in sys.path:
    sys.path.insert(0, _HOOKS)

import gate_report  # noqa: E402
from language_spec.coderef import ZONE_CHINESE, ZONE_ENGLISH, markdown_problems  # noqa: E402

EXEMPT_DIRS = (
    "docs" + os.sep + "comments" + os.sep,
    "docs" + os.sep + "manual" + os.sep,
)


def handles(rel: str) -> bool:
    """文件类型是否归本门禁：标记语言文档，记录目录与使用手册目录除外。"""
    if os.path.splitext(os.path.basename(rel))[1] != ".md":
        return False
    return not rel.startswith(EXEMPT_DIRS)


def prose_zone(rel: str) -> str:
    """文档行文的表述区归属：提示词目录下的英文模板目录按路径段分派英文
    区判据，其余标记语言文档落中文区主体判定；区归属由本门禁把关，判据在
    语言规范库。"""
    parts = rel.split(os.sep)
    if "prompts" in parts:
        index = parts.index("prompts")
        if index + 1 < len(parts) and parts[index + 1] == "en":
            return ZONE_ENGLISH
    return ZONE_CHINESE


def check(rel: str, src: str) -> list[gate_report.Finding]:
    """文档逐行受检，判定走语言规范库的标记语言遍历入口，区归属随路径分派。"""
    return markdown_problems(rel, src, prose_zone(rel))
