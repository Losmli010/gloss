"""依据核验记录核对门禁的单测：四条件各配正反夹具、引用悬空、规则目录缺
席的失败关闭、全量旗标的委托与完整性复核、全量旗标对工作区缺席的失败关闭。

夹具全部是小样本：登记表、核验记录与规则文件都写在临时目录里，摘要值在
用例内现算，不读真原件、不碰规范工作区；全量旗标用临时目录里的假导出脚
本顶替工作区脚本，只验委托与复核的契约。
"""

from __future__ import annotations

import hashlib
import os
import sys
import textwrap

import check_basis
import pytest

SHA_A = "a" * 64
SHA_B = "b" * 64


def digest(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def write_registry(root: str) -> None:
    body = textwrap.dedent(
        """\
        [[standards]]
        key = "gbt15834"
        number = "GB/T 15834"
        title = "标点符号用法"
        year = "2011"
        sha256 = "%s"
        text_layer = "good"

        [[standards]]
        key = "gb3100"
        number = "GB 3100"
        title = "国际单位制及其应用"
        year = "1993"
        sha256 = "%s"
        text_layer = "poor"

          [[standards.render_check]]
          pages = "6"
          checked = "2026-11-28"
          covers = "6.1.3／6.2.4（C3-022#0）"

        [[non_standard]]
        pattern = "现代汉语词典"
        kind = "词典，第七版，不是标准"
        archive = "无原件，登记在案"
        """
        % (SHA_A, SHA_B)
    )
    os.makedirs(os.path.join(root, "pack", "standards"), exist_ok=True)
    with open(
        os.path.join(root, "pack", "standards", "registry.toml"), "w", encoding="utf-8"
    ) as fh:
        fh.write(body)


def quote_of(rule_file: str) -> str:
    import tomllib

    with open(rule_file, "rb") as fh:
        return tomllib.load(fh)["basis"][0]["quote"]


def write_rule(root: str, rule_id: str, standard: str, citation: str, quote: str) -> str:
    os.makedirs(os.path.join(root, "pack", "rules"), exist_ok=True)
    path = os.path.join(root, "pack", "rules", rule_id.split(".")[0] + ".toml")
    with open(path, "w", encoding="utf-8") as fh:
        fh.write('id = "%s"\n' % rule_id)
        fh.write("[[basis]]\n")
        fh.write('standard = "%s"\n' % standard)
        fh.write('clause = "4.8.2"\n')
        fh.write('citation = "%s"\n' % citation)
        fh.write('quote = """%s"""\n' % quote)
    return path


def write_record(root: str, rows: list[dict]) -> None:
    lines = []
    for row in rows:
        lines.append("[[basis]]")
        for key in ("rule", "basis", "citation", "method", "date", "source", "original", "quote"):
            if key not in row:
                continue
            value = row[key]
            if isinstance(value, int):
                lines.append("%s = %d" % (key, value))
            else:
                lines.append('%s = "%s"' % (key, value))
    with open(
        os.path.join(root, "pack", "standards", "verification.toml"), "w", encoding="utf-8"
    ) as fh:
        fh.write("\n".join(lines) + "\n")


def base_rows(root: str, dict_citation: str = "secondary") -> list[dict]:
    q1 = quote_of(
        write_rule(
            root,
            "C2-022.punctuation.quote-straight",
            "GB/T 15834—2011 标点符号用法",
            "primary",
            "引号的形式有双引号和单引号两种。",
        )
    )
    q2 = quote_of(
        write_rule(
            root,
            "C1-050.character.dict-cited",
            "现代汉语词典（第 7 版）",
            dict_citation,
            "词条正文照词典登记。",
        )
    )
    q3 = quote_of(
        write_rule(
            root,
            "C3-022.numeral.unit-spacing",
            "GB 3100—1993 国际单位制及其应用",
            "primary",
            "单位符号应写在全部数值之后。",
        )
    )
    return [
        {
            "rule": "C2-022.punctuation.quote-straight",
            "basis": 0,
            "method": "exact",
            "date": "2026-12-12",
            "source": "gbt15834",
            "original": SHA_A,
            "quote": digest(q1),
        },
        {
            "rule": "C1-050.character.dict-cited",
            "basis": 0,
            "method": "skip",
            "date": "2026-12-12",
            "quote": digest(q2),
        },
        {
            "rule": "C3-022.numeral.unit-spacing",
            "basis": 0,
            "method": "render",
            "date": "2026-11-28",
            "source": "gb3100",
            "original": SHA_B,
            "quote": digest(q3),
        },
    ]


def run_main(monkeypatch: pytest.MonkeyPatch, root: str, *extra: str) -> int:
    monkeypatch.setattr(
        sys,
        "argv",
        [
            "check_basis.py",
            "--rules",
            os.path.join(root, "pack", "rules"),
            "--standards",
            os.path.join(root, "pack", "standards"),
            *extra,
        ],
    )
    return check_basis.main()


def rules_of(root: str) -> dict:
    return check_basis.load_rules(os.path.join(root, "pack", "rules"))


def registry_of(root: str) -> dict:
    return check_basis.load_toml(os.path.join(root, "pack", "standards", "registry.toml"))


def record_of(root: str) -> dict:
    return check_basis.load_toml(os.path.join(root, "pack", "standards", "verification.toml"))


def finding_rules(findings: list) -> set[str]:
    return {f.rule for f in findings}


def test_clean_fixture_passes_all_conditions(monkeypatch: pytest.MonkeyPatch, tmp_path) -> None:
    root = str(tmp_path)
    write_registry(root)
    rows = base_rows(root)
    write_record(root, rows)
    assert run_main(monkeypatch, root) == 0


def test_missing_record_row_is_flagged(monkeypatch: pytest.MonkeyPatch, tmp_path) -> None:
    root = str(tmp_path)
    write_registry(root)
    write_record(root, base_rows(root)[:2])
    findings = check_basis.check(rules_of(root), registry_of(root), record_of(root))
    assert finding_rules(findings) == {check_basis.RULE_BASIS_RECORD_MISSING}


def test_stale_record_row_is_counted_not_judged(monkeypatch: pytest.MonkeyPatch, tmp_path) -> None:
    root = str(tmp_path)
    write_registry(root)
    rows = base_rows(root)
    stale = dict(rows[0])
    stale["rule"] = "C2-099.punctuation.gone"
    write_record(root, rows + [stale])
    assert check_basis.check(rules_of(root), registry_of(root), record_of(root)) == []
    assert check_basis.stale_record_rows(rules_of(root), record_of(root)) == [
        ("C2-099.punctuation.gone", 0)
    ]
    assert run_main(monkeypatch, root) == 0


def test_quote_drift_is_flagged(monkeypatch: pytest.MonkeyPatch, tmp_path) -> None:
    root = str(tmp_path)
    write_registry(root)
    rows = base_rows(root)
    write_record(root, rows)
    path = os.path.join(root, "pack", "rules", "C2-022.toml")
    with open(path, encoding="utf-8") as fh:
        body = fh.read()
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(body.replace("双引号", "双引号 ").replace("引号的形式有", "引号的形式有 "))
    findings = check_basis.check(rules_of(root), registry_of(root), record_of(root))
    assert check_basis.RULE_BASIS_QUOTE_DRIFT in finding_rules(findings)


def test_edition_drift_is_flagged(monkeypatch: pytest.MonkeyPatch, tmp_path) -> None:
    root = str(tmp_path)
    write_registry(root)
    rows = base_rows(root)
    rows[0]["original"] = "c" * 64
    write_record(root, rows)
    findings = check_basis.check(rules_of(root), registry_of(root), record_of(root))
    assert check_basis.RULE_BASIS_EDITION_DRIFT in finding_rules(findings)


def test_primary_unverified_is_flagged_but_secondary_is_not(tmp_path) -> None:
    root = str(tmp_path)
    write_registry(root)
    rows = base_rows(root, dict_citation="primary")
    write_record(root, rows)
    findings = check_basis.check(rules_of(root), registry_of(root), record_of(root))
    assert finding_rules(findings) == {check_basis.RULE_BASIS_NOT_VERIFIED}


def test_render_row_without_ledger_coverage_is_flagged(tmp_path) -> None:
    root = str(tmp_path)
    write_registry(root)
    registry = registry_of(root)
    for row in registry["standards"]:
        row.pop("render_check", None)
    rows = base_rows(root)
    write_record(root, rows)
    findings = check_basis.check(rules_of(root), registry, record_of(root))
    assert check_basis.RULE_BASIS_NOT_VERIFIED in finding_rules(findings)
    assert check_basis.RULE_BASIS_EDITION_DRIFT not in finding_rules(findings)
    assert check_basis.RULE_BASIS_DANGLING not in finding_rules(findings)


def test_dangling_standard_is_flagged(tmp_path) -> None:
    root = str(tmp_path)
    write_registry(root)
    rows = base_rows(root)
    write_record(root, rows)
    write_rule(
        root,
        "C9-001.character.off-registry",
        "ISO 9999 幻影标准",
        "secondary",
        "不在任何登记里的引用。",
    )
    findings = check_basis.check(rules_of(root), registry_of(root), record_of(root))
    assert check_basis.RULE_BASIS_DANGLING in finding_rules(findings)


def test_missing_rules_dir_fails_closed(monkeypatch: pytest.MonkeyPatch, tmp_path) -> None:
    root = str(tmp_path)
    write_registry(root)
    write_record(root, base_rows(root))
    monkeypatch.setattr(
        sys,
        "argv",
        [
            "check_basis.py",
            "--rules",
            os.path.join(root, "pack", "nowhere"),
            "--standards",
            os.path.join(root, "pack", "standards"),
        ],
    )
    assert check_basis.main() == 3


def test_number_matching_keeps_lookalike_numbers_apart() -> None:
    assert check_basis.number_matches("GB/T 15834—2011 标点符号用法", "GB/T 15834")
    assert not check_basis.number_matches("GB/T 15834—2011 标点符号用法", "GB/T 15835")
    assert not check_basis.number_matches("GB/T 15835—2011 出版物上数字用法", "GB/T 15834")


def test_resolve_standard_prefers_the_cited_year() -> None:
    registry = {
        "standards": [
            {"key": "gbt7714", "number": "GB/T 7714", "title": "参考文献著录规则", "year": "2025"},
            {
                "key": "gbt7714-2015",
                "number": "GB/T 7714",
                "title": "参考文献著录规则",
                "year": "2015",
            },
        ],
        "non_standard": [],
    }
    assert check_basis.resolve_standard("GB/T 7714—2015", registry) == "gbt7714-2015"
    assert check_basis.resolve_standard("GB/T 7714—2025", registry) == "gbt7714"


def test_resolve_standard_falls_back_to_non_standard_patterns() -> None:
    registry = {"standards": [], "non_standard": [{"pattern": "现代汉语词典", "kind": "词典"}]}
    assert check_basis.resolve_standard("现代汉语词典（第 7 版）", registry) == "现代汉语词典"
    assert check_basis.resolve_standard("ISO 9999", registry) is None


def test_full_mode_delegates_to_workspace_exporter_and_post_checks(
    monkeypatch: pytest.MonkeyPatch, tmp_path
) -> None:
    root = str(tmp_path)
    write_registry(root)
    rows = [
        {
            "rule": "C2-022.punctuation.quote-straight",
            "basis": 0,
            "method": "exact",
            "date": "2026-12-12",
            "source": "gbt15834",
            "original": SHA_A,
            "quote": digest("x"),
        },
    ]
    workspace = os.path.join(root, "ws", "wp-0-2-gloss-export")
    os.makedirs(workspace, exist_ok=True)
    exporter = textwrap.dedent(
        """\
        import sys
        lines = ["[[basis]]"]
        row = %r
        for key in ("rule", "basis", "citation", "method", "date", "source", "original", "quote"):
            if key in row:
                value = row[key]
                if isinstance(value, int):
                    lines.append("%%s = %%d" %% (key, value))
                else:
                    lines.append('%%s = "%%s"' %% (key, value))
        open(sys.argv[sys.argv.index("--output") + 1], "w", encoding="utf-8").write("\\n".join(lines) + "\\n")
        """
        % rows[0]
    )
    with open(os.path.join(workspace, "export_verification.py"), "w", encoding="utf-8") as fh:
        fh.write(exporter)
    monkeypatch.setattr(
        sys,
        "argv",
        [
            "check_basis.py",
            "--full",
            "--standards",
            os.path.join(root, "pack", "standards"),
            "--plumb-workspace",
            os.path.join(root, "ws"),
        ],
    )
    assert check_basis.main() == 0
    assert os.path.isfile(os.path.join(root, "pack", "standards", "verification.toml"))


def test_full_mode_flags_a_corrupt_written_record(
    monkeypatch: pytest.MonkeyPatch, tmp_path
) -> None:
    root = str(tmp_path)
    write_registry(root)
    workspace = os.path.join(root, "ws", "wp-0-2-gloss-export")
    os.makedirs(workspace, exist_ok=True)
    exporter = textwrap.dedent(
        """\
        import sys
        body = '[[basis]]\\nrule = "C2-022.punctuation.quote-straight"\\nbasis = 0\\n'
        body += 'citation = "primary"\\nmethod = "exact"\\ndate = "2026-12-12"\\n'
        body += 'source = "gbt15834"\\noriginal = "%s"\\nquote = "%s"\\n'
        open(sys.argv[sys.argv.index("--output") + 1], "w", encoding="utf-8").write(body)
        """
        % ("c" * 64, digest("x"))
    )
    with open(os.path.join(workspace, "export_verification.py"), "w", encoding="utf-8") as fh:
        fh.write(exporter)
    monkeypatch.setattr(
        sys,
        "argv",
        [
            "check_basis.py",
            "--full",
            "--standards",
            os.path.join(root, "pack", "standards"),
            "--plumb-workspace",
            os.path.join(root, "ws"),
        ],
    )
    assert check_basis.main() == 1


def test_full_mode_without_workspace_fails_closed(
    monkeypatch: pytest.MonkeyPatch, tmp_path
) -> None:
    root = str(tmp_path)
    write_registry(root)
    monkeypatch.delenv("PLUMB_WORKSPACE", raising=False)
    monkeypatch.setattr(
        sys,
        "argv",
        ["check_basis.py", "--full", "--standards", os.path.join(root, "pack", "standards")],
    )
    assert check_basis.main() == 3
