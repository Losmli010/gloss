#!/usr/bin/env python3
"""规范包与宿主句池的装载：语料工具链侧的只读数据面，一规则一文件与一档
案一文件的仓库形态在此读成字典，宿主句池按语言读成句子清单。规则侧只取
语料需要的字段（号、目标语言、作用面、状态、可自动修复、自带用例），不
解释匹配与产出的内部形态——字符级判定一律归引擎。档案启用面的求法与装
载链同式：目标语言与作用面相交，停用点名先扣，试用规则要点名在场，其余
进启用面，建议点名的单列。文件缺席与字段残缺按类型化错误抛出，不静默跳
过。"""

from __future__ import annotations

import os
from typing import Any

import tomllib

RULES_SUBDIR = os.path.join("crates", "gloss-plumb", "pack", "rules")
PROFILES_SUBDIR = os.path.join("crates", "gloss-plumb", "pack", "profiles")


class PackError(RuntimeError):
    """规范包与宿主句池装载失败的统一出口：消息只带路径与字段。"""


def _load_toml(path: str) -> dict[str, Any]:
    try:
        with open(path, "rb") as handle:
            return tomllib.load(handle)
    except FileNotFoundError:
        raise PackError("data file missing: %s" % path) from None
    except tomllib.TOMLDecodeError as exc:
        raise PackError("data file unparsable: %s (%s)" % (path, exc)) from None


def _toml_files(root: str, sub: str) -> list[str]:
    directory = os.path.join(root, sub)
    if not os.path.isdir(directory):
        raise PackError("pack directory missing: %s" % directory)
    out = []
    for dirpath, dirnames, filenames in os.walk(directory):
        dirnames.sort()
        for name in sorted(filenames):
            if name.endswith(".toml"):
                out.append(os.path.join(dirpath, name))
    return out


def load_rules(repo_root: str) -> list[dict[str, Any]]:
    """全部规则文件读成清单：保留语料字段与用例清单，按号排序保证遍历确
    定；用例缺名字段的规则在装载期报出，不进生成面。"""
    out = []
    for path in _toml_files(repo_root, RULES_SUBDIR):
        blob = _load_toml(path)
        rule_id = blob.get("id")
        if not isinstance(rule_id, str) or not rule_id:
            raise PackError("rule file without id: %s" % path)
        cases = []
        for case in blob.get("tests", []):
            name = case.get("name")
            if not isinstance(name, str) or not name:
                raise PackError("rule %s carries a nameless case" % rule_id)
            cases.append(
                {"name": name, "input": case.get("input", ""), "expect": case.get("expect")}
            )
        out.append(
            {
                "id": rule_id,
                "path": path,
                "targets": list(blob.get("targets", [])),
                "scope": blob.get("scope", ""),
                "status": blob.get("status", ""),
                "auto_fixable": bool(blob.get("auto_fixable", False)),
                "cases": cases,
            }
        )
    out.sort(key=lambda rule: rule["id"])
    return out


def load_profiles(
    repo_root: str, rules: list[dict[str, Any]] | None = None
) -> list[dict[str, Any]]:
    """全部档案文件读成清单：启用面在此求出（与装载链同式），按号排序；规
    则清单可传入复用，缺席时装载一次。"""
    if rules is None:
        rules = load_rules(repo_root)
    out = []
    for path in _toml_files(repo_root, PROFILES_SUBDIR):
        blob = _load_toml(path)
        profile_id = blob.get("id")
        if not isinstance(profile_id, str) or not profile_id:
            raise PackError("profile file without id: %s" % path)
        target = blob.get("target", "")
        scopes = set(blob.get("scopes", []))
        disables = set((blob.get("disables") or {}).keys())
        enables = set((blob.get("enables") or {}).keys())
        advises = set((blob.get("advises") or {}).keys())
        enabled, advised = [], []
        for rule in rules:
            matches = target in rule["targets"] and rule["scope"] in scopes
            named_enough = rule["status"] == "active" or (
                rule["status"] == "trial" and rule["id"] in enables
            )
            if rule["id"] in disables or not (matches and named_enough):
                continue
            if rule["id"] in advises:
                advised.append(rule["id"])
            else:
                enabled.append(rule["id"])
        out.append(
            {
                "id": profile_id,
                "target": target,
                "scopes": sorted(scopes),
                "enabled": enabled,
                "advised": advised,
            }
        )
    out.sort(key=lambda profile: profile["id"])
    return out


def load_hosts(path: str) -> dict[str, list[str]]:
    """宿主句池读成语言到句子清单的映射：两池都非空，句内无换行——换行会
    把逐行协议撕成多行。"""
    blob = _load_toml(path)
    out: dict[str, list[str]] = {}
    source = blob.get("source", {})
    if not isinstance(source, dict):
        raise PackError("host pool source section is not a table: %s" % path)
    for language in source.get("languages", []):
        sentences = blob.get(language, {}).get("sentences")
        if not isinstance(sentences, list) or not sentences:
            raise PackError("host pool language %s carries no sentences" % language)
        for sentence in sentences:
            if not isinstance(sentence, str) or not sentence:
                raise PackError("host pool language %s carries a non-string entry" % language)
            if "\n" in sentence or "\r" in sentence:
                raise PackError(
                    "host pool language %s carries a sentence with a line break" % language
                )
        out[language] = list(sentences)
    if not out:
        raise PackError("host pool declares no languages: %s" % path)
    return out
