//! 新旧对拍的归因核对（工作包 4.2）：金样文件（旧判定器钉住的类别集合）
//! 对生产适配器逐条复判，差异按（组、金样类别集、适配器类别集）归桶核对
//! 归因清单，任一差异对不上清单或预算漂移即失败；未比对的组（语料缺席）
//! 条目跳过。比对只带样本标识与类别集合，样本正文不进输出；归因叙述住规
//! 范立场差异归因记录第六节，与清单两处同源维护。迁移期脚手架，随收尾批
//! 与金样旗标一并删除。

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::gold::{MISMATCH_LISTING_CAP, collect_adapter_rows, diff_rows, load_golden_rows};

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct DiffManifest {
    pub entry: Vec<DiffAttribution>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct DiffAttribution {
    pub group: String,
    #[serde(default)]
    pub expected: Vec<String>,
    #[serde(default)]
    pub actual: Vec<String>,
    pub expected_rows: usize,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributionBucket {
    pub group: String,
    pub expected: BTreeSet<String>,
    pub actual: BTreeSet<String>,
    pub rows: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterCompareReport {
    pub compared: BTreeMap<String, usize>,
    pub missing: Vec<(String, String)>,
    pub extra: Vec<(String, String)>,
    pub changed_keys: Vec<(String, String)>,
    pub buckets: Vec<AttributionBucket>,
    pub unattributed: Vec<AttributionBucket>,
    pub budget_drift: Vec<String>,
}

impl core::fmt::Display for AdapterCompareReport {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(&self.render())
    }
}

impl AdapterCompareReport {
    pub fn is_clean(&self) -> bool {
        self.missing.is_empty()
            && self.extra.is_empty()
            && self.unattributed.is_empty()
            && self.budget_drift.is_empty()
    }

    pub fn render(&self) -> String {
        let mut lines = vec![format!(
            "adapter compare: missing {}, extra {}, bucket(s) {}, unattributed {}, \
             budget drift {}",
            self.missing.len(),
            self.extra.len(),
            self.buckets.len(),
            self.unattributed.len(),
            self.budget_drift.len()
        )];
        for (group, key) in self.missing.iter().take(MISMATCH_LISTING_CAP) {
            lines.push(format!("missing {group} {key}"));
        }
        for (group, key) in self.extra.iter().take(MISMATCH_LISTING_CAP) {
            lines.push(format!("extra {group} {key}"));
        }
        for (group, key) in self.changed_keys.iter().take(MISMATCH_LISTING_CAP) {
            lines.push(format!("changed {group} {key}"));
        }
        for bucket in &self.buckets {
            lines.push(format!(
                "changed {} expected [{}] actual [{}] rows {}{}",
                bucket.group,
                sorted_join(&bucket.expected),
                sorted_join(&bucket.actual),
                bucket.rows,
                if self.unattributed.contains(bucket) {
                    " UNATTRIBUTED"
                } else {
                    ""
                }
            ));
        }
        for drift in &self.budget_drift {
            lines.push(format!("budget {drift}"));
        }
        lines.join("\n")
    }
}

fn sorted_join(categories: &BTreeSet<String>) -> String {
    categories.iter().cloned().collect::<Vec<_>>().join(", ")
}
pub fn compare_adapter(
    golden_jsonl: &str,
    corpus: Option<&Path>,
    attributions_toml: &str,
) -> Result<AdapterCompareReport, String> {
    let golden = load_golden_rows(golden_jsonl)?;
    let actual = collect_adapter_rows(corpus)?;
    let compared: BTreeSet<String> = actual.counts.keys().cloned().collect();
    let diff = diff_rows(&golden, &actual.rows, &compared);
    let manifest: DiffManifest = toml::from_str(attributions_toml)
        .map_err(|error| format!("diff attribution manifest: {error}"))?;
    let mut buckets = bucket_changes(&diff.changed);
    let (unattributed, budget_drift) = check_manifest(&manifest.entry, &mut buckets, &compared);
    let changed_keys = diff
        .changed
        .iter()
        .map(|change| (change.group.clone(), change.key.clone()))
        .collect();
    Ok(AdapterCompareReport {
        compared: actual.counts,
        missing: diff.missing,
        extra: diff.extra,
        changed_keys,
        buckets,
        unattributed,
        budget_drift,
    })
}

fn bucket_changes(changes: &[super::gold::GoldChange]) -> Vec<AttributionBucket> {
    let mut buckets: Vec<AttributionBucket> = Vec::new();
    for change in changes {
        match buckets
            .iter_mut()
            .find(|bucket| same_bucket(bucket, &change.group, &change.expected, &change.actual))
        {
            Some(bucket) => bucket.rows += 1,
            None => buckets.push(AttributionBucket {
                group: change.group.clone(),
                expected: change.expected.clone(),
                actual: change.actual.clone(),
                rows: 1,
            }),
        }
    }
    buckets
}

type ManifestCheck = (Vec<AttributionBucket>, Vec<String>);

fn check_manifest(
    manifest: &[DiffAttribution],
    buckets: &mut [AttributionBucket],
    compared: &BTreeSet<String>,
) -> ManifestCheck {
    let mut unattributed = Vec::new();
    let mut budget_drift = Vec::new();
    for bucket in buckets.iter_mut() {
        let entry = manifest.iter().find(|entry| {
            entry.group == bucket.group
                && entry.expected.iter().cloned().collect::<BTreeSet<_>>() == bucket.expected
                && entry.actual.iter().cloned().collect::<BTreeSet<_>>() == bucket.actual
        });
        match entry {
            None => unattributed.push(bucket.clone()),
            Some(entry) if entry.expected_rows != bucket.rows => budget_drift.push(format!(
                "{} expected [{}] actual [{}] manifest {} vs run {}",
                bucket.group,
                sorted_join(&bucket.expected),
                sorted_join(&bucket.actual),
                entry.expected_rows,
                bucket.rows
            )),
            Some(_) => {}
        }
    }
    for entry in manifest {
        if entry.expected_rows == 0 || !compared.contains(&entry.group) {
            continue;
        }
        let expected_set = entry.expected.iter().cloned().collect::<BTreeSet<_>>();
        let actual_set = entry.actual.iter().cloned().collect::<BTreeSet<_>>();
        let hit = buckets
            .iter()
            .any(|bucket| same_bucket(bucket, &entry.group, &expected_set, &actual_set));
        if !hit {
            budget_drift.push(format!(
                "{} expected [{}] actual [{}] manifest {} vs run 0",
                entry.group,
                entry.expected.join(", "),
                entry.actual.join(", "),
                entry.expected_rows
            ));
        }
    }
    (unattributed, budget_drift)
}

pub(crate) fn same_bucket(
    bucket: &AttributionBucket,
    group: &str,
    expected: &BTreeSet<String>,
    actual: &BTreeSet<String>,
) -> bool {
    bucket.group == group && bucket.expected == *expected && bucket.actual == *actual
}
#[cfg(test)]
mod tests {
    #[test]
    fn adapter_compare_checks_buckets_against_the_manifest() {
        let report = super::compare_adapter(
            crate::assets::LANG_GATE_GOLDEN_DATASET,
            None,
            crate::assets::LANG_GATE_DIFF_ATTRIBUTIONS,
        )
        .expect("the committed manifest must parse");
        assert!(
            report.is_clean(),
            "the committed manifest covers the committed comparison: {}",
            report.render()
        );
        assert!(report.missing.is_empty() && report.extra.is_empty());
        for bucket in &report.buckets {
            assert!(
                !bucket.expected.is_empty() || !bucket.actual.is_empty(),
                "a bucket always changes something"
            );
        }
        let broken = r#"[meta]
kind = "lang_gate_diff_attributions"

[[entry]]
group = "gate"
expected = []
actual = ["NormRule"]
expected_rows = 999
note = "计数对不上即红"
"#;
        let drifted = super::compare_adapter(crate::assets::LANG_GATE_GOLDEN_DATASET, None, broken)
            .expect("a well-formed manifest parses");
        assert!(
            !drifted.is_clean() && !drifted.budget_drift.is_empty(),
            "a wrong budget drifts: {}",
            drifted.render()
        );
    }
}
