//! 旧判定金样轨：把现行判定器在门禁判例集与改法例集，以及迁移期语料三集
//! （合规、复合、对抗）上的类别判定逐样本钉进仓库内金样文件
//! （lang_gate_golden.jsonl）；此后每批合入前复跑复核一次，证明旧判定器
//! 没被动过，生产切换批的新旧对拍也拿它当参照。
//!
//! 金样行只带样本标识与类别集合：评测两侧样本用例号，语料样本用回复文本
//! 的十六进制内容摘要（SHA-256），样本正文一律不进金样——语料成品与其
//! 派生文本不进版本库。语料从环境变量指向的工作区只读装载，变量缺席时
//! 三集整组跳过并在输出里标明；复核只比对复算得出的组，评测两侧两组恒
//! 在场。语料样本按句译任务、中文目标、整段作回复注的口径判定，无原文
//! 与例证——口径在此一处收口，新旧对拍与复核共用同一函数。比对按组与
//! 键对账：缺行、多行与类别集合不一致都算不一致，报告只带标识与类别，
//! 不带任何样本正文。

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use gloss_core::lang_gate::LangViolation;
use gloss_core::model::Lang;
use gloss_core::task::{OutcomeStructured, TaskKind};

use crate::history::write_atomic;

pub const GOLDEN_FILE: &str = "lang_gate_golden.jsonl";

pub const GROUP_GATE: &str = "gate";
pub const GROUP_REMEDY: &str = "remedy";
pub const GROUP_CORPUS_CLEAN: &str = "corpus-clean";
pub const GROUP_CORPUS_MULTI: &str = "corpus-multi";
pub const GROUP_CORPUS_ADVERSARIAL: &str = "corpus-adversarial";

const GROUPS: [&str; 5] = [
    GROUP_GATE,
    GROUP_REMEDY,
    GROUP_CORPUS_CLEAN,
    GROUP_CORPUS_MULTI,
    GROUP_CORPUS_ADVERSARIAL,
];

const CORPUS_SETS: [(&str, &str); 3] = [
    ("clean", GROUP_CORPUS_CLEAN),
    ("multi", GROUP_CORPUS_MULTI),
    ("adversarial", GROUP_CORPUS_ADVERSARIAL),
];

pub const CORPUS_TASK_KIND: TaskKind = TaskKind::TranslateSentence;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoldRow {
    pub group: String,
    pub key: String,
    pub categories: BTreeSet<String>,
}

pub fn load_golden_rows(jsonl: &str) -> Result<Vec<GoldRow>, String> {
    let mut rows = Vec::new();
    for (index, line) in jsonl.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let row: GoldRow = serde_json::from_str(trimmed)
            .map_err(|error| format!("golden row line {}: {error}", index + 1))?;
        if !GROUPS.contains(&row.group.as_str()) {
            return Err(format!(
                "golden row line {}: unknown group {:?}",
                index + 1,
                row.group
            ));
        }
        if row.key.is_empty() {
            return Err(format!("golden row line {}: empty key", index + 1));
        }
        rows.push(row);
    }
    let mut seen = BTreeSet::new();
    for row in &rows {
        if !seen.insert((row.group.as_str(), row.key.as_str())) {
            return Err(format!("duplicate golden row {} {}", row.group, row.key));
        }
    }
    Ok(rows)
}

pub fn digest_text(text: &str) -> String {
    use sha2::Digest;

    let mut hasher = sha2::Sha256::new();
    hasher.update(text.as_bytes());
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[derive(Deserialize)]
struct RawCorpusSample {
    id: String,
    text: String,
}

fn load_corpus_set(dir: &Path, set: &str) -> Result<Vec<String>, String> {
    let path = dir.join(format!("{set}.jsonl"));
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut texts = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let raw: RawCorpusSample = serde_json::from_str(trimmed)
            .map_err(|error| format!("{} line {}: {error}", path.display(), index + 1))?;
        if raw.id.is_empty() {
            return Err(format!(
                "{} line {}: empty sample id",
                path.display(),
                index + 1
            ));
        }
        texts.push(raw.text);
    }
    if texts.is_empty() {
        return Err(format!("{}: corpus set holds no samples", path.display()));
    }
    Ok(texts)
}

pub fn judge_reply_text(text: &str) -> BTreeSet<String> {
    categories_of(legacy_judge(
        CORPUS_TASK_KIND,
        Lang::Zh,
        "",
        text,
        &OutcomeStructured::Plain {
            examples: Vec::new(),
        },
    ))
}

pub type Judge = fn(TaskKind, Lang, &str, &str, &OutcomeStructured) -> Vec<LangViolation>;

pub fn legacy_judge(
    kind: TaskKind,
    target: Lang,
    text: &str,
    note: &str,
    structured: &OutcomeStructured,
) -> Vec<LangViolation> {
    crate::gate::violations_with(
        gloss_core::lang_gate::legacy_check,
        kind,
        target,
        text,
        note,
        structured,
    )
}

pub fn adapter_judge(
    kind: TaskKind,
    target: Lang,
    text: &str,
    note: &str,
    structured: &OutcomeStructured,
) -> Vec<LangViolation> {
    crate::gate::violations_with(
        gloss_core::lang_gate::check,
        kind,
        target,
        text,
        note,
        structured,
    )
}

#[allow(
    clippy::too_many_arguments,
    reason = "盘点口径的参数化形态：判定器与样本五元组一次交齐，金样与对拍共用"
)]
fn categories_with(
    judge: Judge,
    kind: TaskKind,
    target: Lang,
    text: &str,
    note: &str,
    structured: &OutcomeStructured,
) -> BTreeSet<String> {
    categories_of(judge(kind, target, text, note, structured))
}

fn categories_of(violations: Vec<LangViolation>) -> BTreeSet<String> {
    violations
        .into_iter()
        .map(|violation| violation.category.rule_id().to_owned())
        .collect()
}

#[derive(Debug)]
pub struct GoldCollection {
    pub rows: Vec<GoldRow>,
    pub counts: BTreeMap<String, usize>,
}

type CategoryTable = BTreeMap<&'static str, BTreeMap<String, BTreeSet<String>>>;

#[allow(clippy::too_many_arguments)]
fn pin_case_categories(
    table: &mut CategoryTable,
    group: &'static str,
    id: &str,
    kind: TaskKind,
    target: Lang,
    text: &str,
    note: &str,
    structured: &OutcomeStructured,
    judge: Judge,
) {
    let categories = categories_with(judge, kind, target, text, note, structured);
    table
        .entry(group)
        .or_default()
        .insert(id.to_owned(), categories);
}

fn collect_eval_rows(table: &mut CategoryTable, judge: Judge) -> Result<(), String> {
    let gate_cases = crate::gate::load_gate_cases(crate::assets::LANG_GATE_DATASET)
        .map_err(|error| format!("load gate dataset: {error}"))?;
    for case in &gate_cases {
        pin_case_categories(
            table,
            GROUP_GATE,
            &case.id,
            case.kind,
            case.target,
            &case.text,
            &case.note,
            &case.structured,
            judge,
        );
    }
    let remedy_cases = crate::remedy::load_remedy_cases(crate::assets::LANG_GATE_REMEDY_DATASET)
        .map_err(|error| format!("load remedy dataset: {error}"))?;
    for case in &remedy_cases {
        pin_case_categories(
            table,
            GROUP_REMEDY,
            &case.id,
            case.kind,
            case.target,
            &case.text,
            &case.note,
            &case.structured,
            judge,
        );
    }
    Ok(())
}

fn collect_corpus_rows(dir: &Path, table: &mut CategoryTable, judge: Judge) -> Result<(), String> {
    for (set, group) in CORPUS_SETS {
        for text in load_corpus_set(dir, set)? {
            let key = digest_text(&text);
            let categories = categories_with(
                judge,
                CORPUS_TASK_KIND,
                Lang::Zh,
                "",
                &text,
                &OutcomeStructured::Plain {
                    examples: Vec::new(),
                },
            );
            table.entry(group).or_default().insert(key, categories);
        }
    }
    Ok(())
}

fn collect_rows_with(corpus: Option<&Path>, judge: Judge) -> Result<GoldCollection, String> {
    let mut table: CategoryTable = BTreeMap::new();
    collect_eval_rows(&mut table, judge)?;
    if let Some(dir) = corpus {
        collect_corpus_rows(dir, &mut table, judge)?;
    }
    let mut rows = Vec::new();
    let mut counts = BTreeMap::new();
    for (group, keys) in &table {
        for (key, categories) in keys {
            rows.push(GoldRow {
                group: (*group).to_owned(),
                key: key.clone(),
                categories: categories.clone(),
            });
        }
        counts.insert((*group).to_owned(), keys.len());
    }
    Ok(GoldCollection { rows, counts })
}

pub fn collect_golden_rows(corpus: Option<&Path>) -> Result<GoldCollection, String> {
    collect_rows_with(corpus, legacy_judge)
}

pub fn collect_adapter_rows(corpus: Option<&Path>) -> Result<GoldCollection, String> {
    collect_rows_with(corpus, adapter_judge)
}

pub fn write_golden(path: &Path, rows: &[GoldRow]) -> Result<(), String> {
    let mut sorted: Vec<GoldRow> = rows.to_vec();
    sorted.sort_by(|a, b| (&a.group, &a.key).cmp(&(&b.group, &b.key)));
    let mut body = String::new();
    for row in &sorted {
        let line = serde_json::to_string(row).map_err(|error| error.to_string())?;
        body.push_str(&line);
        body.push('\n');
    }
    write_atomic(path, &body).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn count_corpus_rows(golden_jsonl: &str) -> Result<usize, String> {
    Ok(load_golden_rows(golden_jsonl)?
        .iter()
        .filter(|row| {
            row.group == GROUP_CORPUS_CLEAN
                || row.group == GROUP_CORPUS_MULTI
                || row.group == GROUP_CORPUS_ADVERSARIAL
        })
        .count())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoldChange {
    pub group: String,
    pub key: String,
    pub expected: BTreeSet<String>,
    pub actual: BTreeSet<String>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct GoldDiff {
    pub missing: Vec<(String, String)>,
    pub extra: Vec<(String, String)>,
    pub changed: Vec<GoldChange>,
}

impl GoldDiff {
    pub fn is_empty(&self) -> bool {
        self.missing.is_empty() && self.extra.is_empty() && self.changed.is_empty()
    }
}

pub struct GoldCheckReport {
    pub compared: BTreeMap<String, usize>,
    pub skipped_rows: usize,
    pub diff: GoldDiff,
}

pub fn check_golden(golden_jsonl: &str, corpus: Option<&Path>) -> Result<GoldCheckReport, String> {
    let golden = load_golden_rows(golden_jsonl)?;
    let actual = collect_golden_rows(corpus)?;
    let compared: BTreeSet<String> = actual.counts.keys().cloned().collect();
    let diff = diff_rows(&golden, &actual.rows, &compared);
    let skipped_rows = golden
        .iter()
        .filter(|row| !compared.contains(&row.group))
        .count();
    Ok(GoldCheckReport {
        compared: actual.counts,
        skipped_rows,
        diff,
    })
}

pub(crate) fn diff_rows(
    expected: &[GoldRow],
    actual: &[GoldRow],
    compared: &BTreeSet<String>,
) -> GoldDiff {
    let expected_in_scope: Vec<&GoldRow> = expected
        .iter()
        .filter(|row| compared.contains(&row.group))
        .collect();
    let actual_index: BTreeMap<(&str, &str), &BTreeSet<String>> = actual
        .iter()
        .map(|row| ((row.group.as_str(), row.key.as_str()), &row.categories))
        .collect();
    let mut diff = GoldDiff::default();
    let expected_index: BTreeSet<(&str, &str)> = expected_in_scope
        .iter()
        .map(|row| (row.group.as_str(), row.key.as_str()))
        .collect();
    for row in &expected_in_scope {
        match actual_index.get(&(row.group.as_str(), row.key.as_str())) {
            None => diff.missing.push((row.group.clone(), row.key.clone())),
            Some(categories) if *categories != &row.categories => diff.changed.push(GoldChange {
                group: row.group.clone(),
                key: row.key.clone(),
                expected: row.categories.clone(),
                actual: (*categories).clone(),
            }),
            Some(_) => {}
        }
    }
    for row in actual.iter().filter(|row| compared.contains(&row.group)) {
        if !expected_index.contains(&(row.group.as_str(), row.key.as_str())) {
            diff.extra.push((row.group.clone(), row.key.clone()));
        }
    }
    diff
}

pub(crate) const MISMATCH_LISTING_CAP: usize = 20;

impl GoldCheckReport {
    pub fn render_mismatch(&self) -> String {
        let mut lines = vec![format!(
            "gold mismatch: {} missing, {} extra, {} changed row(s); compared groups: {}",
            self.diff.missing.len(),
            self.diff.extra.len(),
            self.diff.changed.len(),
            self.compared.keys().cloned().collect::<Vec<_>>().join(", ")
        )];
        for (group, key) in self.diff.missing.iter().take(MISMATCH_LISTING_CAP) {
            lines.push(format!("missing {group} {key}"));
        }
        for (group, key) in self.diff.extra.iter().take(MISMATCH_LISTING_CAP) {
            lines.push(format!("extra {group} {key}"));
        }
        for change in self.diff.changed.iter().take(MISMATCH_LISTING_CAP) {
            lines.push(format!(
                "changed {} {} expected [{}] actual [{}]",
                change.group,
                change.key,
                change
                    .expected
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", "),
                change.actual.iter().cloned().collect::<Vec<_>>().join(", ")
            ));
        }
        let listed = self.diff.missing.len().min(MISMATCH_LISTING_CAP)
            + self.diff.extra.len().min(MISMATCH_LISTING_CAP)
            + self.diff.changed.len().min(MISMATCH_LISTING_CAP);
        let total = self.diff.missing.len() + self.diff.extra.len() + self.diff.changed.len();
        if total > listed {
            lines.push(format!("{} more row(s) not listed", total - listed));
        }
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{
        GROUP_CORPUS_ADVERSARIAL, GROUP_CORPUS_CLEAN, GROUP_GATE, GROUP_REMEDY, GoldRow,
        check_golden, collect_golden_rows, diff_rows, digest_text, judge_reply_text,
        load_corpus_set, load_golden_rows, write_golden,
    };

    fn row(group: &str, key: &str, categories: &[&str]) -> GoldRow {
        GoldRow {
            group: group.to_owned(),
            key: key.to_owned(),
            categories: categories.iter().map(|c| (*c).to_owned()).collect(),
        }
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "gloss-eval-gold-{tag}-{}-{nanos}",
            std::process::id()
        ))
    }

    #[test]
    fn gold_loader_rejects_unknown_groups_empty_keys_and_duplicates() {
        let good = r#"{"group":"gate","key":"case-a","categories":["ForeignRun"]}"#;
        assert_eq!(
            load_golden_rows(good)
                .expect("a well-formed row loads")
                .len(),
            1
        );
        let empty_categories = good.replace(r#""categories":["ForeignRun"]"#, r#""categories":[]"#);
        assert_eq!(
            load_golden_rows(&empty_categories).expect("empty categories are a valid pin")[0]
                .categories
                .len(),
            0
        );

        let unknown_group = good.replace(r#""group":"gate""#, r#""group":"nonsense""#);
        let error = load_golden_rows(&unknown_group).expect_err("unknown groups are rejected");
        assert!(error.contains("line 1"), "{error}");

        let empty_key = good.replace(r#""key":"case-a""#, r#""key":""#);
        assert!(load_golden_rows(&empty_key).is_err());

        let duplicated = format!("{good}\n{good}");
        let error = load_golden_rows(&duplicated).expect_err("duplicates are rejected");
        assert!(error.contains("duplicate"), "{error}");

        let broken = good.replace("categories", "category");
        let error = load_golden_rows(&broken).expect_err("bad shapes are rejected");
        assert!(error.contains("line 1"), "{error}");
    }

    #[test]
    fn gold_digest_is_deterministic_and_distinguishes_texts() {
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert_eq!(digest_text(""), empty);
        assert_eq!(digest_text("同一段文本"), digest_text("同一段文本"));
        assert_ne!(digest_text("甲样本"), digest_text("乙样本"));
        assert_eq!(digest_text("gloss").len(), 64);
        assert!(
            digest_text("gloss").chars().all(|c| c.is_ascii_hexdigit()),
            "the digest is a hex string: {}",
            digest_text("gloss")
        );
    }

    #[test]
    fn gold_corpus_judge_convention_flags_foreign_runs_in_chinese_replies() {
        let flagged = judge_reply_text("这项设计沿用了dependency injection的做法。");
        assert!(
            flagged.contains("ForeignRun"),
            "a latin run inside a Chinese reply must be flagged: {flagged:?}"
        );
        let clean = judge_reply_text("这一段没有任何外文词语。");
        assert!(
            clean.is_empty(),
            "a plain Chinese reply must stay unflagged: {clean:?}"
        );
    }

    #[test]
    fn gold_diff_reports_missing_extra_changed_and_ignores_uncompared_groups() {
        let compared: std::collections::BTreeSet<String> =
            [GROUP_GATE.to_owned()].into_iter().collect();
        let expected = [
            row(GROUP_GATE, "kept", &[]),
            row(GROUP_GATE, "gone", &["ForeignRun"]),
            row(GROUP_GATE, "drifted", &["MissingSpace"]),
            row(GROUP_REMEDY, "outside", &[]),
        ];
        let actual = [
            row(GROUP_GATE, "kept", &[]),
            row(GROUP_GATE, "drifted", &[]),
            row(GROUP_GATE, "fresh", &[]),
            row(GROUP_REMEDY, "outside", &["ForeignRun"]),
        ];
        let diff = diff_rows(&expected, &actual, &compared);
        assert_eq!(
            diff,
            super::GoldDiff {
                missing: vec![(GROUP_GATE.to_owned(), "gone".to_owned())],
                extra: vec![(GROUP_GATE.to_owned(), "fresh".to_owned())],
                changed: vec![super::GoldChange {
                    group: GROUP_GATE.to_owned(),
                    key: "drifted".to_owned(),
                    expected: row(GROUP_GATE, "drifted", &["MissingSpace"]).categories,
                    actual: row(GROUP_GATE, "drifted", &[]).categories,
                }],
            },
            "remedy rows stay out of scope and the three mismatch kinds are told apart"
        );
        assert!(!diff.is_empty());
        assert!(diff_rows(&expected, &expected, &compared).is_empty());
    }

    #[test]
    fn gold_mismatch_report_lists_keys_and_categories_only_and_caps_the_listing() {
        use super::GoldCheckReport;

        let expected: Vec<GoldRow> = (0..30)
            .map(|index| row(GROUP_GATE, &format!("case-{index:02}"), &[]))
            .collect();
        let actual = Vec::new();
        let compared: std::collections::BTreeSet<String> =
            [GROUP_GATE.to_owned()].into_iter().collect();
        let report = GoldCheckReport {
            compared: [(GROUP_GATE.to_owned(), 0usize)].into_iter().collect(),
            skipped_rows: 3,
            diff: diff_rows(&expected, &actual, &compared),
        };
        let rendered = report.render_mismatch();
        assert!(rendered.contains("30 missing"), "{rendered}");
        assert!(rendered.contains("case-19"), "{rendered}");
        assert!(!rendered.contains("case-25"), "{rendered}");
        assert!(rendered.contains("more row(s) not listed"), "{rendered}");
        let drifted = GoldCheckReport {
            compared: report.compared.clone(),
            skipped_rows: 0,
            diff: diff_rows(
                &[row(GROUP_GATE, "kept", &["ForeignRun"])],
                &[row(GROUP_GATE, "kept", &["MissingSpace"])],
                &compared,
            ),
        };
        let rendered = drifted.render_mismatch();
        assert!(
            rendered.contains("expected [ForeignRun] actual [MissingSpace]"),
            "{rendered}"
        );
    }

    fn fixture_corpus_set(dir: &std::path::Path, set: &str, samples: &[(&str, &str)]) {
        let out = dir.join("corpus").join("out");
        std::fs::create_dir_all(&out).expect("fixture dir");
        let body = samples
            .iter()
            .map(|(id, text)| {
                format!(
                    r#"{{"id":"{id}","set":"fixture","genre":"-","text":"{text}","errors":[],"expected_final":"{text}","expected_diagnostics":[]}}"#
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(out.join(format!("{set}.jsonl")), format!("{body}\n")).expect("fixture");
    }

    fn corpus_out(dir: &std::path::Path) -> PathBuf {
        dir.join("corpus").join("out")
    }

    #[test]
    fn gold_corpus_loader_reads_the_three_sets_and_fails_clear_on_broken_input() {
        let dir = temp_dir("corpus-loader");
        let out = corpus_out(&dir);
        fixture_corpus_set(&dir, "clean", &[("t-0", "甲句子。"), ("t-1", "乙句子。")]);
        fixture_corpus_set(&dir, "multi", &[("m-0", "丙句子。")]);
        fixture_corpus_set(&dir, "adversarial", &[("a-0", "丁句子。")]);

        let texts = load_corpus_set(&out, "clean").expect("a well-formed set loads");
        assert_eq!(texts, vec!["甲句子。".to_owned(), "乙句子。".to_owned()]);
        let collection = collect_golden_rows(Some(&out)).expect("fixture corpus collects");
        assert_eq!(
            collection.counts.get(GROUP_CORPUS_CLEAN),
            Some(&2),
            "rows are keyed by text digest, one per sample: {:?}",
            collection.counts
        );
        assert_eq!(collection.counts.get(GROUP_CORPUS_ADVERSARIAL), Some(&1));
        assert!(
            collection
                .rows
                .iter()
                .filter(|row| row.group != GROUP_GATE && row.group != GROUP_REMEDY)
                .all(|row| row.key.len() == 64),
            "corpus rows are keyed by the full text digest"
        );

        std::fs::write(out.join("multi.jsonl"), "not-json\n").expect("fixture");
        let error = collect_golden_rows(Some(&out)).expect_err("broken rows fail clear");
        assert!(error.contains("multi.jsonl line 1"), "{error}");

        std::fs::write(out.join("multi.jsonl"), "").expect("fixture");
        let error = collect_golden_rows(Some(&out)).expect_err("empty sets fail clear");
        assert!(error.contains("holds no samples"), "{error}");

        std::fs::remove_file(out.join("multi.jsonl")).expect("fixture");
        let error = collect_golden_rows(Some(&out)).expect_err("missing sets fail clear");
        assert!(error.contains("multi.jsonl"), "{error}");
    }

    #[test]
    fn gold_write_and_load_roundtrip_keeps_lf_and_sorted_deterministic_order() {
        let dir = temp_dir("roundtrip");
        std::fs::create_dir_all(&dir).expect("fixture dir");
        let path = dir.join("golden.jsonl");
        let rows = [
            row(GROUP_REMEDY, "b", &["ForeignRun"]),
            row(GROUP_REMEDY, "a", &[]),
            row(GROUP_GATE, "z", &["MissingSpace", "ForeignRun"]),
        ];
        write_golden(&path, &rows).expect("write");
        let text = std::fs::read_to_string(&path).expect("golden text");
        assert!(text.ends_with('\n'), "rows end with LF");
        let reloaded = load_golden_rows(&text).expect("reload");
        assert_eq!(reloaded.len(), 3);
        let mut sorted = rows.to_vec();
        sorted.sort_by(|a, b| (&a.group, &a.key).cmp(&(&b.group, &b.key)));
        assert_eq!(reloaded, sorted, "the file is written in sorted order");
    }

    #[test]
    fn gold_committed_dataset_agrees_with_the_judge_offline() {
        let report = check_golden(crate::assets::LANG_GATE_GOLDEN_DATASET, None)
            .expect("the committed golden must load");
        assert!(
            report.diff.is_empty(),
            "the committed golden must match the current judge: {}",
            report.render_mismatch()
        );
        assert_eq!(
            report.compared.get(GROUP_GATE),
            Some(&42),
            "42 gate rows after the 4.5 revision (the straight-quote pass row moved \
             to the remedy dataset)"
        );
        assert_eq!(
            report.compared.get(GROUP_REMEDY),
            Some(&9),
            "9 remedy rows after the straight-quote row re-registered as a repair \
             example (design 6.4)"
        );
        assert_eq!(
            report.skipped_rows, 2393,
            "the corpus pin covers all three sets (1000 clean, 300 multi, 1093 \
             adversarial) and stays byte-identical while the legacy judge is frozen"
        );
    }
}
