//! 原文：装载链的第一环。原文是一份带路径的文本清单——规则、事实表、档案
//! 与代理定义四类，编译期嵌入与命令行后续批次都从这份清单出发。入口只做两
//! 件事：长度预算与路径文法。预算在分配任何解析产物之前核——单文件超界或
//! 全包超界即拒绝，超出部分一个字节也不进解析；路径文法钉死四类文件的落点
//! 与深度，扩展名随落点收窄（配置格式（TOML）三类，代理定义收标记语言
//! （Markdown）），清单本身按路径字典序排列并拒绝重复路径，重复即歧义，不
//! 静默合并。文件文本在此环不解析不校验，那是下一环的事。

use super::error::{PackError, PackFailure};

pub const MAX_FILE_BYTES: usize = 256 * 1024;
pub const MAX_TOTAL_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawPack {
    files: Vec<(String, String)>,
}

impl RawPack {
    pub fn try_new(files: Vec<(String, String)>) -> Result<Self, PackError> {
        let mut total = 0usize;
        for (path, text) in &files {
            let bytes = text.len();
            if bytes > MAX_FILE_BYTES {
                return Err(PackError {
                    file: path.clone(),
                    field: String::new(),
                    failure: PackFailure::Budget {
                        limit: MAX_FILE_BYTES,
                        actual: bytes,
                    },
                });
            }
            total += bytes;
            if total > MAX_TOTAL_BYTES {
                return Err(PackError {
                    file: path.clone(),
                    field: String::new(),
                    failure: PackFailure::Budget {
                        limit: MAX_TOTAL_BYTES,
                        actual: total,
                    },
                });
            }
            check_path(path)?;
        }
        let mut files = files;
        files.sort_by(|left, right| left.0.cmp(&right.0));
        for window in files.windows(2) {
            if let [first, second] = window
                && first.0 == second.0
            {
                return Err(PackError {
                    file: first.0.clone(),
                    field: String::new(),
                    failure: PackFailure::Duplicate,
                });
            }
        }
        Ok(Self { files })
    }

    pub fn files(&self) -> &[(String, String)] {
        &self.files
    }

    pub fn into_files(self) -> Vec<(String, String)> {
        self.files
    }
}

fn check_path(path: &str) -> Result<(), PackError> {
    let segments: Vec<&str> = path.split('/').collect();
    let malformed = || PackError {
        file: path.to_owned(),
        field: String::new(),
        failure: PackFailure::Syntax {
            message: "the pack path must be rules/<group>/<rule>.toml, facts/<name>.toml, "
                .to_owned()
                + "profiles/<id>.toml or agents/<name>.md",
        },
    };
    let (file, extension) = match segments.as_slice() {
        ["rules", _group, file] => (*file, "toml"),
        ["facts", file] | ["profiles", file] => (*file, "toml"),
        ["agents", file] => (*file, "md"),
        _ => return Err(malformed()),
    };
    let expected = format!(".{extension}");
    let stem = file.strip_suffix(&expected).ok_or_else(|| PackError {
        file: path.to_owned(),
        field: String::new(),
        failure: PackFailure::Syntax {
            message: "the pack file extension must match its kind".to_owned(),
        },
    })?;
    if stem.is_empty() || path.contains("..") {
        return Err(malformed());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(files: Vec<(&str, &str)>) -> Result<RawPack, PackError> {
        RawPack::try_new(
            files
                .into_iter()
                .map(|(path, text)| (path.to_owned(), text.to_owned()))
                .collect(),
        )
    }

    #[test]
    fn raw_pack_accepts_the_four_kinds_and_sorts_the_manifest() {
        let pack = pack(vec![
            ("facts/han_ranges.toml", "[meta]\nname = \"han_ranges\"\n"),
            (
                "rules/c1-character/C1-001.character.zero-width-space.toml",
                "id = \"C1-001.character.zero-width-space\"\n",
            ),
            ("profiles/popup_zh_plain.toml", "id = \"popup_zh_plain\"\n"),
            ("agents/repo-prose.md", "# 代理定义\n"),
        ])
        .unwrap_or_else(|error| panic!("legal manifest must load: {error}"));
        let paths: Vec<&str> = pack.files().iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(
            paths,
            [
                "agents/repo-prose.md",
                "facts/han_ranges.toml",
                "profiles/popup_zh_plain.toml",
                "rules/c1-character/C1-001.character.zero-width-space.toml",
            ],
            "the manifest sorts by path regardless of input order"
        );
    }

    #[test]
    fn raw_pack_rejects_paths_outside_the_four_kinds() {
        for path in [
            "rules/C1-001.character.x.toml",
            "facts/group/name.toml",
            "profiles/a/b.toml",
            "agents/def/repo-prose.md",
            "standards/registry.toml",
            "rules/c1-character/x.txt",
            "agents/repo-prose.toml",
            "agents/repo-prose.txt",
        ] {
            let error = pack(vec![(path, "x")])
                .err()
                .unwrap_or_else(|| panic!("{path} must be rejected"));
            assert!(
                matches!(error.failure, PackFailure::Syntax { .. }),
                "{path}"
            );
        }
    }

    #[test]
    fn raw_pack_rejects_empty_stems_and_traversal_segments() {
        assert!(pack(vec![("facts/.toml", "x")]).is_err());
        assert!(pack(vec![("facts/../profiles/a.toml", "x")]).is_err());
        assert!(
            pack(vec![("facts/　.toml", "x")]).is_ok(),
            "non-ascii stems are legal; identity checks live in the next stage"
        );
    }

    #[test]
    fn raw_pack_enforces_the_file_budget_before_any_parsing() {
        let big = "x".repeat(MAX_FILE_BYTES + 1);
        let error = pack(vec![("facts/big.toml", &big)])
            .err()
            .unwrap_or_else(|| panic!("over-budget file must be rejected"));
        assert!(matches!(
            error.failure,
            PackFailure::Budget {
                limit: MAX_FILE_BYTES,
                ..
            }
        ));
        assert!(error.to_string().contains("facts/big.toml"));
    }

    #[test]
    fn raw_pack_enforces_the_total_budget_across_files() {
        let chunk = "x".repeat(MAX_FILE_BYTES);
        let files = (0..40)
            .map(|index| (format!("facts/unit-{index}.toml"), chunk.clone()))
            .collect::<Vec<_>>();
        let error = RawPack::try_new(files)
            .err()
            .unwrap_or_else(|| panic!("over-budget pack must be rejected"));
        assert!(matches!(
            error.failure,
            PackFailure::Budget {
                limit: MAX_TOTAL_BYTES,
                ..
            }
        ));
    }

    #[test]
    fn raw_pack_rejects_duplicate_paths() {
        let error = pack(vec![("facts/a.toml", "1"), ("facts/a.toml", "2")])
            .err()
            .unwrap_or_else(|| panic!("duplicate path must be rejected"));
        assert!(matches!(error.failure, PackFailure::Duplicate));
    }
}
