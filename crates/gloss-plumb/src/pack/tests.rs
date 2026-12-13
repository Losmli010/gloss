//! 装载链的测试装配：类型状态链每一步的合法与非法样本、嵌入面与全链端到
//! 端。夹具全部内联——规范包没有入库数据（规则、事实表与档案随迁入批次落
//! 位），样本串即事实源；判据只看类型化错误与读回面，不碰内部状态。

use super::*;

const FACT_HAN: &str = "kind = \"han_ranges\"\n\n[meta]\nname = \"han_ranges\"\ntitle = \"汉字区段\"\n\n[[ranges]]\nstart = 0x3400\nend = 0x4DBF\n\n[[ranges]]\nstart = 0x4E00\nend = 0x9FFF\n";

const FACT_CURLY: &str = "kind = \"curly_pair\"\nopen = '“'\nclose = '”'\n\n[meta]\nname = \"curly_pair\"\ntitle = \"弯引号对\"\n";

const FACT_BRACKETS: &str = "kind = \"bracket_pairs\"\n\n[meta]\nname = \"bracket_pairs\"\ntitle = \"括号对\"\n\n[[pairs]]\nopen = '（'\nclose = '）'\n";

const FACT_UNITS: &str = "kind = \"units\"\nsymbols = [\"GB\", \"kg\", \"km\"]\n\n[meta]\nname = \"units\"\ntitle = \"单位符号\"\n";

const FACT_COMPAT: &str = "kind = \"chars\"\n\n[meta]\nname = \"compat_chars\"\ntitle = \"兼容汉字\"\n\n[mappings]\n\"\\uF91D\" = \"欄\"\n";

const RULE_CHARS: &str = "id = \"C1-001.character.compat-zero\"\nversion = 1\nname = \"兼容码位归一\"\ncategory = \"character\"\ntargets = [\"zh\"]\nscope = \"field\"\nstatus = \"active\"\nseverity = \"error\"\nauthority = \"B\"\nconfidence = 98\nauto_fixable = true\n\n[match]\nkind = \"chars\"\ntable = \"compat_chars\"\n";

const PROFILE_ZH: &str = "id = \"popup_zh_plain\"\ntitle = \"弹窗产物（目标中文，纯文本字段）\"\ntarget = \"zh\"\nscopes = [\"field\"]\nauto_apply_min_authority = \"B\"\n\n[budget]\nmax_rounds = 4\nmax_chars = 65536\n";

fn legal_files() -> Vec<(String, String)> {
    [
        ("facts/han_ranges.toml", FACT_HAN),
        ("facts/curly_pair.toml", FACT_CURLY),
        ("facts/bracket_pairs.toml", FACT_BRACKETS),
        ("facts/units.toml", FACT_UNITS),
        ("facts/compat_chars.toml", FACT_COMPAT),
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

fn compiled(files: Vec<(String, String)>) -> CompiledPack {
    load(RawPack::try_new(files).unwrap_or_else(|error| panic!("legal fixture: {error}")))
        .unwrap_or_else(|error| panic!("legal fixture must compile: {error}"))
}

#[test]
fn raw_stage_accepts_legal_manifest_and_rejects_budget() {
    let raw = RawPack::try_new(legal_files())
        .unwrap_or_else(|error| panic!("legal manifest must load: {error}"));
    assert_eq!(raw.files().len(), 7);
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
    assert_eq!(parsed.facts.len(), 5);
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
fn compiled_pack_carries_rules_profiles_sheets_and_fingerprint() {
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
fn embedded_pack_reports_the_unloaded_state_with_file_and_field() {
    match embedded() {
        Ok(_) => panic!("the shipped pack carries no fact faces yet"),
        Err(error) => {
            assert!(
                matches!(error.failure, PackFailure::FaceCount { .. }),
                "the empty pack is a missing-face defect: {error}"
            );
        }
    }
}
