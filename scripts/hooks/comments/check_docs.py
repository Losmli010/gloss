#!/usr/bin/env python3
"""注释纪律门禁·文档：标记语言（Markdown）文档逐行受检——自述、说明、安
全政策、测试清单与提示词模板；豁免面与行级判罚由语言规范库的代码引用规则
承载，其中书写纪律的字符级主体判定经中英两区适配器整批审计规范引擎命令
行（会话由注释门禁路由开关、收尾解析回填，引擎缺席失败关闭），三刀短路
与文档代码四标识按仓库表面政策留在本侧；文档的结构判罚（标题层级、重名
标题、围栏闭合）移交排版门禁工具（rumdl），本门禁只管书写纪律。逐行判定
之外本门禁承载整篇记录（工作包 7.4）：受检面内每份文档整篇一条记录送仓库
文档档，引擎的文档作用面发现统一折入提示级标识（PROSE-DOCUMENT）只报不
改；记录目录不进整篇面，使用手册目录与中文区文档在册。违规以带规则标识的
条目返回。受检面策略：注释记录目录与使用手册目录不在书写受检面，由标点
门禁单独受检；提示词模板入受检面，英文模板目录的行文按路径分派英文区判
据；编码助手目录的点标记文件是带前置元数据的协议件，字段名与取值由客户
端解析约定，不入书写受检面。由注释门禁路由调用，与语言规范库同源共用；
本模块自身注释同规。
"""

from __future__ import annotations

import os
import sys

_HOOKS = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
if _HOOKS not in sys.path:
    sys.path.insert(0, _HOOKS)

import gate_report  # noqa: E402
from language_spec import document  # noqa: E402
from language_spec.coderef import ZONE_CHINESE, ZONE_ENGLISH, markdown_problems  # noqa: E402

EXEMPT_DIRS = (
    "docs" + os.sep + "comments" + os.sep,
    "docs" + os.sep + "manual" + os.sep,
)

# 编码助手（ZCode）的共享目录：技能与命令是带前置元数据的协议件，不入书写
# 受检面，机械修复面随同一谓词收敛
ASSISTANT_DIR = ".zcode" + os.sep

# 整篇记录的手册目录：使用手册不在书写受检面（逐行交标点门禁），但带编号标
# 题的成篇文档正在这里，整篇记录单独纳入
MANUAL_DIR = "docs" + os.sep + "manual" + os.sep


def handles(rel: str) -> bool:
    """文件类型是否归本门禁：标记语言文档，编码助手目录、记录目录与使用手
    册目录除外。"""
    if os.path.splitext(os.path.basename(rel))[1] != ".md":
        return False
    if rel.startswith(ASSISTANT_DIR):
        return False
    return not rel.startswith(EXEMPT_DIRS)


def handles_document_record(rel: str) -> bool:
    """文件是否进整篇记录的受检面：标记语言文档，编码助手目录与记录目录除
    外；使用手册目录在册（成篇文档带编号标题，逐行豁免不连带整篇豁免），其
    余按表述区归属只收中文区——文档族规则是中文体例，英文模板目录不送整篇
    记录。"""
    if os.path.splitext(os.path.basename(rel))[1] != ".md":
        return False
    if rel.startswith(ASSISTANT_DIR):
        return False
    if rel.startswith(EXEMPT_DIRS[0]):
        return False
    if rel.startswith(MANUAL_DIR):
        return True
    return prose_zone(rel) == ZONE_CHINESE


def register_document_record(rel: str, src: str) -> list[gate_report.Finding]:
    """整篇记录的登记入口：每份文档一条记录送仓库文档档（会话收尾整批解析），
    即刻返回空表；发现经文档适配器统一折入提示级标识，警告通道只报不改。"""
    return document.document_problems(rel, src)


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
