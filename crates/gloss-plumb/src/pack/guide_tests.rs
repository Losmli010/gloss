//! 装载链的引导覆盖夹具（工作包 3.6）：进弹窗档案语义通道的规则缺引导段
//! 即拒绝装载——判据按设计 5.7 的弹窗门槛钉在推荐性国标一档上（机械通道
//! 收两类，其余进语义通道），只报点名与试验点名同受覆盖，仓库侧档案不判；
//! 非法样本从合法夹具上裁出，判据只看类型化错误与读回面，不碰内部状态。

use super::tests::{PROFILE_ZH, RULE_CHARS, legal_files};
use super::*;

fn guideless() -> String {
    let (head, _) = RULE_CHARS
        .split_once("\n\n[guide]")
        .unwrap_or_else(|| panic!("the fixture rule must carry a guide to strip"));
    head.to_owned()
}

#[test]
fn popup_semantic_channel_refuses_a_rule_without_a_guide() {
    let semantic = guideless().replace("authority = \"B\"", "authority = \"C\"");
    let mut files = legal_files();
    files.retain(|(path, _)| path != "rules/c1-character/C1-001.character.compat-zero.toml");
    files.push((
        "rules/c1-character/C1-001.character.compat-zero.toml".to_owned(),
        semantic,
    ));
    let error = load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}")))
        .err()
        .unwrap_or_else(|| panic!("a guideless semantic rule must be refused"));
    assert!(matches!(error.failure, PackFailure::GuideMissing { .. }));
    assert_eq!(error.field, "guide");
}

#[test]
fn popup_mechanical_channel_rules_load_without_a_guide() {
    let mechanical = guideless();
    let mut files = legal_files();
    files.retain(|(path, _)| path != "rules/c1-character/C1-001.character.compat-zero.toml");
    files.push((
        "rules/c1-character/C1-001.character.compat-zero.toml".to_owned(),
        mechanical,
    ));
    assert!(
        load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}"))).is_ok(),
        "a threshold-eligible fixable rule never reaches the model, so no guide is due"
    );
}

#[test]
fn popup_profiles_demand_guides_from_advised_and_trial_rules_too() {
    let advised = PROFILE_ZH
        .replace("popup_zh_plain", "popup_advised")
        .replace(
            "[budget]",
            "[advises]\n\"C1-001.character.compat-zero\" = \"引号四条同款：只报点名\"\n\n[budget]",
        );
    let mut files = legal_files();
    files.retain(|(path, _)| path != "rules/c1-character/C1-001.character.compat-zero.toml");
    files.push((
        "rules/c1-character/C1-001.character.compat-zero.toml".to_owned(),
        guideless(),
    ));
    files.push(("profiles/popup_advised.toml".to_owned(), advised));
    let error = load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}")))
        .err()
        .unwrap_or_else(|| panic!("an advised guideless rule must be refused"));
    assert!(matches!(error.failure, PackFailure::GuideMissing { .. }));
    let trial = guideless()
        .replace("status = \"active\"", "status = \"trial\"")
        .replace("auto_fixable = true", "auto_fixable = false");
    let enables = PROFILE_ZH.replace("popup_zh_plain", "popup_trial").replace(
        "[budget]",
        "[enables]\n\"C1-001.character.compat-zero\" = \"试验规则在专用档案点名\"\n\n[budget]",
    );
    let mut files = legal_files();
    files.retain(|(path, _)| path != "profiles/popup_zh_plain.toml");
    files.retain(|(path, _)| path != "rules/c1-character/C1-001.character.compat-zero.toml");
    files.push((
        "rules/c1-character/C1-001.character.compat-zero.toml".to_owned(),
        trial,
    ));
    files.push(("profiles/popup_trial.toml".to_owned(), enables));
    let error = load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}")))
        .err()
        .unwrap_or_else(|| panic!("a trial guideless rule must be refused"));
    assert!(matches!(error.failure, PackFailure::GuideMissing { .. }));
}

#[test]
fn non_popup_profiles_do_not_demand_guides() {
    let repo = PROFILE_ZH
        .to_owned()
        .replace("popup_zh_plain", "repo_zh_plain")
        .replace(
            "auto_apply_min_authority = \"B\"",
            "auto_apply_min_authority = \"off\"",
        );
    let mut files = legal_files();
    files.pop();
    files.retain(|(path, _)| path != "rules/c1-character/C1-001.character.compat-zero.toml");
    files.push((
        "rules/c1-character/C1-001.character.compat-zero.toml".to_owned(),
        guideless().replace("authority = \"B\"", "authority = \"C\""),
    ));
    files.push(("profiles/repo_zh_plain.toml".to_owned(), repo));
    assert!(
        load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}"))).is_ok(),
        "the guide coverage gate is scoped to the popup profiles"
    );
}

#[test]
fn a_guide_with_an_empty_action_is_refused() {
    let empty = RULE_CHARS.replace(
        "action_zh = \"把这个兼容汉字写作统一汉字区的对应字形。\"",
        "action_zh = \" \"",
    );
    let mut files = legal_files();
    files.retain(|(path, _)| path != "rules/c1-character/C1-001.character.compat-zero.toml");
    files.push((
        "rules/c1-character/C1-001.character.compat-zero.toml".to_owned(),
        empty,
    ));
    let error = load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}")))
        .err()
        .unwrap_or_else(|| panic!("an empty guide action must be refused"));
    assert_eq!(error.field, "guide");
}
