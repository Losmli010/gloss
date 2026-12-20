"""约束门禁·语言规范：字符事实单源——语言判罚实现不私持语言字符字面量。

规范包事实表（crates/gloss-plumb/pack/facts/）是字符事实的唯一出处，判罚
实现里出现事实面成员即判罚——私有字符事实会绕过单源，复刻同字异判的漂
移。判罚面是规范引擎的本语言源码树（命令行壳除外）与生产侧适配器的语
言门门面加同名目录，内联测试模块不计——夹具是样本文本不是字符事
实；开发侧语言规范库的判罚模块英文区（english）与代码引用（coderef）两文
件加包初始化脚本，派生模块（chinese）按派生处豁免，测试文件随测试目标豁
免。判罚模式自事实表动态构建，取各判据字符面的非（ASCII）成员；变体选择
符不可见，不作判罚对象。正则组合与结构记号、降级兜底常量按计划仍住代码，
行尾放行标记（langspec:allow）加缘由后豁免；事实表缺席或损坏按失败关闭退
出。字面量提取复用文案门禁的本语言（Rust）状态机与脚本语法树的常量收集。
违规经统一诊断出口带规则标识报告，证据为命中行不截断。判定口径与取舍见
记录文件。
"""

from __future__ import annotations

import ast
import os
import sys
from typing import Any

import gate_report
import tomllib
from i18n import literal

from . import manifests

RULE_LANGSPEC_LITERAL = "LANGSPEC-LITERAL"

LANGSPEC_LITERAL_REMEDY = (
    "derive the face from the plumb pack fact tables"
    " (crates/gloss-plumb/pack/facts/) instead of holding a private copy, or"
    " add langspec:allow with a reason for structural marks, message"
    " typography and degrade fallbacks"
)

DATA_SOURCE_DIR = os.path.join("crates", "gloss-plumb", "pack", "facts")

ALLOW_MARKER = "langspec:allow"

# 判罚模式读的判据面：场景标点两份、数字附随面五份、注记括号锚点判定面两
# 份、中性面一份、弯引号定界对两端、句末标点面与破折号省略号家族各一份；
# 西文标点与数字夹住面不含非英文字符，读入只为口径完整；音标字符面与裸词
# 登记面不入模式——键形属（ASCII）形态，缘由是数据体不是判罚事实；兼容汉
# 字、异体字与异形词三表是映射表，键值经消费规则落判罚，字面量不进判罚实
# 现
FACE_KEYS = (
    ("zh_chars", ("faces", "punct")),
    ("en_chars", ("faces", "punct")),
    ("digit_attached", ("faces", "after_shared")),
    ("digit_attached", ("faces", "after_zh")),
    ("digit_attached", ("faces", "before_shared")),
    ("digit_attached", ("faces", "before_zh")),
    ("digit_attached", ("faces", "between")),
    ("gloss_anchor", ("faces", "function_words")),
    ("gloss_anchor", ("runs",)),
    ("shared_math", ("faces", "math")),
    ("curly_pair", ("open",)),
    ("curly_pair", ("close",)),
    ("sentence_finals", ("faces", "finals")),
    ("dash_ellipsis", ("faces", "family")),
)

# 变体选择符不可见，混进模式会让证据行与命中都对不上号；变体选择符脱离基
# 字符单独成字面量的形态属病态，不作判罚对象
INVISIBLE_SELECTORS = frozenset({"\ufe0e", "\ufe0f"})

# 判罚面：引擎（规范分包源码树，命令行壳除外——命令行是输入输出协议与
# 消息排版层，不判语言）与生产侧适配器（语言门门面加同名目录）
ENGINE_DIR = os.path.join("crates", "gloss-plumb", "src")
ENGINE_SHELL_DIR = os.path.join("crates", "gloss-plumb", "src", "bin")
PROD_JUDGE_FILE = os.path.join("crates", "gloss-core", "src", "pipeline", "lang_gate.rs")
PROD_JUDGE_DIR = os.path.join("crates", "gloss-core", "src", "pipeline", "lang_gate")
DEV_JUDGE_DIR = os.path.join("scripts", "hooks", "language_spec")

# 开发侧派生模块按派生处豁免（运行时装入事实表并派生各字符面，表面政策的
# 切分与掩蔽住此模块），测试文件随测试目标豁免（判罚面夹具住测试模块）
DEV_DERIVATION_MODULE = "chinese.py"

MISSING_DATA_MESSAGE = "the plumb pack fact tables are missing: %s" % DATA_SOURCE_DIR

MISSING_DATA_REMEDY = (
    "restore %s; without it the character faces cannot be read and the"
    " literal scan cannot be built" % DATA_SOURCE_DIR
)

EMPTY_SURFACE_MESSAGE = "the language-judgment scan surface is empty: no judgment files found"

EMPTY_SURFACE_REMEDY = (
    "run the gate from the workspace root; an empty judgment surface means the"
    " literal scan cannot complete"
)


def face_chars(root: str, loader: Any = None) -> frozenset[str]:
    """判罚模式：事实表各判据字符面的非英文字节（ASCII）成员并集（剔除不可
    见变体选择符）。

    事实表目录缺席按失败关闭退出——判罚面建不出来时宁可拦门禁，不放行扫
    描。判据表与面键缺失按损坏处置（数据形态由规范包装载校验前置锁定），
    面表不全时模式带洞等于放行私面，绝不静默缩面。"""
    base = os.path.join(root, DATA_SOURCE_DIR)
    if not os.path.isdir(base):
        gate_report.fail(
            gate_report.Finding(
                rule=gate_report.RULE_EMPTY_SURFACE,
                path=DATA_SOURCE_DIR,
                line=0,
                message=MISSING_DATA_MESSAGE,
                remedy=MISSING_DATA_REMEDY,
            )
        )
        sys.exit(gate_report.EXIT_INFRA)
    tables: dict[str, dict] = {}
    for name in sorted(os.listdir(base)):
        path = os.path.join(base, name)
        if not name.endswith(".toml") or not os.path.isfile(path):
            continue
        try:
            data = tomllib.loads(manifests.read_text(path, loader))
            tables[data.get("meta", {}).get("name", "")] = data
        except (tomllib.TOMLDecodeError, KeyError, TypeError) as exc:
            gate_report.fail(
                gate_report.infra_failure(
                    "cannot read the character faces from %s: %s" % (name, exc)
                )
            )
            sys.exit(gate_report.EXIT_INFRA)
    chars = set()
    for name, keys in FACE_KEYS:
        if name not in tables:
            gate_report.fail(
                gate_report.infra_failure(
                    "the fact table %s is missing from %s" % (name, DATA_SOURCE_DIR)
                )
            )
            sys.exit(gate_report.EXIT_INFRA)
        try:
            node: Any = tables[name]
            for key in keys:
                node = node[key]
        except (KeyError, TypeError) as exc:
            gate_report.fail(
                gate_report.infra_failure(
                    "cannot read the face %s.%s: %s" % (name, ".".join(keys), exc)
                )
            )
            sys.exit(gate_report.EXIT_INFRA)
        if isinstance(node, str):
            chars.update(node)
        else:
            for run in node:
                chars.update(run)
    return frozenset(ch for ch in chars if ord(ch) > 127 and ch not in INVISIBLE_SELECTORS)


# 整文件测试模块与测试夹具：随声明点的测试开关编译（生产面不见此件），判
# 罚面按文件干排除——夹具是样本文本不是字符事实；新增整文件测试模块在此
# 同步登记
WHOLE_FILE_TEST_STEMS = frozenset({"tests", "guide_tests", "tests_fixtures", "samples"})


def is_whole_file_test(path: str) -> bool:
    stem = os.path.splitext(os.path.basename(path))[0]
    return stem in WHOLE_FILE_TEST_STEMS


def engine_judge_files(root: str) -> list[str]:
    """引擎判罚面：规范分包本语言源码树除命令行壳与整文件测试模块外的全部
    源码。"""
    shell = os.path.join(root, ENGINE_SHELL_DIR)
    return [
        path
        for path in manifests.walk_rs(os.path.join(root, ENGINE_DIR))
        if not path.startswith(shell) and not is_whole_file_test(path)
    ]


def prod_judge_files(root: str) -> list[str]:
    """生产侧适配器：语言门（lang_gate）门面加同名目录全部本语言源码，整文
    件测试模块与夹具除外。"""
    files = []
    facade = os.path.join(root, PROD_JUDGE_FILE)
    if os.path.isfile(facade):
        files.append(facade)
    files.extend(
        path
        for path in manifests.walk_rs(os.path.join(root, PROD_JUDGE_DIR))
        if not is_whole_file_test(path)
    )
    return files


def dev_judge_files(root: str) -> list[str]:
    """开发侧判罚模块：语言规范库目录下除派生模块与测试文件外的脚本。"""
    base = os.path.join(root, DEV_JUDGE_DIR)
    if not os.path.isdir(base):
        return []
    out = []
    for name in sorted(os.listdir(base)):
        path = os.path.join(base, name)
        if not name.endswith(".py") or not os.path.isfile(path):
            continue
        if name == DEV_DERIVATION_MODULE or name.endswith("_test.py"):
            continue
        out.append(path)
    return out


def rs_face_lines(src: str, faces: frozenset[str]) -> dict[int, tuple[int, str]]:
    """本语言（Rust）源码里命中判罚模式的（起始行，结束行，片段）：字面量提
    取复用文案门禁的状态机（注释、属性与内联测试模块天然出界），片段内容按
    行归集；逐行命中向相邻行并段——多行字面量（逐元素成行的常量数组）成单
    一跨度，放行标记落任一行即整段豁免，行尾注释不随排版重排失位。"""
    texts: dict[int, str] = {}
    literal.literal_lines(src, texts)
    flagged = sorted(
        line for line, fragment in texts.items() if any(ch in faces for ch in fragment)
    )
    spans: dict[int, tuple[int, str]] = {}
    last_start = 0
    last_end = 0
    for line in flagged:
        if last_end == line - 1:
            _end, fragment = spans[last_start]
            spans[last_start] = (line, fragment + "\n" + texts[line])
        else:
            spans[line] = (line, texts[line])
            last_start = line
        last_end = line
    return spans


def py_face_lines(src: str, faces: frozenset[str]) -> dict[int, tuple[int, str]]:
    """脚本源码里命中判罚模式的（起始行，结束行，片段）：语法树收集字符串
    常量，文档字符串（模块与类、函数首语句）随注释豁免，其余常量逐个核对，
    跨行常量携带整体行界供放行标记核对。"""
    tree = ast.parse(src)
    docstrings = set()
    for node in ast.walk(tree):
        if isinstance(node, (ast.Module, ast.ClassDef, ast.FunctionDef, ast.AsyncFunctionDef)):
            body = node.body
            if (
                body
                and isinstance(body[0], ast.Expr)
                and isinstance(body[0].value, ast.Constant)
                and isinstance(body[0].value.value, str)
            ):
                docstrings.add(id(body[0].value))
    hits: dict[int, tuple[int, str]] = {}
    for node in ast.walk(tree):
        if not isinstance(node, ast.Constant) or not isinstance(node.value, str):
            continue
        if id(node) in docstrings:
            continue
        if any(ch in faces for ch in node.value):
            end = node.end_lineno or node.lineno
            hits[node.lineno] = (end, node.value)
    return hits


def marked_lines_of(lines: list[str], no: int, end: int) -> list[tuple[int, str]]:
    """跨度内与紧邻注释行上带放行标记的（行号，行文）：跨度任一行带标记即整
    段豁免；紧邻的独立注释行视作行尾标记的排版续行——排版工具把超宽的行尾
    注释折到下一行是既定形态，标记随注释走。"""
    out = []
    for marked in range(no, end + 1):
        line = lines[marked - 1] if marked <= len(lines) else ""
        if ALLOW_MARKER in line:
            out.append((marked, line))
    for at in (end + 1, no - 1):
        if not 1 <= at <= len(lines):
            continue
        line = lines[at - 1]
        if line.strip().startswith(("//", "#")) and ALLOW_MARKER in line:
            out.append((at, line))
    return out


def run(
    root: str, loader: Any = None, report: manifests.Reporter | None = None
) -> tuple[list[str], list[str]]:
    """执行语言字符字面量单源约束，返回通过与失败两个清单。"""
    rep = report if report is not None else manifests.Reporter()
    faces = face_chars(root, loader)
    oks = []
    scanned = 0
    violations = 0
    for path, extractor in (
        *[(f, rs_face_lines) for f in engine_judge_files(root)],
        *[(f, rs_face_lines) for f in prod_judge_files(root)],
        *[(f, py_face_lines) for f in dev_judge_files(root)],
    ):
        scanned += 1
        src = manifests.read_text(path, loader)
        lines = src.split("\n")
        for no, (end, _fragment) in sorted(extractor(src, faces).items()):
            marked_lines = marked_lines_of(lines, no, end)
            if marked_lines:
                for marked, line in marked_lines:
                    if gate_report.allow_reason_missing(ALLOW_MARKER, line):
                        rep.note(
                            gate_report.allow_reason_finding(
                                ALLOW_MARKER, manifests.rel(root, path), marked, line
                            )
                        )
                        violations += 1
                continue
            line = lines[no - 1] if no <= len(lines) else ""
            violations += 1
            rep.note(
                gate_report.Finding(
                    rule=RULE_LANGSPEC_LITERAL,
                    path=manifests.rel(root, path),
                    line=no,
                    message="language character literal outside the fact tables and"
                    " derivation sites",
                    evidence=line,
                    remedy=LANGSPEC_LITERAL_REMEDY,
                )
            )
    if scanned == 0:
        gate_report.fail(
            gate_report.Finding(
                rule=gate_report.RULE_EMPTY_SURFACE,
                path="",
                line=0,
                message=EMPTY_SURFACE_MESSAGE,
                remedy=EMPTY_SURFACE_REMEDY,
            )
        )
        sys.exit(gate_report.EXIT_INFRA)
    oks.append(
        "language spec literals single-sourced (%d judgment files scanned, %d violations)"
        % (scanned, violations)
    )
    return oks, rep.lines
