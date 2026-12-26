//! 更新清单：模型、清单版本校验矩阵、版本比较与按架构选包。
//!
//! 校验矩阵（清单版本号为 1）：版本必须可按语义化版本
//! 解析；稳定通道必须含本机编译目标的平台条目；每条目必含直链地址、字节数与内容
//! 哈希：哈希为 64 位十六进制小写，直链仅接受加密超文本传输（HTTPS）——信任根是静态站点
//! 托管的传输层安全（TLS）。缺字段或类型不符、未知清单版本、不可解析的响应体都按
//! 清单失败处理；未知字段一律忽略（同一清单版本内的前向兼容）。

use std::collections::BTreeMap;

use semver::Version;
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Artifact {
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateManifest {
    version: Version,
    artifacts: BTreeMap<String, Artifact>,
}

impl UpdateManifest {
    pub fn version(&self) -> &Version {
        &self.version
    }

    pub fn into_version(self) -> Version {
        self.version
    }

    pub fn artifact(&self, arch: &str) -> Option<&Artifact> {
        self.artifacts.get(arch)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestError {
    Unparsable,
    UnknownSchema(u32),
    Invalid,
}

#[derive(Debug, Deserialize)]
struct ManifestDoc {
    schema: Option<u32>,
    version: Option<String>,
    channels: Option<ChannelsDoc>,
}

#[derive(Debug, Deserialize)]
struct ChannelsDoc {
    stable: Option<BTreeMap<String, ArtifactDoc>>,
}

#[derive(Debug, Deserialize)]
struct ArtifactDoc {
    url: Option<String>,
    size: Option<u64>,
    sha256: Option<String>,
}

pub fn current_version() -> Version {
    match Version::parse(env!("CARGO_PKG_VERSION")) {
        Ok(version) => version,
        Err(_) => Version::new(0, 0, 0),
    }
}

pub fn current_arch() -> &'static str {
    if cfg!(target_os = "macos") {
        if cfg!(target_arch = "aarch64") {
            ARM_DARWIN
        } else {
            X64_DARWIN
        }
    } else if cfg!(target_os = "windows") {
        X64_WINDOWS
    } else if cfg!(target_os = "linux") {
        X64_LINUX
    } else {
        UNSUPPORTED_ARCH
    }
}

const ARM_DARWIN: &str = "aarch64-apple-darwin";
const X64_DARWIN: &str = "x86_64-apple-darwin";
const X64_WINDOWS: &str = "x86_64-pc-windows-msvc";
const X64_LINUX: &str = "x86_64-unknown-linux-gnu";
const UNSUPPORTED_ARCH: &str = "";

pub fn is_newer(candidate: &Version, current: &Version) -> bool {
    candidate > current
}

pub fn parse(body: &str) -> Result<UpdateManifest, ManifestError> {
    let doc: ManifestDoc = serde_json::from_str(body).map_err(|_| ManifestError::Unparsable)?;
    match doc.schema {
        Some(1) => {}
        Some(other) => return Err(ManifestError::UnknownSchema(other)),
        None => return Err(ManifestError::Invalid),
    }
    let version = doc
        .version
        .as_deref()
        .and_then(|v| Version::parse(v).ok())
        .ok_or(ManifestError::Invalid)?;
    let stable = doc
        .channels
        .and_then(|c| c.stable)
        .ok_or(ManifestError::Invalid)?;
    let mut artifacts = BTreeMap::new();
    for (arch, entry) in stable {
        if arch.is_empty() {
            return Err(ManifestError::Invalid);
        }
        let url = entry.url.ok_or(ManifestError::Invalid)?;
        let size = entry.size.ok_or(ManifestError::Invalid)?;
        let sha256 = entry.sha256.ok_or(ManifestError::Invalid)?;
        if !url.starts_with("https://") || !is_sha256(&sha256) {
            return Err(ManifestError::Invalid);
        }
        artifacts.insert(arch, Artifact { url, size, sha256 });
    }
    if !artifacts.contains_key(current_arch()) {
        return Err(ManifestError::Invalid);
    }
    Ok(UpdateManifest { version, artifacts })
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const SHA_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const SHA_C: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
    const SHA_D: &str = "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd";

    fn body(schema: &str, version: &str, arm: &str, x64: &str) -> String {
        format!(
            r#"{{"schema":{schema},"version":"{version}","channels":{{"stable":{{"aarch64-apple-darwin":{{{arm}}},"x86_64-apple-darwin":{{{x64}}},"x86_64-pc-windows-msvc":{{{windows}}},"x86_64-unknown-linux-gnu":{{{linux}}}}}}}}}"#,
            windows = artifact("https://p/w.zip", 3, SHA_C),
            linux = artifact("https://p/l.zip", 4, SHA_D),
        )
    }

    fn artifact(url: &str, size: u64, sha256: &str) -> String {
        format!(r#""url":"{url}","size":{size},"sha256":"{sha256}""#)
    }

    fn pair_body(arm: &str, x64: &str) -> String {
        format!(
            r#"{{"schema":1,"version":"0.2.0","channels":{{"stable":{{"aarch64-apple-darwin":{{{arm}}},"x86_64-apple-darwin":{{{x64}}}}}}}}}"#
        )
    }

    fn valid_artifact() -> String {
        artifact("https://pages.example/arm.zip", 15_230_000, SHA_A)
    }

    fn parsed(body_text: &str) -> UpdateManifest {
        parse(body_text).expect("test body must validate")
    }

    #[test]
    fn valid_manifest_parses_with_its_version_and_artifact() {
        let text = r#"{
  "schema": 1,
  "version": "0.2.0",
  "channels": { "stable": {
    "aarch64-apple-darwin": { "url": "https://p/a.zip", "size": 1, "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" },
    "x86_64-apple-darwin": { "url": "https://p/x.zip", "size": 2, "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb" },
    "x86_64-pc-windows-msvc": { "url": "https://p/w.zip", "size": 3, "sha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc" },
    "x86_64-unknown-linux-gnu": { "url": "https://p/l.zip", "size": 4, "sha256": "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd" }
  } }
}"#;
        let manifest = parsed(text);
        assert_eq!(manifest.version().to_string(), "0.2.0");
        let (url, size, sha) = match current_arch() {
            ARM_DARWIN => ("https://p/a.zip", 1, SHA_A),
            X64_DARWIN => ("https://p/x.zip", 2, SHA_B),
            X64_WINDOWS => ("https://p/w.zip", 3, SHA_C),
            X64_LINUX => ("https://p/l.zip", 4, SHA_D),
            _ => ("", 0, ""),
        };
        let entry = manifest.artifact(current_arch()).expect("host entry");
        assert_eq!(entry.url, url);
        assert_eq!(entry.size, size);
        assert_eq!(entry.sha256, sha);
    }

    #[test]
    fn unknown_fields_are_ignored_for_forward_compatibility() {
        let text = r#"{
  "schema": 1,
  "version": "0.2.0",
  "future_top_level": { "anything": true },
  "channels": { "stable": {
    "aarch64-apple-darwin": { "url": "https://p/a.zip", "size": 1, "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "dmg_url": "https://p/a.dmg", "future": null },
    "x86_64-apple-darwin": { "url": "https://p/x.zip", "size": 2, "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb" },
    "x86_64-pc-windows-msvc": { "url": "https://p/w.zip", "size": 3, "sha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc" },
    "x86_64-unknown-linux-gnu": { "url": "https://p/l.zip", "size": 4, "sha256": "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd" }
  } }
}"#;
        let manifest = parse(text).expect("unknown fields must be ignored");
        assert_eq!(manifest.version().to_string(), "0.2.0");
        assert!(manifest.artifact(current_arch()).is_some());
    }

    #[test]
    fn legacy_manifest_still_parses_on_its_home_platform() {
        let text = pair_body(&valid_artifact(), &artifact("https://p/x.zip", 2, SHA_B));
        if cfg!(target_os = "macos") {
            parsed(&text);
        } else {
            assert_eq!(
                parse(&text),
                Err(ManifestError::Invalid),
                "a manifest without the host platform key must be rejected"
            );
        }
    }

    #[test]
    fn windows_entry_keeps_the_darwin_pair_intact_for_old_clients() {
        let text = body(
            "1",
            "0.2.0",
            &valid_artifact(),
            &artifact("https://p/x.zip", 2, SHA_B),
        );
        let manifest = parsed(&text);
        assert!(
            manifest.artifact(ARM_DARWIN).is_some() && manifest.artifact(X64_DARWIN).is_some(),
            "the deployed darwin pair must survive the windows extension: old parsers accept \
             exactly the bodies that validate entry-by-entry and still carry both darwin keys"
        );
        assert!(manifest.artifact(X64_WINDOWS).is_some());
        assert!(manifest.artifact(current_arch()).is_some(), "host entry");
    }

    #[test]
    fn unknown_schema_is_fail_closed() {
        for schema in ["2", "0", "99"] {
            let text = body(
                schema,
                "0.2.0",
                &valid_artifact(),
                &artifact("https://p/x.zip", 2, SHA_B),
            );
            assert!(
                matches!(parse(&text), Err(ManifestError::UnknownSchema(n)) if n.to_string() == schema),
                "schema {schema} must be rejected without parsing further"
            );
        }
    }

    #[test]
    fn unparsable_body_is_rejected() {
        for text in ["", "not json", "[]", r#"{"schema":"1"}"#] {
            assert_eq!(parse(text), Err(ManifestError::Unparsable), "text: {text}");
        }
    }

    #[test]
    fn version_must_be_a_semver_triple() {
        for version in ["", "0.2", "v0.2.0", "0.2.x"] {
            let text = body(
                "1",
                version,
                &valid_artifact(),
                &artifact("https://p/x.zip", 2, SHA_B),
            );
            assert_eq!(
                parse(&text),
                Err(ManifestError::Invalid),
                "version: {version}"
            );
        }
    }

    #[test]
    fn platform_key_is_required_by_the_matrix() {
        let entries = [
            (ARM_DARWIN, artifact("https://p/a.zip", 1, SHA_A)),
            (X64_DARWIN, artifact("https://p/x.zip", 2, SHA_B)),
            (X64_WINDOWS, artifact("https://p/w.zip", 3, SHA_C)),
        ];
        let rest: Vec<String> = entries
            .iter()
            .filter(|(key, _)| *key != current_arch())
            .map(|(key, entry)| format!(r#""{key}":{{{entry}}}"#))
            .collect();
        let text = format!(
            r#"{{"schema":1,"version":"0.2.0","channels":{{"stable":{{{}}}}}}}"#,
            rest.join(",")
        );
        assert_eq!(
            parse(&text),
            Err(ManifestError::Invalid),
            "entries for other platforms must not cover a missing host key"
        );

        let no_channels = r#"{"schema":1,"version":"0.2.0"}"#;
        assert_eq!(parse(no_channels), Err(ManifestError::Invalid));

        let empty_stable = r#"{"schema":1,"version":"0.2.0","channels":{"stable":{}}}"#;
        assert_eq!(parse(empty_stable), Err(ManifestError::Invalid));
    }

    #[test]
    fn an_empty_platform_key_is_rejected_on_every_host() {
        let entries: Vec<String> = [
            ("", artifact("https://p/e.zip", 4, SHA_A)),
            (ARM_DARWIN, artifact("https://p/a.zip", 1, SHA_A)),
            (X64_DARWIN, artifact("https://p/x.zip", 2, SHA_B)),
            (X64_WINDOWS, artifact("https://p/w.zip", 3, SHA_C)),
        ]
        .into_iter()
        .map(|(key, entry)| format!(r#""{key}":{{{entry}}}"#))
        .collect();
        let text = format!(
            r#"{{"schema":1,"version":"0.2.0","channels":{{"stable":{{{}}}}}}}"#,
            entries.join(",")
        );
        assert_eq!(
            parse(&text),
            Err(ManifestError::Invalid),
            "an empty key must not turn the matrix green on hosts whose own key is empty"
        );
    }

    #[test]
    fn artifact_fields_follow_the_matrix() {
        let missing_url = body("1", "0.2.0", r##""size":1,"sha256":"""##, r#""size":2"#);
        assert_eq!(parse(&missing_url), Err(ManifestError::Invalid));

        let missing_size = body(
            "1",
            "0.2.0",
            &format!(r##""url":"https://p/a.zip","sha256":"{SHA_A}""##),
            r#""url":"https://p/x.zip""#,
        );
        assert_eq!(parse(&missing_size), Err(ManifestError::Invalid));

        let missing_sha = body(
            "1",
            "0.2.0",
            r#""url":"https://p/a.zip","size":1"#,
            r#""url":"https://p/x.zip""#,
        );
        assert_eq!(parse(&missing_sha), Err(ManifestError::Invalid));

        let wrong_type = body(
            "1",
            "0.2.0",
            &artifact("https://p/a.zip", 15_230_000, SHA_A),
            r##""url":"https://p/x.zip","size":"many","sha256":"""##,
        );
        assert_eq!(parse(&wrong_type), Err(ManifestError::Unparsable));
    }

    #[test]
    fn artifact_url_must_be_https() {
        let text = body(
            "1",
            "0.2.0",
            &artifact("http://pages.example/arm.zip", 1, SHA_A),
            &artifact("https://p/x.zip", 2, SHA_B),
        );
        assert_eq!(parse(&text), Err(ManifestError::Invalid));
    }

    #[test]
    fn sha256_must_be_64_lowercase_hex() {
        for sha in [
            "aaa",
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz",
        ] {
            let text = body(
                "1",
                "0.2.0",
                &artifact("https://p/a.zip", 1, sha),
                &artifact("https://p/x.zip", 2, SHA_B),
            );
            assert_eq!(parse(&text), Err(ManifestError::Invalid), "sha: {sha}");
        }
    }

    #[test]
    fn is_newer_follows_semver_precedence() {
        let current = Version::new(0, 1, 0);
        assert!(is_newer(
            &Version::parse("0.2.0").expect("literal semver"),
            &current
        ));
        assert!(is_newer(
            &Version::parse("0.1.1").expect("literal semver"),
            &current
        ));
        assert!(!is_newer(&current, &current), "equal is not newer");
        assert!(
            !is_newer(&Version::parse("0.0.9").expect("literal semver"), &current),
            "lower is not newer"
        );
        assert!(
            is_newer(
                &Version::parse("0.1.1-rc.1").expect("literal semver"),
                &current
            ),
            "prerelease of a higher triple outranks the lower triple"
        );
        assert!(
            !is_newer(
                &Version::parse("0.1.0-rc.1").expect("literal semver"),
                &current
            ),
            "a prerelease of the same triple ranks below the release"
        );
        assert!(
            is_newer(
                &Version::parse("0.1.0+build.2").expect("literal semver"),
                &current
            ),
            "the semver crate's total order breaks precedence ties on build metadata"
        );
    }

    #[test]
    fn current_arch_is_the_compiled_platform_triple() {
        if cfg!(target_os = "macos") {
            let expected = if cfg!(target_arch = "aarch64") {
                ARM_DARWIN
            } else {
                X64_DARWIN
            };
            assert_eq!(
                current_arch(),
                expected,
                "the macos leg keys the darwin manifest by the compiled arch"
            );
        } else if cfg!(target_os = "windows") {
            assert_eq!(
                current_arch(),
                X64_WINDOWS,
                "the windows leg keys the windows manifest"
            );
        } else if cfg!(target_os = "linux") {
            assert_eq!(
                current_arch(),
                X64_LINUX,
                "the linux leg keys the linux manifest"
            );
        } else {
            assert_eq!(
                current_arch(),
                UNSUPPORTED_ARCH,
                "hosts without a release channel must not misreport a triple"
            );
        }
    }

    #[test]
    fn current_version_matches_the_cargo_package_version() {
        let parsed = Version::parse(env!("CARGO_PKG_VERSION"));
        assert_eq!(
            current_version(),
            parsed.expect("cargo package version is valid semver"),
            "the fallback branch of current_version must stay unreachable"
        );
    }
}
