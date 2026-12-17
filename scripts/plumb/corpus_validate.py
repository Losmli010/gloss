#!/usr/bin/env python3
"""语料校验器：现生成语料过三道门，任何一道不过语料即不可用。覆盖门——
启用面内每条带正例的规则都要收满门槛数，收不满即红，除非碰撞豁免成立：
生成器记录的碰撞拒收数（本规则命中在场且正确，而别的规则连带产出——期望
文本只余外来诊断，或期望已是全规则不动点而正文层面连带产出）达到门槛且
无非碰撞缘由拒收混入时豁免并留痕（设计 6.6：这类规则靠自带用例，不指望
生成器）；一条也收不到的规则按设计豁免，豁免清单照实报出。纯净门——宿主
句池逐句对引擎核对零诊断（零诊断即零改动：改动都从发现派生），目标语言
没有档案的池报跳过不判罚。自洽门——原自检脚本的三条全语料断言在此并轨：
终止（引擎对每条样本都有应答，缺行即断）、幂等（期望文本零诊断，是引擎
的不动点）、无副作用（同批重发逐位一致）；另核登记一致——注入样本的命
中只来自登记的规则且落在种植跨度内，对抗样本整条零诊断。机械改写样例集
随批核对：改前命中登记规则且非建议命中，改后零诊断且与改前不同。判例正
文不进错误消息与判罚输出，输出只带身份与规则号。退出码：零为三道门全
绿，一为门红，二为用法错，三为无法完成判定（语料缺席或引擎缺席）。"""

from __future__ import annotations

import argparse
import json
import os
import sys
from typing import Any

import engine_client
import pack_sources
from corpus_generate import (
    ADVERSARIAL_FILE,
    COVERAGE_FILE,
    DEFAULT_HOSTS,
    DEFAULT_OUT,
    DEFAULT_PER_RULE,
    INJECTED_FILE,
    REWRITE_FILE,
)

REPO_ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))

EXIT_OK = 0
EXIT_GATES_RED = 1
EXIT_USAGE = 2
EXIT_UNABLE = 3
DETAIL_CAP = 20


def _load_jsonl(path: str, fields: tuple[str, ...]) -> list[dict[str, Any]]:
    """语料行装载：文件缺席与行解不开按无法完成判定处置；必需字段在装载期
    核对，残缺行点名身份报错。行身份由文件名加行号承载，唯一性在此把守。"""
    if not os.path.isfile(path):
        raise engine_client.EngineError("corpus file missing: %s" % path)
    out: list[dict[str, Any]] = []
    seen: set[str] = set()
    with open(path, encoding="utf-8") as handle:
        for number, line in enumerate(handle, start=1):
            if not line.strip():
                continue
            try:
                row = json.loads(line)
            except ValueError as exc:
                raise engine_client.EngineError(
                    "corpus line %d unparsable in %s (%s)" % (number, path, exc)
                ) from None
            if not isinstance(row, dict):
                raise engine_client.EngineError(
                    "corpus line %d in %s is not an object" % (number, path)
                )
            for field in fields:
                if not isinstance(row.get(field), str):
                    raise engine_client.EngineError(
                        "corpus line %d in %s misses field %s" % (number, path, field)
                    )
            row_id = "%s:%d" % (os.path.basename(path), number)
            if row_id in seen:
                raise engine_client.EngineError("duplicate corpus line id: %s" % row_id)
            seen.add(row_id)
            row["id"] = row_id
            out.append(row)
    return out


def _load_samples(path: str) -> list[dict[str, Any]]:
    """样本行装载：语料行字段之外再核种植跨度在文本范围内。"""
    rows = _load_jsonl(path, ("rule", "kind", "target", "profile", "text", "expect_text"))
    for row in rows:
        start, end = row.get("plant_start", 0), row.get("plant_end", 0)
        if not isinstance(start, int) or not isinstance(end, int):
            raise engine_client.EngineError(
                "%s carries non-integer plant spans (%s)" % (row["id"], path)
            )
        if not (0 <= start <= end <= len(row["text"])):
            raise engine_client.EngineError(
                "%s carries an out-of-range plant span (%s)" % (row["id"], path)
            )
    return rows


def _load_coverage(path: str) -> dict[str, dict[str, Any]]:
    """覆盖清单装载：生成器随批写出的逐档案逐规则计数，缺文件按空处置——
    碰撞豁免随之不可用，覆盖门回落到收零豁免与收不满即红的严格口径。"""
    if not os.path.isfile(path):
        return {}
    with open(path, encoding="utf-8") as handle:
        blob = json.load(handle)
    if not isinstance(blob, dict):
        raise engine_client.EngineError("coverage manifest is not an object: %s" % path)
    return blob


def _in_face_rules(rules: list[dict[str, Any]], profile: dict[str, Any]) -> list[dict[str, Any]]:
    """档案启用面内的规则：启用与建议两清单的并集。"""
    face_ids = set(profile["enabled"]) | set(profile["advised"])
    return [rule for rule in rules if rule["id"] in face_ids]


def gate_coverage(
    rules: list[dict[str, Any]],
    profile: dict[str, Any],
    samples: list[dict[str, Any]],
    threshold: int,
    coverage: dict[str, dict[str, Any]],
) -> tuple[bool, list[str]]:
    """覆盖门：一个档案的启用面内带正例的规则逐条对注入样本计数。收满门槛
    算过；收了但不满即红，除非碰撞豁免成立——生成器逐候选记录的碰撞拒收数
    （本规则命中在场且正确，而别的规则连带产出：期望文本只余外来诊断，或
    期望已是全规则不动点而正文层面连带产出；设计 6.6 预见的“正例嵌进宿主
    后连带别的规则一起产出，这类规则靠自带用例”）达到门槛，且无非碰撞缘
    由的拒收混入，此时豁免并逐条留痕；一条没收到的规则豁免并留痕（靠自带
    用例）。整体兜底：面内确有带正例的规则而零达标即红——生成或匹配整体
    失效不得靠豁免蒙混。豁免是每次重算的动态判定，规则哪天收满了豁免自动
    消失。"""
    ok = True
    lines: list[str] = []
    counts: dict[str, int] = {}
    for sample in samples:
        if sample["profile"] != profile["id"] or sample["kind"] == "adverse":
            continue
        counts[sample["rule"]] = counts.get(sample["rule"], 0) + 1
    in_face = _in_face_rules(rules, profile)
    exempt: list[str] = []
    collided: list[str] = []
    covered = 0
    for rule in in_face:
        if not any(case["expect"] is not None for case in rule["cases"]):
            continue
        collected = counts.get(rule["id"], 0)
        if collected >= threshold:
            covered += 1
            continue
        entry = coverage.get(profile["id"], {}).get(rule["id"], {})
        blocked = entry.get("rejected_cross_rule", 0)
        other = entry.get("rejected_other", 0)
        if collected == 0:
            exempt.append(rule["id"])
        elif blocked >= threshold and other == 0:
            collided.append(
                "%s (collected %d, cross-rule blocked %d)" % (rule["id"], collected, blocked)
            )
        else:
            ok = False
            lines.append(
                "coverage: rule %s collected %d samples, threshold %d, "
                "cross-rule blocked %d, other rejections %d"
                % (rule["id"], collected, threshold, blocked, other)
            )
    universe = sum(1 for rule in in_face if any(c["expect"] is not None for c in rule["cases"]))
    lines.append(
        "coverage: profile %s carries %d rules with positive cases; %d at threshold, "
        "%d exempt, %d exempt by cross-rule collisions"
        % (profile["id"], universe, covered, len(exempt), len(collided))
    )
    for entry in collided:
        lines.append("coverage: collision exempt rule %s" % entry)
    if universe and covered == 0:
        ok = False
        lines.append("coverage: no rule reached the threshold; generation is broken wholesale")
    if exempt:
        lines.append("coverage: exempt rules rely on their own cases: %s" % ", ".join(exempt))
    return ok, lines


def _sample_consistent(sample: dict[str, Any], findings: list[dict]) -> str | None:
    """登记一致的逐条判定：反例零诊断；正例命中只来自登记规则且至少一条
    与种植跨度相交。不一致返回点名身份的判罚行，一致返回空。"""
    if sample["kind"] == "adverse":
        if findings:
            return "%s: adverse sample carries %d findings" % (sample["id"], len(findings))
        return None
    if not findings:
        return "%s: inject sample carries no finding" % sample["id"]
    if any(finding["rule"] != sample["rule"] for finding in findings):
        return "%s: findings reach beyond the registered rule" % sample["id"]
    start, end = sample["plant_start"], sample["plant_end"]
    if not any(finding["start"] < end and start < finding["end"] for finding in findings):
        return "%s: no finding intersects the planted span" % sample["id"]
    return None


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
    injected = _load_samples(os.path.join(args.corpus, INJECTED_FILE))
    adversarial = _load_samples(os.path.join(args.corpus, ADVERSARIAL_FILE))
    rewrite = _load_jsonl(
        os.path.join(args.corpus, REWRITE_FILE), ("rule", "profile", "before", "after")
    )
    coverage = _load_coverage(os.path.join(args.corpus, COVERAGE_FILE))
    bin_path = engine_client.resolve_bin(args.bin, repo_root=args.repo_root)
    gates_red = False
    unable = False
    for profile in chosen:
        samples = [s for s in injected + adversarial if s["profile"] == profile["id"]]
        coverage_ok, coverage_lines = gate_coverage(
            rules, profile, samples, args.threshold, coverage
        )
        for line in coverage_lines:
            print(line)
        if not coverage_ok:
            gates_red = True
        pool = hosts.get(profile["target"], [])
        if not pool and any(s["profile"] == profile["id"] for s in samples):
            print(
                "purity: host pool has no sentences for target %s; cannot judge" % profile["target"]
            )
            unable = True
            continue
        rows: list[dict[str, Any]] = []
        for index, sample in enumerate(samples):
            rows.append({"id": "s%d" % index, "text": sample["text"], "target": sample["target"]})
        for index, sample in enumerate(samples):
            rows.append({"id": "r%d" % index, "text": sample["text"], "target": sample["target"]})
        for index, sample in enumerate(samples):
            rows.append(
                {"id": "e%d" % index, "text": sample["expect_text"], "target": sample["target"]}
            )
        for index, sentence in enumerate(pool):
            rows.append({"id": "h%d" % index, "text": sentence, "target": profile["target"]})
        try:
            answer = engine_client.audit(bin_path, profile["id"], rows)
        except engine_client.EngineError as exc:
            print("self-consistency: engine audit failed: %s" % exc)
            return EXIT_UNABLE
        # 终止（引擎逐条应答由客户端保证）、无副作用（重发逐位一致）、登记一致
        for index, sample in enumerate(samples):
            findings_first = answer["s%d" % index]
            if findings_first != answer["r%d" % index]:
                gates_red = True
                print("%s: re-audit diverges (side effect)" % sample["id"])
                continue
            verdict = _sample_consistent(sample, findings_first)
            if verdict is not None:
                gates_red = True
                print(verdict)
        # 幂等：期望文本是引擎的不动点（零诊断；改动都从发现派生）
        nonfixed = 0
        for index, sample in enumerate(samples):
            if answer["e%d" % index]:
                nonfixed += 1
                if nonfixed <= DETAIL_CAP:
                    print(
                        "%s: expected text still carries findings (not idempotent)" % sample["id"]
                    )
        if nonfixed > DETAIL_CAP:
            print("self-consistency: %d samples are not idempotent in total" % nonfixed)
        if nonfixed:
            gates_red = True
        # 纯净：宿主句池逐句零诊断
        dirty = [("h%d" % index, answer["h%d" % index]) for index in range(len(pool))]
        dirty = [(row_id, findings) for row_id, findings in dirty if findings]
        if dirty:
            gates_red = True
            for row_id, findings in dirty[:DETAIL_CAP]:
                rules_hit = ", ".join(sorted({f["rule"] for f in findings}))
                print("purity: host %s carries findings from %s" % (row_id, rules_hit))
            if len(dirty) > DETAIL_CAP:
                print("purity: %d host sentences carry findings in total" % len(dirty))
        print(
            "self-consistency: %d samples checked (termination, idempotence, no side effects)"
            % len(samples)
        )
        if not pool:
            print("purity: no host sentences for target %s; skipped" % profile["target"])
        else:
            print("purity: %d host sentences clean under %s" % (len(pool), profile["id"]))
    # 机械改写样例集随批核对：改前命中登记规则且非建议命中，改后零诊断且与改前不同
    for profile in chosen:
        pairs = [p for p in rewrite if p.get("profile", profile["id"]) == profile["id"]]
        if not pairs:
            continue
        rows: list[dict[str, Any]] = []
        for index, pair in enumerate(pairs):
            rows.append({"id": "b%d" % index, "text": pair["before"], "target": profile["target"]})
            rows.append({"id": "a%d" % index, "text": pair["after"], "target": profile["target"]})
        try:
            answer = engine_client.audit(bin_path, profile["id"], rows)
        except engine_client.EngineError as exc:
            print("rewrite samples: engine audit failed: %s" % exc)
            return EXIT_UNABLE
        bad = 0
        for index, pair in enumerate(pairs):
            before, after = answer["b%d" % index], answer["a%d" % index]
            rule_hit = any(f["rule"] == pair["rule"] and not f["advisory"] for f in before)
            if not rule_hit or after or pair["before"] == pair["after"]:
                bad += 1
                if bad <= DETAIL_CAP:
                    print(
                        "rewrite: pair for %s fails the pair contract (registered rule hits: %s)"
                        % (pair["rule"], rule_hit)
                    )
        if bad:
            gates_red = True
        print("rewrite: %d pairs checked under %s" % (len(pairs), profile["id"]))
    # 无档案覆盖的宿主语言照实报跳过：纯净核对按档案走，没有档案就没有判据
    profiled_targets = {profile["target"] for profile in chosen}
    for language in sorted(hosts):
        if language not in profiled_targets:
            print("purity: no profile targets language %s; host pool skipped" % language)
    if unable:
        print("validate: unable to judge")
        return EXIT_UNABLE
    print("validate: all gates green" if not gates_red else "validate: gates red")
    return EXIT_OK if not gates_red else EXIT_GATES_RED


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="validate the generated plumb corpus")
    parser.add_argument("--repo-root", default=REPO_ROOT, help="仓库根（规范包所在）")
    parser.add_argument("--hosts", default=DEFAULT_HOSTS, help="宿主句池数据文件")
    parser.add_argument("--corpus", default=DEFAULT_OUT, help="语料成品目录")
    parser.add_argument(
        "--profile",
        default="",
        help="档案号；缺省取包内全部档案，宿主句池缺席的档案由逐档案循环跳过",
    )
    parser.add_argument("--bin", default="", help="规范引擎二进制路径；缺省按序定位")
    parser.add_argument(
        "--threshold", type=int, default=DEFAULT_PER_RULE, help="每条规则的覆盖门槛数"
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    try:
        return run(parse_args(argv))
    except (engine_client.EngineError, pack_sources.PackError) as exc:
        print("unable to judge: %s" % exc, file=sys.stderr)
        return EXIT_UNABLE


if __name__ == "__main__":
    sys.exit(main())
