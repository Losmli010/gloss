//! 装载链的测试装配：类型状态链每一步的合法与非法样本、嵌入面与全链端到
//! 端。夹具全部内联——规范包没有入库数据（规则、事实表与档案随迁入批次落
//! 位），样本串即事实源；判据只看类型化错误与读回面，不碰内部状态。

use super::*;

const FACT_HAN: &str = "kind = \"han_ranges\"\n\n[meta]\nname = \"han_ranges\"\ntitle = \"汉字区段\"\n\n[[ranges]]\nstart = 0x3400\nend = 0x4DBF\n\n[[ranges]]\nstart = 0x4E00\nend = 0x9FFF\n";

const FACT_CURLY: &str = "kind = \"curly_pair\"\nopen = '“'\nclose = '”'\n\n[meta]\nname = \"curly_pair\"\ntitle = \"弯引号对\"\n";

const FACT_BRACKETS: &str = "kind = \"bracket_pairs\"\n\n[meta]\nname = \"bracket_pairs\"\ntitle = \"括号对\"\n\n[[pairs]]\nopen = '（'\nclose = '）'\n";

const FACT_UNITS: &str = "kind = \"units\"\nsymbols = [\"GB\", \"kg\", \"km\"]\n\n[meta]\nname = \"units\"\ntitle = \"单位符号\"\n";

const FACT_TERMS: &str = "kind = \"terms\"\n\n[meta]\nname = \"bare_terms\"\ntitle = \"裸词登记面\"\n\n[mappings]\n\"JSON\" = \"译名不通行的通行词\"\n";

const FACT_COMPAT: &str = "kind = \"chars\"\n\n[meta]\nname = \"compat_chars\"\ntitle = \"兼容汉字\"\n\n[mappings]\n\"\\uF91D\" = \"欄\"\n";

const FACT_SENTENCE_FINALS: &str = "kind = \"char_sets\"\n\n[meta]\nname = \"sentence_finals\"\ntitle = \"句末标点面\"\n\n[faces]\nfinals = \"。！？.!?\"\n";

const FACT_DASH: &str = "kind = \"char_sets\"\n\n[meta]\nname = \"dash_ellipsis\"\ntitle = \"破折号省略号家族\"\n\n[faces]\nfamily = \"—–…\"\n";

pub(super) const RULE_CHARS: &str = "id = \"C1-001.character.compat-zero\"\nversion = 1\nname = \"兼容码位归一\"\ncategory = \"character\"\ntargets = [\"zh\"]\nscope = \"field\"\nstatus = \"active\"\nseverity = \"error\"\nauthority = \"B\"\nconfidence = 98\nauto_fixable = true\n\n[match]\nkind = \"chars\"\ntable = \"compat_chars\"\n\n[guide]\naction_zh = \"把这个兼容汉字写作统一汉字区的对应字形。\"\naction_en = \"Write the compatibility ideograph as its unified-ideograph counterpart.\"\n";

pub(super) const PROFILE_ZH: &str = "id = \"popup_zh_plain\"\ntitle = \"弹窗产物（目标中文，纯文本字段）\"\ntarget = \"zh\"\nscopes = [\"field\"]\nauto_apply_min_authority = \"B\"\n\n[budget]\nmax_rounds = 4\nmax_chars = 65536\n";

pub(super) const AGENT_DEF: &str = "# 代理定义\n\n按四步修复仓库散文。\n";

pub(super) fn legal_files() -> Vec<(String, String)> {
    [
        ("facts/han_ranges.toml", FACT_HAN),
        ("facts/curly_pair.toml", FACT_CURLY),
        ("facts/bracket_pairs.toml", FACT_BRACKETS),
        ("facts/units.toml", FACT_UNITS),
        ("facts/bare_terms.toml", FACT_TERMS),
        ("facts/compat_chars.toml", FACT_COMPAT),
        ("facts/sentence_finals.toml", FACT_SENTENCE_FINALS),
        ("facts/dash_ellipsis.toml", FACT_DASH),
        ("agents/repo-prose.md", AGENT_DEF),
        (
            "rules/c1-character/C1-001.character.compat-zero.toml",
            RULE_CHARS,
        ),
        ("profiles/popup_zh_plain.toml", PROFILE_ZH),
    ]
    .into_iter()
    .map(|(path, text)| (path.to_owned(), text.to_owned()))
    .collect()
}

pub(super) fn compiled(files: Vec<(String, String)>) -> CompiledPack {
    load(RawPack::try_new(files).unwrap_or_else(|error| panic!("legal fixture: {error}")))
        .unwrap_or_else(|error| panic!("legal fixture must compile: {error}"))
}

#[test]
fn raw_stage_accepts_legal_manifest_and_rejects_budget() {
    let raw = RawPack::try_new(legal_files())
        .unwrap_or_else(|error| panic!("legal manifest must load: {error}"));
    assert_eq!(raw.files().len(), 11);
    let over = "x".repeat(super::raw::MAX_FILE_BYTES + 1);
    let error = RawPack::try_new(vec![("facts/big.toml".to_owned(), over)])
        .err()
        .unwrap_or_else(|| panic!("over-budget file must be rejected"));
    assert!(matches!(error.failure, PackFailure::Budget { .. }));
}

#[test]
fn parse_stage_accepts_legal_files_and_rejects_unknown_fields() {
    let parsed = parse::parse(
        RawPack::try_new(legal_files()).unwrap_or_else(|error| panic!("legal fixture: {error}")),
    )
    .unwrap_or_else(|error| panic!("legal files must parse: {error}"));
    assert_eq!(parsed.rules.len(), 1);
    assert_eq!(parsed.facts.len(), 8);
    assert_eq!(parsed.profiles.len(), 1);
    let mut files = legal_files();
    files.push((
        "rules/c1-character/C1-002.character.extra.toml".to_owned(),
        format!("{RULE_CHARS}extra_field = 1\n")
            .replace("C1-001.character.compat-zero", "C1-002.character.extra"),
    ));
    let error =
        parse::parse(RawPack::try_new(files).unwrap_or_else(|error| panic!("fixture: {error}")))
            .err()
            .unwrap_or_else(|| panic!("unknown field must be rejected"));
    assert_eq!(error.failure, PackFailure::UnknownField);
    assert_eq!(error.field, "extra_field");
    assert!(error.file.ends_with("C1-002.character.extra.toml"));
}

#[test]
fn parse_stage_rejects_identity_and_vocabulary_breaks() {
    let mut files = legal_files();
    files.push((
        "rules/c1-character/C2-099.punctuation.misplaced.toml".to_owned(),
        RULE_CHARS.to_owned(),
    ));
    let error =
        parse::parse(RawPack::try_new(files).unwrap_or_else(|error| panic!("fixture: {error}")))
            .err()
            .unwrap_or_else(|| panic!("mismatched identity must be rejected"));
    assert!(matches!(error.failure, PackFailure::Identity { .. }));
}

#[test]
fn validate_stage_rejects_dangling_forbids_and_cross_group_files() {
    let mut files = legal_files();
    files.push((
        "rules/c1-character/C1-002.character.dangling.toml".to_owned(),
        format!("{RULE_CHARS}\n[constraints]\nforbids = [\"C9-999.x.y\"]\n")
            .replace("C1-001.character.compat-zero", "C1-002.character.dangling"),
    ));
    let error = load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}")))
        .err()
        .unwrap_or_else(|| panic!("dangling forbid must be rejected"));
    assert!(matches!(error.failure, PackFailure::DanglingRule { .. }));
    let mut files = legal_files();
    files.retain(|(path, _)| path != "rules/c1-character/C1-001.character.compat-zero.toml");
    files.push((
        "rules/c2-punctuation/C1-001.character.compat-zero.toml".to_owned(),
        RULE_CHARS.to_owned(),
    ));
    let error = load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}")))
        .err()
        .unwrap_or_else(|| panic!("cross-group file must be rejected"));
    assert!(matches!(error.failure, PackFailure::GroupDirectory { .. }));
}

#[test]
fn profile_file_identity_must_match_its_name() {
    let mut files = legal_files();
    files.pop();
    files.push((
        "profiles/popup_en_plain.toml".to_owned(),
        PROFILE_ZH.to_owned(),
    ));
    let error = load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}")))
        .err()
        .unwrap_or_else(|| panic!("identity must be rejected"));
    assert!(matches!(error.failure, PackFailure::Identity { .. }));
}

#[test]
fn validate_stage_rejects_cyclic_mappings() {
    let cyclic = "kind = \"terms\"\n\n[meta]\nname = \"alias_terms\"\n\n[mappings]\n\"甲\" = \"乙\"\n\"乙\" = \"甲\"\n";
    let mut files = legal_files();
    files.push(("facts/alias_terms.toml".to_owned(), cyclic.to_owned()));
    let error = load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}")))
        .err()
        .unwrap_or_else(|| panic!("a cyclic mapping must be rejected"));
    assert!(matches!(error.failure, PackFailure::CyclicMapping { .. }));
}

#[test]
fn compile_stage_requires_each_sheet_face_exactly_once() {
    let mut files = legal_files();
    files.retain(|(path, _)| path != "facts/units.toml");
    let error = load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}")))
        .err()
        .unwrap_or_else(|| panic!("missing face must be rejected"));
    assert!(matches!(
        error.failure,
        PackFailure::FaceCount { count: 0, .. }
    ));
    let mut files = legal_files();
    files.push((
        "facts/units_b.toml".to_owned(),
        FACT_UNITS
            .to_owned()
            .replace("name = \"units\"", "name = \"units_b\""),
    ));
    let error = load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}")))
        .err()
        .unwrap_or_else(|| panic!("duplicated face must be rejected"));
    assert!(matches!(
        error.failure,
        PackFailure::FaceCount { count: 2, .. }
    ));
}

#[test]
fn compile_stage_refuses_lookaround_patterns_through_the_linear_gate() {
    let pattern = "id = \"C2-001.punctuation.lookaround-x\"\nversion = 1\nname = \"环视不进包\"\ncategory = \"punctuation\"\ntargets = [\"zh\"]\nscope = \"field\"\nstatus = \"active\"\nseverity = \"error\"\nauthority = \"B\"\nconfidence = 95\nauto_fixable = false\n\n[match]\nkind = \"pattern\"\npattern = \"(?<!\\\\d),\"\n";
    let mut files = legal_files();
    files.pop();
    files.pop();
    files.push((
        "rules/c2-punctuation/C2-001.punctuation.lookaround-x.toml".to_owned(),
        pattern.to_owned(),
    ));
    files.push((
        "profiles/popup_zh_plain.toml".to_owned(),
        PROFILE_ZH.to_owned(),
    ));
    let error = load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}")))
        .err()
        .unwrap_or_else(|| panic!("lookaround must be refused"));
    assert!(matches!(error.failure, PackFailure::Matcher { .. }));
}

#[test]
fn compiled_pack_carries_rules_profiles_sheets_agent_and_fingerprint() {
    let pack = compiled(legal_files());
    assert_eq!(pack.rules().len(), 1);
    let rule = &pack.rules()[0];
    assert_eq!(rule.rule.id().as_str(), "C1-001.character.compat-zero");
    assert!(rule.auto_fixable);
    let profile = &pack.profiles()[0];
    assert_eq!(profile.id.as_str(), "popup_zh_plain");
    assert_eq!(
        profile
            .enabled
            .iter()
            .map(|id| id.as_str())
            .collect::<Vec<_>>(),
        vec!["C1-001.character.compat-zero"],
        "the enablement face names the zh field rule"
    );
    assert!(pack.sheets().is_han('泽'));
    assert!(pack.sheets().has_unit(&['k', 'g']));
    assert_eq!(
        pack.sentence_finals(),
        &['。', '！', '？', '.', '!', '?'],
        "the sentence-final face rides the compiled pack for the adapter"
    );
    assert_eq!(
        pack.sheets().han(),
        &[(0x3400, 0x4DBF), (0x4E00, 0x9FFF)],
        "the han sheet exposes its loaded range face"
    );
    let (path, text) = pack
        .agent_definition()
        .unwrap_or_else(|| panic!("the agent definition rides the compiled pack"));
    assert_eq!(path, "agents/repo-prose.md");
    assert_eq!(text, AGENT_DEF);
    let again = compiled(legal_files());
    assert_eq!(pack.fingerprint(), again.fingerprint());
}

#[test]
fn compiled_pack_drops_disabled_and_foreign_rules_from_the_face() {
    let mut files = legal_files();
    files.push((
        "rules/c1-character/C1-002.character.en-only.toml".to_owned(),
        RULE_CHARS
            .to_owned()
            .replace("C1-001.character.compat-zero", "C1-002.character.en-only")
            .replace("targets = [\"zh\"]", "targets = [\"en\"]"),
    ));
    files.push((
        "profiles/popup_en_plain.toml".to_owned(),
        PROFILE_ZH
            .to_owned()
            .replace("popup_zh_plain", "popup_en_plain")
            .replace("target = \"zh\"", "target = \"en\""),
    ));
    let pack = compiled(files);
    let en = pack
        .profiles()
        .iter()
        .find(|profile| profile.id.as_str() == "popup_en_plain")
        .unwrap_or_else(|| panic!("fixture profile must be present"));
    assert_eq!(
        en.enabled.iter().map(|id| id.as_str()).collect::<Vec<_>>(),
        vec!["C1-002.character.en-only"],
        "a rule outside the profile target stays out of the face"
    );
}

#[test]
fn confidence_below_the_review_line_cannot_be_fixable() {
    let low = RULE_CHARS
        .to_owned()
        .replace("confidence = 98", "confidence = 70");
    let mut files = legal_files();
    files.retain(|(path, _)| path != "rules/c1-character/C1-001.character.compat-zero.toml");
    files.push((
        "rules/c1-character/C1-001.character.compat-zero.toml".to_owned(),
        low,
    ));
    let error = load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}")))
        .err()
        .unwrap_or_else(|| panic!("a low-confidence fixable rule must be refused"));
    assert_eq!(
        error.failure,
        PackFailure::ConfidenceReview { confidence: 70 }
    );
    assert_eq!(error.field, "auto_fixable");
    let honest = RULE_CHARS
        .to_owned()
        .replace("confidence = 98", "confidence = 70")
        .replace("auto_fixable = true", "auto_fixable = false");
    let mut files = legal_files();
    files.retain(|(path, _)| path != "rules/c1-character/C1-001.character.compat-zero.toml");
    files.push((
        "rules/c1-character/C1-001.character.compat-zero.toml".to_owned(),
        honest,
    ));
    assert!(
        load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}"))).is_ok(),
        "the same rule at the same confidence loads once it stops claiming fixability"
    );
}

#[test]
fn profile_naming_a_rule_of_another_target_language_is_refused() {
    let strict = PROFILE_ZH
        .to_owned()
        .replace("popup_zh_plain", "strict_en")
        .replace("target = \"zh\"", "target = \"en\"")
        .replace(
            "[budget]",
            "[advises]\n\"C1-001.character.compat-zero\" = \"试验点名，缘由在册\"\n\n[budget]",
        );
    let mut files = legal_files();
    files.push(("profiles/strict_en.toml".to_owned(), strict));
    let error = load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}")))
        .err()
        .unwrap_or_else(|| panic!("a cross-target naming must be refused"));
    assert!(matches!(
        error.failure,
        PackFailure::ProfileRefusal {
            rule,
            reason: super::ProfileRefusal::TargetMismatch,
        } if rule.as_str() == "C1-001.character.compat-zero"
    ));
    assert_eq!(error.field, "advises");
}

#[test]
fn profile_naming_a_rule_outside_its_scopes_is_refused() {
    let document = PROFILE_ZH
        .to_owned()
        .replace("popup_zh_plain", "doc_only")
        .replace("scopes = [\"field\"]", "scopes = [\"document\"]")
        .replace(
            "[budget]",
            "[advises]\n\"C1-001.character.compat-zero\" = \"试验点名，缘由在册\"\n\n[budget]",
        );
    let mut files = legal_files();
    files.push(("profiles/doc_only.toml".to_owned(), document));
    let error = load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}")))
        .err()
        .unwrap_or_else(|| panic!("a scope-mismatched naming must be refused"));
    assert!(matches!(
        error.failure,
        PackFailure::ProfileRefusal {
            reason: super::ProfileRefusal::ScopeMismatch,
            ..
        }
    ));
    assert_eq!(error.field, "advises");
}

#[test]
fn enable_list_naming_a_non_trial_rule_is_refused() {
    let eager = PROFILE_ZH
        .to_owned()
        .replace("popup_zh_plain", "eager")
        .replace(
            "[budget]",
            "[enables]\n\"C1-001.character.compat-zero\" = \"试验点名，缘由在册\"\n\n[budget]",
        );
    let mut files = legal_files();
    files.push(("profiles/eager.toml".to_owned(), eager));
    let error = load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}")))
        .err()
        .unwrap_or_else(|| panic!("enabling an active rule must be refused"));
    assert_eq!(
        error.failure,
        PackFailure::EnableNonTrial {
            rule: "C1-001.character.compat-zero".to_owned()
        }
    );
}

#[test]
fn a_targetless_profile_computes_its_face_across_both_targets() {
    let en_rule = RULE_CHARS
        .to_owned()
        .replace("C1-001.character.compat-zero", "C1-002.character.en-only")
        .replace("targets = [\"zh\"]", "targets = [\"en\"]");
    let mut files = legal_files();
    files.push((
        "rules/c1-character/C1-002.character.en-only.toml".to_owned(),
        en_rule,
    ));
    files.push((
        "profiles/any_target.toml".to_owned(),
        PROFILE_ZH
            .to_owned()
            .replace("popup_zh_plain", "any_target")
            .replace("target = \"zh\"\n", ""),
    ));
    let pack = compiled(files);
    let any = pack
        .profiles()
        .iter()
        .find(|profile| profile.id.as_str() == "any_target")
        .unwrap_or_else(|| panic!("fixture profile must be present"));
    let mut names: Vec<&str> = any.enabled.iter().map(|id| id.as_str()).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        ["C1-001.character.compat-zero", "C1-002.character.en-only"],
        "an absent target admits rules of both languages"
    );
    assert_eq!(any.target, None);
}

#[test]
fn a_targetless_profile_still_refuses_names_outside_its_scopes() {
    let document = PROFILE_ZH
        .to_owned()
        .replace("popup_zh_plain", "any_doc")
        .replace("target = \"zh\"\n", "")
        .replace("scopes = [\"field\"]", "scopes = [\"document\"]")
        .replace(
            "[budget]",
            "[advises]\n\"C1-001.character.compat-zero\" = \"试验点名，缘由在册\"\n\n[budget]",
        );
    let mut files = legal_files();
    files.push(("profiles/any_doc.toml".to_owned(), document));
    let error = load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}")))
        .err()
        .unwrap_or_else(|| panic!("a scope-mismatched naming must be refused"));
    assert!(matches!(
        error.failure,
        PackFailure::ProfileRefusal {
            reason: super::ProfileRefusal::ScopeMismatch,
            ..
        }
    ));
}

#[test]
fn profile_file_rejects_unknown_fields_with_the_field_named() {
    let mut files = legal_files();
    files.pop();
    files.push((
        "profiles/popup_zh_plain.toml".to_owned(),
        format!("{PROFILE_ZH}extra_field = 1\n"),
    ));
    let error = load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}")))
        .err()
        .unwrap_or_else(|| panic!("a profile unknown field must be rejected"));
    assert_eq!(error.failure, PackFailure::UnknownField);
    assert_eq!(error.field, "extra_field");
    assert!(error.file.ends_with("popup_zh_plain.toml"));
}

#[test]
fn a_rule_naming_an_unknown_guard_is_refused_until_the_roster_carries_it() {
    let guarded = RULE_CHARS
        .to_owned()
        .replace("auto_fixable = true", "auto_fixable = false")
        .replace(
            "[match]\nkind = \"chars\"\ntable = \"compat_chars\"",
            "[match]\nkind = \"pattern\"\npattern = \"，\"\nguard = \"absent-guard\"\n",
        );
    let mut files = legal_files();
    files.retain(|(path, _)| path != "rules/c1-character/C1-001.character.compat-zero.toml");
    files.push((
        "rules/c1-character/C1-001.character.compat-zero.toml".to_owned(),
        guarded,
    ));
    let error = load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}")))
        .err()
        .unwrap_or_else(|| panic!("an unknown guard must be refused"));
    assert!(matches!(error.failure, PackFailure::Matcher { .. }));
    assert_eq!(error.field, "match.pattern");
    assert!(
        error.to_string().contains("registry"),
        "the refusal names the empty roster as the cause"
    );
}

#[test]
fn embedded_pack_loads_with_the_shipped_fact_faces() {
    let pack = embedded().unwrap_or_else(|error| panic!("the shipped pack must load: {error}"));
    assert!(
        !pack.rules().is_empty(),
        "the shipped pack carries the sample rules until the migration batch lands"
    );
    assert!(
        !pack.profiles().is_empty(),
        "the shipped pack carries the sample profile until the migration batch lands"
    );
    assert_ne!(pack.fingerprint(), 0, "the digest folds the shipped files");
}
