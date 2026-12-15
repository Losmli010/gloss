#!/usr/bin/env python3
"""依据核验记录核对门禁：规则依据与核验记录、标准登记表三方核对，引文改了
一个字或标准换了版本，记录立刻失效。核对四条件：每条依据都有记录；记录里
的引文摘要值等于规则文件里当前的引文（按引文字符串的原样编码字节计算摘
要）；记录里的原件摘要值等于登记表里当前的版本；自标照录的依据必须机器核
过（逐字或字形命中）或对上登记表渲染核对台账里的人工核对记录。另核引用不
悬空：依据所引标准必须落在登记表的原件条目或非标准来源登记里，两头都认不
出即罚。记录侧只进不出：规则未落盘批次的既有核验行与不迁规则的核验历史
按陈旧行计数报告，不判罚，规则落盘后同键记录自动转为受检（设计 7.8 的四
条件只对仓内在场依据设界）。

规则文件的受检形态是规范分包的规则目录（字段族落盘后随工作包 3.7 接进纯
文本门禁组合）；规则目录缺席按无法完成判定退出，不静默放行。全量旗标：
需要规范工作区（环境变量给出路径）在册，
其自带的核验脚本对着原件跑出记录、经导出脚本转成仓内格式后写回登记目录
（仓内规则目录随行传给导出脚本，新立规则的依据按同文同源机器核验行派
生），随后对本仓记录做无规则侧的完整性复核（方式取值、原件指纹对表、渲染
台账覆盖）；工作区或导出脚本缺席按无法完成判定退出，缺原件由导出脚本报出
缺哪几份。违规报告经统一诊断出口打印，退出码按全脚本统一约定；用法与旗标
看命令帮助，规则目录与登记目录都可显式传入，缺省取规范分包的约定位置。
"""

from __future__ import annotations

import argparse
import hashlib
import io
import os
import re
import subprocess
import sys
from typing import Any

import gate_report
import tomllib

_HOOKS = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.abspath(os.path.join(_HOOKS, "..", ".."))

RULE_BASIS_RECORD_MISSING = "BASIS-RECORD-MISSING"
RULE_BASIS_QUOTE_DRIFT = "BASIS-QUOTE-DRIFT"
RULE_BASIS_EDITION_DRIFT = "BASIS-EDITION-DRIFT"
RULE_BASIS_NOT_VERIFIED = "BASIS-NOT-VERIFIED"
RULE_BASIS_DANGLING = "BASIS-DANGLING"

MACHINE_METHODS = frozenset({"exact", "glyph"})
RENDER_METHOD = "render"
KNOWN_METHODS = MACHINE_METHODS | {RENDER_METHOD, "skip"}
RECORD_MISSING_REMEDY = (
    "rerun the full basis verification (just basis) with the standards"
    " originals in place to regenerate the record"
)
QUOTE_DRIFT_REMEDY = (
    "the citation text changed since the last verification — restore it or"
    " rerun the full basis verification"
)
EDITION_DRIFT_REMEDY = (
    "the standard edition or the recorded original moved — rerun the full"
    " basis verification against the registered original"
)
NOT_VERIFIED_REMEDY = (
    "a primary citation must be machine-verified (exact or glyph) or covered"
    " by the registry render-check ledger"
)
DANGLING_REMEDY = (
    "register the cited source in the standards registry (or its non-standard"
    " table) before citing it"
)
WORKSPACE_REMEDY = (
    "point PLUMB_WORKSPACE at the plumb workspace; the migration-period"
    " verification runs its own script against the originals there"
)

DEFAULT_RULES_DIR = os.path.join(REPO_ROOT, "crates", "gloss-plumb", "pack", "rules")
DEFAULT_STANDARDS_DIR = os.path.join(REPO_ROOT, "crates", "gloss-plumb", "pack", "standards")
CONVERTER_REL = os.path.join("wp-0-2-gloss-export", "export_verification.py")

LEDGER_TOKEN = re.compile(r"([A-Z]\d-\d{3})#(\d+)")
YEAR_TOKEN = re.compile(r"(19\d{2}|20\d{2})")


def sha256_text(text: str) -> str:
    """引文摘要：按引文字符串的原样编码字节计算，改动一字即失配。"""
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def load_toml(path: str, loader: Any = None) -> dict[str, Any]:
    """表格数据装载：经并轨装入器读字节（缓存共享），缺席自行打开；
    解析失败原样抛出，由调用方按失败关闭处置。"""
    if loader is not None:
        data = loader.read_bytes(path)
    else:
        with open(path, "rb") as fh:
            data = fh.read()
    return tomllib.load(io.BytesIO(data))


def load_rules(rules_dir: str, loader: Any = None) -> dict[str, tuple[str, list[dict[str, Any]]]]:
    """规则目录到“规则号到（文件，依据清单）”的映射：递归收集，解析失败失败关闭。"""
    out: dict[str, tuple[str, list[dict[str, Any]]]] = {}
    if not os.path.isdir(rules_dir):
        raise FileNotFoundError(rules_dir)
    for base, _dirs, files in os.walk(rules_dir):
        for name in sorted(files):
            if not name.endswith(".toml"):
                continue
            path = os.path.join(base, name)
            data = load_toml(path, loader)
            rule_id = str(data.get("id") or "")
            if not rule_id:
                raise ValueError("rule file without id: %s" % path)
            out[rule_id] = (path, list(data.get("basis") or []))
    return out


def ledger_covers(registry: dict[str, Any]) -> dict[str, set[tuple[str, int]]]:
    """渲染核对台账：登记键到（规则短号，依据序号）集合，记号逐个解析。"""
    out: dict[str, set[tuple[str, int]]] = {}
    for row in registry.get("standards") or []:
        hits: set[tuple[str, int]] = set()
        for rec in row.get("render_check") or []:
            found = LEDGER_TOKEN.findall(str(rec.get("covers") or ""))
            hits.update((short, int(idx)) for short, idx in found)
        if hits:
            out[str(row["key"])] = hits
    return out


def edition_rows(registry: dict[str, Any]) -> dict[str, dict[str, Any]]:
    """登记键到条目：原件条目与文本原件条目同一命名空间。"""
    out: dict[str, dict[str, Any]] = {}
    for section in ("standards", "text_source"):
        for row in registry.get(section) or []:
            out[str(row["key"])] = row
    return out


def non_standard_patterns(registry: dict[str, Any]) -> list[str]:
    return [str(row.get("pattern") or "") for row in registry.get("non_standard") or []]


def resolve_standard(standard: str, registry: dict[str, Any]) -> str | None:
    """依据的标准字段到登记键：数字串带边界匹配认标准号，命中多行按年份收窄；
    认不出再看非标准来源登记。返回空表示悬空。"""
    entries = [
        row
        for row in registry.get("standards") or []
        if number_matches(standard, str(row["number"]))
    ]
    if not entries:
        for pattern in non_standard_patterns(registry):
            if pattern and pattern in standard:
                return pattern
        return None
    year = None
    found = YEAR_TOKEN.search(standard)
    if found:
        year = found.group(1)
        same = [row for row in entries if str(row.get("year")) == year]
        if same:
            return str(same[0]["key"])
        return None
    return str(entries[0]["key"])


def number_matches(standard: str, number: str) -> bool:
    """标准号认法：取编号末段数字串做带边界匹配，前后不许接数字——
    一万五千八百三十四号与一万五千八百三十五号是两份标准，不许互相冒认。"""
    digits = (number or "").split()[-1]
    if not digits:
        return False
    if digits.isdigit():
        return re.search(r"(?<!\d)%s(?!\d)" % re.escape(digits), standard) is not None
    return digits in standard


def short_rule(rule_id: str) -> str:
    return rule_id.split(".")[0]


def check(
    rules: dict[str, tuple[str, list[dict[str, Any]]]],
    registry: dict[str, Any],
    record: dict[str, Any],
) -> list[gate_report.Finding]:
    """四方核对：依据、规则、记录、登记表两两对齐，违规条目即时汇集。"""
    findings: list[gate_report.Finding] = []
    rows: dict[tuple[str, int], dict[str, Any]] = {}
    for row in record.get("basis") or []:
        key = (str(row.get("rule") or ""), int(row.get("basis", -1)))
        if key in rows:
            findings.append(
                gate_report.Finding(
                    rule=RULE_BASIS_RECORD_MISSING,
                    path="verification.toml",
                    line=0,
                    message="duplicate record row for %s #%d" % key,
                    remedy=RECORD_MISSING_REMEDY,
                )
            )
            continue
        rows[key] = row
    editions = edition_rows(registry)
    covers = ledger_covers(registry)
    for rule_id in sorted(rules):
        rule_path, bases = rules[rule_id]
        for idx, basis in enumerate(bases):
            key = (rule_id, idx)
            where = rule_path
            row = rows.get(key)
            if resolve_standard(str(basis.get("standard") or ""), registry) is None:
                findings.append(
                    gate_report.Finding(
                        rule=RULE_BASIS_DANGLING,
                        path=where,
                        line=0,
                        message="cited source is not in the registry: %s"
                        % str(basis.get("standard") or ""),
                        remedy=DANGLING_REMEDY,
                    )
                )
            if row is None:
                findings.append(
                    gate_report.Finding(
                        rule=RULE_BASIS_RECORD_MISSING,
                        path=where,
                        line=0,
                        message="basis without a verification record (%s #%d)" % key,
                        remedy=RECORD_MISSING_REMEDY,
                    )
                )
                continue
            method = str(row.get("method") or "")
            if method not in KNOWN_METHODS:
                findings.append(
                    gate_report.Finding(
                        rule=RULE_BASIS_RECORD_MISSING,
                        path=where,
                        line=0,
                        message="unknown verification method %r" % method,
                        remedy=RECORD_MISSING_REMEDY,
                    )
                )
            if row.get("quote") != sha256_text(str(basis.get("quote") or "")):
                findings.append(
                    gate_report.Finding(
                        rule=RULE_BASIS_QUOTE_DRIFT,
                        path=where,
                        line=0,
                        message="recorded citation digest differs from the current quote",
                        remedy=QUOTE_DRIFT_REMEDY,
                    )
                )
            source = row.get("source")
            if source is not None:
                entry = editions.get(str(source))
                if entry is None or entry.get("sha256") != row.get("original"):
                    findings.append(
                        gate_report.Finding(
                            rule=RULE_BASIS_EDITION_DRIFT,
                            path=where,
                            line=0,
                            message="recorded original does not match the registered edition",
                            remedy=EDITION_DRIFT_REMEDY,
                        )
                    )
            if str(basis.get("citation") or "") == "primary" and method not in MACHINE_METHODS:
                covered = (
                    method == RENDER_METHOD
                    and str(row.get("source") or "") in covers
                    and (short_rule(rule_id), idx) in covers[str(row["source"])]
                )
                if not covered:
                    findings.append(
                        gate_report.Finding(
                            rule=RULE_BASIS_NOT_VERIFIED,
                            path=where,
                            line=0,
                            message="primary citation recorded as %r without machine or ledger verification"
                            % method,
                            remedy=NOT_VERIFIED_REMEDY,
                        )
                    )
    return findings


def stale_record_rows(
    rules: dict[str, tuple[str, list[dict[str, Any]]]], record: dict[str, Any]
) -> list[tuple[str, int]]:
    """陈旧记录行：记录在册而仓内规则缺席的（规则号，序号）——未落盘批次的
    既有核验与不迁规则（按已定立场弃迁的那几条）的核验历史，计数报告，
    不判罚；规则落盘后同键记录自动转为受检。"""
    seen: set[tuple[str, int]] = set()
    for rule_id, (_path, bases) in rules.items():
        for idx in range(len(bases)):
            seen.add((rule_id, idx))
    out: list[tuple[str, int]] = []
    for row in record.get("basis") or []:
        key = (str(row.get("rule") or ""), int(row.get("basis", -1)))
        if key not in seen:
            out.append(key)
    return sorted(set(out))


def check_record_shape(
    record: dict[str, Any], registry: dict[str, Any]
) -> list[gate_report.Finding]:
    """无规则侧的记录完整性复核：方式取值、原件指纹对表、渲染台账覆盖。"""
    findings: list[gate_report.Finding] = []
    editions = edition_rows(registry)
    covers = ledger_covers(registry)
    for row in record.get("basis") or []:
        where = "verification.toml (%s #%s)" % (row.get("rule"), row.get("basis"))
        method = str(row.get("method") or "")
        if method not in KNOWN_METHODS:
            findings.append(
                gate_report.Finding(
                    rule=RULE_BASIS_RECORD_MISSING,
                    path=where,
                    line=0,
                    message="unknown verification method %r" % method,
                    remedy=RECORD_MISSING_REMEDY,
                )
            )
            continue
        source = row.get("source")
        needs_original = method in MACHINE_METHODS or method == RENDER_METHOD
        if needs_original:
            entry = editions.get(str(source))
            if entry is None or entry.get("sha256") != row.get("original"):
                findings.append(
                    gate_report.Finding(
                        rule=RULE_BASIS_EDITION_DRIFT,
                        path=where,
                        line=0,
                        message="recorded original does not match the registered edition",
                        remedy=EDITION_DRIFT_REMEDY,
                    )
                )
            if method == RENDER_METHOD:
                key = str(source)
                ident = (short_rule(str(row.get("rule") or "")), int(row.get("basis", -1)))
                if key not in covers or ident not in covers[key]:
                    findings.append(
                        gate_report.Finding(
                            rule=RULE_BASIS_NOT_VERIFIED,
                            path=where,
                            line=0,
                            message="render-verified row is not covered by the registry ledger",
                            remedy=NOT_VERIFIED_REMEDY,
                        )
                    )
        elif source is not None:
            findings.append(
                gate_report.Finding(
                    rule=RULE_BASIS_RECORD_MISSING,
                    path=where,
                    line=0,
                    message="unverified row must not carry an original reference",
                    remedy=RECORD_MISSING_REMEDY,
                )
            )
    return findings


def run_full(standards_dir: str, workspace: str, rules_dir: str) -> int:
    """迁移期全量核验：规范工作区的核验脚本对着原件跑出记录并写回登记目录
    （仓内规则目录随行传给导出脚本，新立规则按同文同源派生记录行），随后做
    无规则侧的完整性复核；工作区与导出脚本缺席按无法完成判定退出。"""
    converter = os.path.join(workspace, CONVERTER_REL)
    registry_path = os.path.join(standards_dir, "registry.toml")
    record_path = os.path.join(standards_dir, "verification.toml")
    if not os.path.isfile(converter):
        gate_report.fail(
            gate_report.infra_failure(
                "verification exporter not found in the plumb workspace: %s" % CONVERTER_REL
            )
        )
        print("    help: %s" % WORKSPACE_REMEDY, file=sys.stderr)
        return gate_report.EXIT_INFRA
    if not os.path.isfile(registry_path):
        gate_report.fail(
            gate_report.infra_failure("standards registry not found: %s" % registry_path)
        )
        return gate_report.EXIT_INFRA
    proc = subprocess.run(
        [
            sys.executable,
            converter,
            "--output",
            record_path,
            "--registry",
            registry_path,
            "--rules",
            rules_dir,
        ]
    )
    if proc.returncode != 0:
        return proc.returncode
    registry = load_toml(registry_path)
    record = load_toml(record_path)
    findings = check_record_shape(record, registry)
    for finding in findings:
        gate_report.fail(finding)
    counts: dict[str, int] = {}
    for row in record.get("basis") or []:
        counts[str(row.get("method") or "?")] = counts.get(str(row.get("method") or "?"), 0) + 1
    print(
        "verification record: %d rows (%s)"
        % (len(record.get("basis") or []), ", ".join("%s %d" % kv for kv in sorted(counts.items())))
    )
    if findings:
        gate_report.finish(findings)
        return gate_report.EXIT_VIOLATION
    return gate_report.EXIT_PASS


def main(loader: Any = None) -> int:
    parser = argparse.ArgumentParser(add_help=True)
    parser.add_argument("--full", action="store_true", help="跑迁移期全量核验并写回核验记录")
    parser.add_argument("--rules", default=DEFAULT_RULES_DIR, help="规则目录（仓内规则落盘后生效）")
    parser.add_argument(
        "--standards", default=DEFAULT_STANDARDS_DIR, help="登记表与核验记录所在目录"
    )
    parser.add_argument(
        "--plumb-workspace", default=os.environ.get("PLUMB_WORKSPACE", ""), help="规范工作区路径"
    )
    args = parser.parse_args()

    if args.full:
        return run_full(args.standards, args.plumb_workspace, args.rules)
    standards_dir = args.standards
    registry_path = os.path.join(standards_dir, "registry.toml")
    record_path = os.path.join(standards_dir, "verification.toml")
    for path in (registry_path, record_path):
        if not os.path.isfile(path):
            gate_report.fail(gate_report.infra_failure("standards data not found: %s" % path))
            return gate_report.EXIT_INFRA
    try:
        rules = load_rules(args.rules, loader)
        registry = load_toml(registry_path, loader)
        record = load_toml(record_path, loader)
    except (OSError, ValueError, tomllib.TOMLDecodeError) as exc:
        gate_report.fail(
            gate_report.infra_failure(
                "basis check data unreadable (%s): rules, registry and record"
                " must parse for the record check to judge" % exc
            )
        )
        return gate_report.EXIT_INFRA
    findings = check(rules, registry, record)
    for finding in findings:
        gate_report.fail(finding)
    if findings:
        gate_report.finish(findings)
        return gate_report.EXIT_VIOLATION
    entries = sum(len(bases) for _path, bases in rules.values())
    stale = stale_record_rows(rules, record)
    stale_note = (
        ", %d record rows for rules not on disk yet (counted, not judged)" % len(stale)
        if stale
        else ""
    )
    print(
        "basis record check: %d rules, %d basis entries, all conditions hold%s"
        % (len(rules), entries, stale_note)
    )
    return gate_report.EXIT_PASS


if __name__ == "__main__":
    sys.exit(main())
