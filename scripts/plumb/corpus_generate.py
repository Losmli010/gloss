#!/usr/bin/env python3
"""语料生成器：两种通用手法把规则自带正例种进洁净宿主句——嵌入（整条正例
放句前、接句后或嵌句中）与嫁接（正例的改前改后做局部差分，得到错误形到
合规形的片段对，到宿主里找合规形、换成错误形），随后对引擎逐条复验。本
脚本不含任何规则知识：字符级判定归引擎，本侧只做文本搬运与复验筛选。每
条候选在引擎下过四问——命中只来自本条规则、至少一条落在种植跨度内、期望
文本零诊断（不动点）、同批重发逐位一致（确定性）；过不了的候选丢弃并按
缘由归类，碰撞拒收（本规则命中在场、期望文本只余外来诊断）逐规则计数进
覆盖清单，供覆盖门的碰撞豁免归因（设计 6.6：这类规则靠自带用例）。反例
同样嵌进宿主句，整条必须零诊断，成为生成侧的对抗样本。机械改写样例集是
同一次运行的副产品：在册、可自动修复且未被建议点名的规则取一对改前改后，
引擎命中还须非建议命中。生成是确定性的：种子固定、遍历次序固定、同一输入
同一产物。语料成品落在被忽略的构建目录，不进版本库。退出码：零为跑完（收
不满的规则交覆盖门判罚），二为用法错。"""

from __future__ import annotations

import argparse
import json
import os
import random
import sys
from itertools import zip_longest
from typing import Any

import engine_client
import pack_sources

REPO_ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
DEFAULT_HOSTS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "host_sentences.toml")
DEFAULT_OUT = os.path.join(REPO_ROOT, "target", "plumb", "corpus")

EXIT_OK = 0
EXIT_USAGE = 2

DEFAULT_PER_RULE = 40
DEFAULT_ATTEMPTS = 240
DEFAULT_SEED = 20261214
MAX_GRAFT_FRAGMENTS = 4
RESYNC_WINDOW = 4
INJECTED_FILE = "injected.jsonl"
COVERAGE_FILE = "coverage.json"
ADVERSARIAL_FILE = "adversarial.jsonl"
REWRITE_FILE = "rewrite_samples.jsonl"
EMBED_POSITIONS = ("prepend", "middle", "append")


def diff_fragments(before: str, after: str) -> list[tuple[int, int, str]]:
    """改前到改后的局部差分：产出（起点、终点、合规形）片段清单。逐位扫描，
    错位点向后小窗找再同步点；窗口内没有同步点就把两侧剩余各整段收进一个
    片段收尾。片段数超上限的差分交调用方丢弃——那种差异不是局部替换。"""
    fragments: list[tuple[int, int, str]] = []
    i, j = 0, 0
    while i < len(before) and j < len(after):
        if before[i] == after[j]:
            i, j = i + 1, j + 1
            continue
        sync: tuple[int, int] | None = None
        for step in range(1, RESYNC_WINDOW + 1):
            for a in range(step + 1):
                b = step - a
                if a == 0 and b == 0:
                    continue
                if i + a < len(before) and j + b < len(after) and before[i + a] == after[j + b]:
                    sync = (a, b)
                    break
            if sync is not None:
                break
        if sync is None:
            fragments.append((i, len(before), after[j:]))
            return fragments
        a, b = sync
        fragments.append((i, i + a, after[j : j + b]))
        i, j = i + a, j + b
    if i < len(before):
        fragments.append((i, len(before), ""))
    elif j < len(after):
        fragments.append((i, i, after[j:]))
    return fragments


def embed_candidate(host: str, wrong: str, position: str) -> tuple[str, int, int] | None:
    """嵌入：整条错误形放进宿主——句前、句后，或嵌句中（首个句内标点之
    后），返回文本与种植跨度；句中位置找不到句内标点时放弃。"""
    if position == "prepend":
        return wrong + host, 0, len(wrong)
    if position == "append":
        return host + wrong, len(host), len(host) + len(wrong)
    for index, char in enumerate(host):
        if char in "，、；：":
            point = index + 1
            return host[:point] + wrong + host[point:], point, point + len(wrong)
    return None


def expected_text(text: str, span: tuple[int, int], replacement: str) -> str:
    """期望文本：把种植跨度换回合规形。"""
    start, end = span
    return text[:start] + replacement + text[end:]


def _candidate(
    rule_id: str,
    kind: str,
    target: str,
    profile_id: str,
    text: str,
    expect_text: str,
    plant: tuple[int, int],
) -> dict[str, Any]:
    """候选样条目的统一形态：身份、种类、文本、期望文本与种植跨度。"""
    return {
        "rule": rule_id,
        "kind": kind,
        "target": target,
        "profile": profile_id,
        "text": text,
        "expect_text": expect_text,
        "plant_start": plant[0],
        "plant_end": plant[1],
    }


def build_candidates(
    rule: dict[str, Any],
    hosts: list[str],
    target: str,
    profile_id: str,
    attempts: int,
    rng: random.Random,
) -> tuple[list[dict[str, Any]], list[dict[str, Any]]]:
    """一条规则的候选清单：每条用例一条候选流——正例流先嫁接（全宿主扫描，
    宿主排列次序不再决定嫁接有无代表）后嵌入（逐尝试轮转宿主、三处位置都
    采样），反例流逐尝试轮转宿主与嵌入位置；随后各流轮转并流，截断取头时
    每条用例都有代表。次序全程确定。"""
    case_streams: list[list[dict[str, Any]]] = []
    adverse_streams: list[list[dict[str, Any]]] = []
    rotations = rng.sample(range(len(hosts)), len(hosts))
    for case_index, case in enumerate(rule["cases"]):
        shift = rotations[case_index % len(rotations)]
        stream: list[dict[str, Any]] = []
        if case["expect"] is None:
            for attempt in range(attempts):
                host = hosts[(shift + attempt) % len(hosts)]
                position = EMBED_POSITIONS[(attempt + case_index) % len(EMBED_POSITIONS)]
                built = embed_candidate(host, case["input"], position)
                if built is not None:
                    text, start, end = built
                    stream.append(
                        _candidate(
                            rule["id"], "adverse", target, profile_id, text, text, (start, end)
                        )
                    )
            adverse_streams.append(stream)
            continue
        fragments = diff_fragments(case["input"], case["expect"])
        if 0 < len(fragments) <= MAX_GRAFT_FRAGMENTS:
            wrongs = [case["input"][start:end] for start, end, _compliant in fragments]
            for host in hosts:
                built = graft_candidate_with(host, fragments, wrongs)
                if built is not None:
                    text, spans = built
                    stream.append(
                        _candidate(
                            rule["id"],
                            "graft",
                            target,
                            profile_id,
                            text,
                            host,
                            (spans[0][0], spans[-1][1]),
                        )
                    )
        for attempt in range(attempts):
            host = hosts[(shift + attempt) % len(hosts)]
            for position in EMBED_POSITIONS:
                built = embed_candidate(host, case["input"], position)
                if built is None:
                    continue
                text, start, end = built
                stream.append(
                    _candidate(
                        rule["id"],
                        "embed",
                        target,
                        profile_id,
                        text,
                        expected_text(text, (start, end), case["expect"]),
                        (start, end),
                    )
                )
        case_streams.append(stream)
    return _interleave(case_streams), _interleave(adverse_streams)


def _interleave(streams: list[list[dict[str, Any]]]) -> list[dict[str, Any]]:
    """各用例的候选流轮转并流：逐一轮取各流头部，截断取头时每条用例都有代
    表；流按给定次序消费，并流结果确定。"""
    merged: list[dict[str, Any]] = []
    for group in zip_longest(*streams):
        merged.extend(item for item in group if item is not None)
    return merged


def graft_candidate_with(
    host: str, fragments: list[tuple[int, int, str]], wrongs: list[str]
) -> tuple[str, list[tuple[int, int]]] | None:
    """嫁接：宿主里逐片段找合规形、换错误形，返回文本与种植跨度清单。合规
    形为空或缺席的片段使整条放弃。"""
    rebuilt = host
    spans: list[tuple[int, int]] = []
    offset = 0
    for (_start, _end, compliant), wrong in zip(fragments, wrongs):
        if not compliant:
            return None
        found = rebuilt.find(compliant, offset)
        if found < 0:
            return None
        rebuilt = rebuilt[:found] + wrong + rebuilt[found + len(compliant) :]
        spans.append((found, found + len(wrong)))
        offset = found + len(wrong)
    return rebuilt, spans


def verify_sample(
    sample: dict[str, Any],
    findings: list[dict],
    findings_again: list[dict],
    expect_findings: list[dict],
) -> bool:
    """候选复验判定：两次审计逐位一致（确定性）；反例整条零诊断；正例命中
    只来自本规则、至少一条与种植跨度相交、期望文本零诊断（不动点）。"""
    if findings != findings_again:
        return False
    if sample["kind"] == "adverse":
        return not findings
    if not findings or expect_findings:
        return False
    rule_id = sample["rule"]
    if any(finding["rule"] != rule_id for finding in findings):
        return False
    span_start, span_end = sample["plant_start"], sample["plant_end"]
    return any(
        start < span_end and span_start < end
        for start, end in ((finding["start"], finding["end"]) for finding in findings)
    )


def rejection_reason(
    sample: dict[str, Any],
    findings: list[dict],
    findings_again: list[dict],
    expect_findings: list[dict],
) -> str:
    """拒收缘由归类（只对未过验候选调用）：碰撞拒收即设计 6.6 预见的“正
    例嵌进宿主后连带别的规则一起产出”——本规则命中在场且与种植跨度相交，
    而别的规则也一起产出：期望文本只余外来诊断（修正落地后仍剩邻规则的
    账），或期望文本已是全规则不动点而正文层面邻规则连带产出（只挡在登记
    纯净这一问上）。其余缘由依次为本规则命中缺席或不相交、期望文本仍带本
    规则诊断、重发不一致、反例带发现。"""
    if findings != findings_again:
        return "unstable"
    if sample["kind"] == "adverse":
        return "adverse_dirty"
    span_start, span_end = sample["plant_start"], sample["plant_end"]
    own_intersecting = any(
        finding["rule"] == sample["rule"]
        and finding["start"] < span_end
        and span_start < finding["end"]
        for finding in findings
    )
    if not own_intersecting:
        return "no_own_hit"
    if expect_findings:
        if any(finding["rule"] == sample["rule"] for finding in expect_findings):
            return "own_unresolved"
        return "cross_rule"
    if any(finding["rule"] != sample["rule"] for finding in findings):
        return "cross_rule"
    return "unqualified"


def collect_verified(
    bin_path: str, profile_id: str, candidates: list[dict[str, Any]]
) -> tuple[list[tuple[dict[str, Any], list[dict]]], list[tuple[dict[str, Any], str]]]:
    """候选复验：全部候选一次成批送引擎——正文重发一次锁确定性，期望文本
    随批审计核不动点；通过者按候选次序以（样本、命中清单）对返回，命中随
    行供样例集资格核对；未过验者以（样本、拒收缘由）对随行返回，供覆盖门
    的碰撞豁免归因。"""
    rows: list[dict[str, Any]] = []
    for index, sample in enumerate(candidates):
        rows.append({"id": "s%d" % index, "text": sample["text"], "target": sample["target"]})
    for index, sample in enumerate(candidates):
        rows.append({"id": "r%d" % index, "text": sample["text"], "target": sample["target"]})
    for index, sample in enumerate(candidates):
        rows.append(
            {"id": "e%d" % index, "text": sample["expect_text"], "target": sample["target"]}
        )
    answer = engine_client.audit(bin_path, profile_id, rows)
    kept = []
    rejected = []
    for index, sample in enumerate(candidates):
        findings = answer["s%d" % index]
        findings_again = answer["r%d" % index]
        expect_findings = answer["e%d" % index]
        if verify_sample(sample, findings, findings_again, expect_findings):
            kept.append((sample, findings))
        else:
            rejected.append(
                (sample, rejection_reason(sample, findings, findings_again, expect_findings))
            )
    return kept, rejected


def _dedupe(candidates: list[dict[str, Any]], seen: set[str]) -> list[dict[str, Any]]:
    """候选去重：规则加种类加正文为键，键入库由调用方持有以跨用例去重。"""
    out = []
    for sample in candidates:
        key = sample["rule"] + "\x1f" + sample["kind"] + "\x1f" + sample["text"]
        if key in seen:
            continue
        seen.add(key)
        out.append(sample)
    return out


def run(args: argparse.Namespace) -> int:
    rules = pack_sources.load_rules(args.repo_root)
    profiles = pack_sources.load_profiles(args.repo_root, rules)
    hosts = pack_sources.load_hosts(args.hosts)
    if args.profile:
        chosen = [p for p in profiles if p["id"] == args.profile]
        if not chosen:
            print("profile not in pack: %s" % args.profile, file=sys.stderr)
            return EXIT_USAGE
    else:
        chosen = profiles
    bin_path = engine_client.resolve_bin(args.bin, repo_root=args.repo_root)
    rng = random.Random(args.seed)
    injected_out: list[dict[str, Any]] = []
    adverse_out: list[dict[str, Any]] = []
    coverage: dict[str, dict[str, Any]] = {}
    rewrite: list[dict[str, Any]] = []
    for profile in chosen:
        target = profile["target"]
        pool = hosts.get(target, [])
        if not pool:
            print(
                "host pool has no sentences for target %s; profile %s skipped"
                % (target, profile["id"]),
                file=sys.stderr,
            )
            continue
        face_ids = set(profile["enabled"]) | set(profile["advised"])
        in_face = [rule for rule in rules if rule["id"] in face_ids]
        seen: set[str] = set()
        for rule in in_face:
            candidates_injected, candidates_adverse = build_candidates(
                rule, pool, target, profile["id"], args.attempts, rng
            )
            candidates_injected = _dedupe(candidates_injected, seen)[: args.attempts]
            candidates_adverse = _dedupe(candidates_adverse, seen)[: args.attempts]
            kept, rejected = collect_verified(
                bin_path, profile["id"], candidates_injected + candidates_adverse
            )
            injected_kept = [(s, f) for s, f in kept if s["kind"] != "adverse"]
            adverse_kept = [(s, f) for s, f in kept if s["kind"] == "adverse"]
            rejected_injected = [r for s, r in rejected if s["kind"] != "adverse"]
            injected_selected = injected_kept[: args.per_rule]
            adverse_selected = adverse_kept[: args.per_rule]
            injected_out.extend(dict(s) for s, _f in injected_selected)
            adverse_out.extend(dict(s) for s, _f in adverse_selected)
            reasons: dict[str, int] = {}
            for reason in rejected_injected:
                reasons[reason] = reasons.get(reason, 0) + 1
            coverage.setdefault(profile["id"], {})[rule["id"]] = {
                "positive_cases": sum(1 for c in rule["cases"] if c["expect"] is not None),
                "negative_cases": sum(1 for c in rule["cases"] if c["expect"] is None),
                "collected": len(injected_selected),
                "adverse_collected": len(adverse_selected),
                "rejected_cross_rule": reasons.get("cross_rule", 0),
                "rejected_other": sum(
                    count for name, count in reasons.items() if name != "cross_rule"
                ),
                "rejected_reasons": reasons,
            }
            if (
                rule["auto_fixable"]
                and rule["status"] == "active"
                and rule["id"] not in set(profile["advised"])
                and injected_selected
            ):
                # 样例集资格：在册且非建议点名的规则取一对改前改后；引擎侧
                # 命中还须非建议命中——试用与只报规则引擎一律只报
                eligible = [
                    (s, f)
                    for s, f in injected_kept
                    if any(
                        finding["rule"] == s["rule"] and not finding.get("advisory", True)
                        for finding in f
                    )
                ]
                if not eligible:
                    continue
                first = next(
                    (pair for pair in eligible if pair[0]["kind"] == "graft"),
                    eligible[0],
                )
                rewrite.append(
                    {
                        "rule": rule["id"],
                        "profile": profile["id"],
                        "target": target,
                        "before": first[0]["text"],
                        "after": first[0]["expect_text"],
                    }
                )
    os.makedirs(args.out, exist_ok=True)
    _write_jsonl(os.path.join(args.out, INJECTED_FILE), injected_out)
    _write_jsonl(os.path.join(args.out, ADVERSARIAL_FILE), adverse_out)
    _write_jsonl(os.path.join(args.out, REWRITE_FILE), rewrite)
    with open(os.path.join(args.out, COVERAGE_FILE), "w", encoding="utf-8") as handle:
        json.dump(coverage, handle, ensure_ascii=False, indent=2, sort_keys=True)
        handle.write("\n")
    print(
        "generated %d injected, %d adverse, %d rewrite pairs -> %s"
        % (len(injected_out), len(adverse_out), len(rewrite), args.out)
    )
    return EXIT_OK


def _write_jsonl(path: str, rows: list[dict[str, Any]]) -> None:
    with open(path, "w", encoding="utf-8") as handle:
        for row in rows:
            handle.write(json.dumps(row, ensure_ascii=False, sort_keys=True) + "\n")


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="generate the plumb corpus from rule cases")
    parser.add_argument("--repo-root", default=REPO_ROOT, help="仓库根（规范包所在）")
    parser.add_argument("--hosts", default=DEFAULT_HOSTS, help="宿主句池数据文件")
    parser.add_argument(
        "--profile",
        default="",
        help="档案号；缺省取包内全部档案，宿主句池缺席的档案由逐档案循环跳过",
    )
    parser.add_argument("--out", default=DEFAULT_OUT, help="语料成品目录（被忽略的构建目录）")
    parser.add_argument("--bin", default="", help="规范引擎二进制路径；缺省按序定位")
    parser.add_argument(
        "--per-rule", type=int, default=DEFAULT_PER_RULE, help="每条规则的注入目标数"
    )
    parser.add_argument("--attempts", type=int, default=DEFAULT_ATTEMPTS, help="每条规则的尝试上限")
    parser.add_argument("--seed", type=int, default=DEFAULT_SEED, help="确定性随机种子")
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    return run(parse_args(argv))


if __name__ == "__main__":
    sys.exit(main())
