#!/usr/bin/env python3
"""文档差分脚本的单元测试（夹具层）：迁移规则派生、语料行装载与身份把守、
归因清单装载与差类核对、比对与归因判据，全部走临时夹具不读真语料与真工作
区；原引擎与适配层不进本测试（它们随规范工作区在配方层验证）。"""

from __future__ import annotations

import tempfile
import unittest
from collections import Counter
from pathlib import Path

import document_diff as mod


class DocumentScopeRulesTest(unittest.TestCase):
    def test_rules_derive_from_the_repo_pack_directories(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "c4-style").mkdir()
            (root / "c4-style" / "C4-001.style.depth-skip.toml").write_text(
                'id = "C4-001.style.depth-skip"\n', encoding="utf-8"
            )
            (root / "c4-style" / "C5-002.mixed.other.toml").write_text(
                'id = "C5-002.mixed.other"\n', encoding="utf-8"
            )
            (root / "ref-references").mkdir()
            (root / "ref-references" / "REF-001.refs.missing-publication-m.toml").write_text(
                'id = "REF-001.refs.missing-publication-m"\n', encoding="utf-8"
            )
            rules = mod.document_scope_rules((root / "c4-style", root / "ref-references"))
            self.assertEqual(
                rules,
                ["C4-001.style.depth-skip", "REF-001.refs.missing-publication-m"],
                "only document-scope prefixes join the migrated set",
            )

    def test_missing_directory_fails_with_a_typed_error(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "c4-style").mkdir()
            with self.assertRaises(mod.DiffError):
                mod.document_scope_rules((root / "c4-style", root / "absent"))


class CorpusLoadingTest(unittest.TestCase):
    def _write_corpus(self, root: Path) -> Path:
        corpus = root / "out"
        corpus.mkdir(parents=True)
        (corpus / "clean.jsonl").write_text(
            '{"id":"a","text":"甲"}\n\n{"id":"b","text":"乙"}\n', encoding="utf-8"
        )
        for name in mod.CORPUS_FILES[1:]:
            (corpus / name).write_text("", encoding="utf-8")
        return corpus

    def test_rows_load_with_unique_ids_and_skip_blank_lines(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            corpus = self._write_corpus(Path(tmp))
            rows = mod.load_corpus_rows(corpus)
            self.assertEqual([row["id"] for row in rows], ["a", "b"])

    def test_duplicate_or_unidentified_rows_are_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            corpus = self._write_corpus(Path(tmp))
            (corpus / "injected.jsonl").write_text('{"id":"a","text":"丙"}\n', encoding="utf-8")
            with self.assertRaisesRegex(mod.DiffError, "duplicate"):
                mod.load_corpus_rows(corpus)

    def test_missing_set_fails_with_a_typed_error(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            corpus = Path(tmp) / "out"
            corpus.mkdir()
            (corpus / "clean.jsonl").write_text('{"id":"a","text":"甲"}\n', encoding="utf-8")
            with self.assertRaisesRegex(mod.DiffError, "missing"):
                mod.load_corpus_rows(corpus)


class HitCountsTest(unittest.TestCase):
    def setUp(self) -> None:
        self._migrated = mod.MIGRATED_SET
        mod.MIGRATED_SET = {"REF-011.refs.type-marker-bracket-form"}

    def tearDown(self) -> None:
        mod.MIGRATED_SET = self._migrated

    def test_edits_and_diagnostics_fold_into_rule_counts(self) -> None:
        from types import SimpleNamespace

        edit = SimpleNamespace(rule_id="REF-011.refs.type-marker-bracket-form")
        stray = SimpleNamespace(rule_id="REF-012.refs.author-et-al-form")
        diagnostics = [
            {"rule_id": "REF-011.refs.type-marker-bracket-form"},
            {"rule_id": "REF-011.refs.type-marker-bracket-form"},
            {"rule_id": ""},
        ]
        counts = mod.hit_counts([edit, stray], diagnostics)
        self.assertEqual(
            counts,
            Counter({"REF-011.refs.type-marker-bracket-form": 3}),
            "migrated rules fold from both channels; the rest stay out",
        )

    def test_edit_without_rule_id_attribute_fails_closed(self) -> None:
        from types import SimpleNamespace

        with self.assertRaises(AttributeError):
            mod.hit_counts([SimpleNamespace()], [])


class AttributionManifestTest(unittest.TestCase):
    def test_manifest_loads_kind_rule_budgets(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "manifest.toml"
            path.write_text(
                '[[entry]]\nkind = "extra_diag"\nrule = "C4-042"\nexpected_rows = 3\n',
                encoding="utf-8",
            )
            self.assertEqual(mod.load_attributions(str(path)), {("extra_diag", "C4-042"): 3})

    def test_unknown_kind_or_missing_rule_is_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "manifest.toml"
            path.write_text('[[entry]]\nkind = "final"\nrule = "C4-001"\n', encoding="utf-8")
            with self.assertRaisesRegex(mod.DiffError, "unknown kind"):
                mod.load_attributions(str(path))
            path.write_text('[[entry]]\nkind = "extra_diag"\nrule = ""\n', encoding="utf-8")
            with self.assertRaisesRegex(mod.DiffError, "no rule"):
                mod.load_attributions(str(path))


class AttributionTest(unittest.TestCase):
    def test_unattributed_or_over_budget_and_stale_budgets_turn_red(self) -> None:
        manifest = {("extra_diag", "C4-042"): 3}
        self.assertFalse(mod.attribute([("extra_diag", "C4-001", 1)], manifest))
        self.assertFalse(mod.attribute([("extra_diag", "C4-042", 4)], manifest))
        self.assertFalse(mod.attribute([], {("extra_diag", "C4-042"): 3}))
        self.assertTrue(mod.attribute([], {}))
        self.assertTrue(mod.attribute([("extra_diag", "C4-042", 3)], manifest))

    def test_compare_folds_differences_by_kind_and_rule(self) -> None:
        rows = [{"id": "a"}, {"id": "b"}]
        driver = {"a": Counter({"C4-042": 1}), "b": Counter()}
        diffs = mod.compare(
            "corpus",
            rows,
            lambda row: Counter({"C4-042": 2}) if row["id"] == "a" else Counter({"C4-046": 1}),
            driver,
        )
        self.assertIn(("missing_diag", "C4-042", 1), diffs)
        self.assertIn(("missing_diag", "C4-046", 1), diffs)
        self.assertEqual(len(diffs), 2, "only the under-counted rules are diffs")


if __name__ == "__main__":
    unittest.main()
