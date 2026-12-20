//! 第一层（L1）进程内集成测试：弹窗五档案（批三·工作包 3.5）的启用面与
//! 只报面，加引导覆盖的出货包面（工作包 3.6）。嵌入包装载后按档案号断言启
//! 用面成员，判据是设计 5.7 的口径——目标语言与作用面相符的规则默认启用，
//! 三段清单只登记场景取舍；引号四条在弹窗档案降为只报；试验规则只在点名
//! 的档案生效；音标档不声明目标语言，两种目标的音标字段共用一份；标记档
//! 与纯文本档只差任务契约管得了的取舍。工作包 3.6 起加一条：四个字段档的
//! 语义通道并集恰八十条且每条引导中英齐全（机械资格两类除外，判据与装载
//! 门禁同口径、独立重写互为对照）。判据只看档案与已编译规则的公开读取面，
//! 不碰引擎内部状态。

use gloss_plumb::engine::{CompiledProfile, CompiledRule, TargetLang};
use gloss_plumb::r#match::Scope;
use gloss_plumb::pack::{self, CompiledPack};

#[allow(clippy::panic)]
fn shipped() -> &'static CompiledPack {
    static PACK: std::sync::OnceLock<CompiledPack> = std::sync::OnceLock::new();
    PACK.get_or_init(|| {
        pack::embedded()
            .unwrap_or_else(|error| panic!("嵌入包必须装载：{error}"))
            .clone()
    })
}

#[allow(clippy::panic)]
fn profile(id: &str) -> &'static CompiledProfile {
    let pack = shipped();
    pack.profiles()
        .iter()
        .find(|profile| profile.id.as_str() == id)
        .unwrap_or_else(|| panic!("档案 {id} 必须在包内"))
}

fn face(profile: &CompiledProfile) -> Vec<&str> {
    let mut names: Vec<&str> = profile
        .enabled
        .iter()
        .chain(profile.advised.iter())
        .map(|id| id.as_str())
        .collect();
    names.sort_unstable();
    names
}

fn in_face(profile: &CompiledProfile, rule: &str) -> bool {
    face(profile).contains(&rule)
}

fn enabled_only(profile: &CompiledProfile, rule: &str) -> bool {
    profile.enabled.iter().any(|id| id.as_str() == rule)
}

fn advised(profile: &CompiledProfile, rule: &str) -> bool {
    profile.advised.iter().any(|id| id.as_str() == rule)
}

fn face_without<'a>(profile: &'a CompiledProfile, rule: &str) -> Vec<&'a str> {
    let mut names: Vec<&str> = face(profile)
        .into_iter()
        .filter(|name| *name != rule)
        .collect();
    names.sort_unstable();
    names
}

#[test]
fn the_plain_zh_profile_applies_the_scene_trade_offs_and_advises_the_quotes() {
    let plain = profile("popup_zh_plain");
    for disabled in [
        "C5-032.mixed.paren-latin-strip",
        "C5-033.mixed.latin-stray",
        "C2-062.punctuation.backtick-cn",
        "C5-019.mixed.en-book-title-marks",
        "C3-040.numeral.ratio-colon-mix",
    ] {
        assert!(
            !in_face(plain, disabled),
            "停用的规则不在启用面：{disabled}"
        );
    }
    for quote in [
        "C2-022.punctuation.quote-straight",
        "C2-023.punctuation.quote-straight-single",
        "C2-060.punctuation.corner-quote",
        "C2-061.punctuation.corner-quote-redundant",
    ] {
        assert!(advised(plain, quote), "引号四条只报：{quote}");
        assert!(
            !enabled_only(plain, quote),
            "只报的规则不在机械通道：{quote}"
        );
    }
    for trial in [
        "CUS-006.custom.gloss-anchor",
        "CUS-007.custom.gloss-coherence",
        "CUS-009.custom.phonetic-charset",
    ] {
        assert!(!in_face(plain, trial), "试验规则不点名不启用：{trial}");
    }
    for kept in [
        "C1-001.character.zero-width-space",
        "C2-002.punctuation.period-run",
        "C5-034.mixed.bare-latin-annotate",
        "CUS-003.custom.pangu",
    ] {
        assert!(
            enabled_only(plain, kept),
            "默认启用的规则在机械通道：{kept}"
        );
    }
    assert_eq!(plain.target, Some(TargetLang::Zh), "纯文本档声明目标中文");
}

#[test]
fn the_markup_profile_keeps_the_book_title_rule_the_plain_one_drops() {
    let plain = profile("popup_zh_plain");
    let markup = profile("popup_zh_markup");
    assert!(
        enabled_only(markup, "C5-019.mixed.en-book-title-marks"),
        "斜体是标记字段可用的排版手段，书名条不在停用清单"
    );
    assert!(!in_face(plain, "C5-019.mixed.en-book-title-marks"));
    let plain_without = face_without(plain, "C5-019.mixed.en-book-title-marks");
    let markup_without = face_without(markup, "C5-019.mixed.en-book-title-marks");
    assert_eq!(
        markup_without, plain_without,
        "两个中文弹窗档只差这一条场景取舍"
    );
}

#[test]
fn the_english_face_excludes_the_chinese_only_rules_and_advises_two_quotes() {
    let english = profile("popup_en_plain");
    for zh_only in ["CUS-003.custom.pangu", "C1-007.character.comma-halfwidth"] {
        assert!(
            !in_face(english, zh_only),
            "中文专属规则不进英文启用面：{zh_only}"
        );
    }
    for kept in [
        "C1-001.character.zero-width-space",
        "C5-035.mixed.hanzi-residue",
        "C5-036.mixed.cn-punct-halfwidth",
        "CUS-010.custom.paren-unclosed-halfwidth",
    ] {
        assert!(
            enabled_only(english, kept),
            "英文目标相符的规则默认启用：{kept}"
        );
    }
    for quote in [
        "C2-022.punctuation.quote-straight",
        "C2-060.punctuation.corner-quote",
    ] {
        assert!(advised(english, quote), "英文档引号只报：{quote}");
    }
    for zh_quote in [
        "C2-023.punctuation.quote-straight-single",
        "C2-061.punctuation.corner-quote-redundant",
    ] {
        assert!(
            !in_face(english, zh_quote),
            "中文专属的引号条不点名进英文档：{zh_quote}"
        );
    }
}

#[test]
fn the_two_english_popup_profiles_share_one_face() {
    let plain = profile("popup_en_plain");
    let markup = profile("popup_en_markup");
    assert_eq!(
        plain.enabled, markup.enabled,
        "英文两档的启用面一致：取舍尚未分化"
    );
    assert_eq!(plain.advised, markup.advised);
}

#[test]
fn the_phonetic_profile_names_exactly_the_phonetic_rule_across_targets() {
    let phonetic = profile("popup_phonetic");
    assert_eq!(
        phonetic
            .enabled
            .iter()
            .map(|id| id.as_str())
            .collect::<Vec<_>>(),
        ["CUS-009.custom.phonetic-charset"],
        "音标档只认音标作用面，正文规则自然不进"
    );
    assert!(phonetic.advised.is_empty());
    assert_eq!(
        phonetic.target, None,
        "目标语言缺席即不限，两种目标共用一份"
    );
    assert_eq!(phonetic.scopes, [Scope::Phonetic]);
}

#[test]
fn every_shipped_profile_is_the_popup_five_plus_three_repo_declarations() {
    let mut names: Vec<&str> = shipped()
        .profiles()
        .iter()
        .map(|profile| profile.id.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "popup_en_markup",
            "popup_en_plain",
            "popup_phonetic",
            "popup_zh_markup",
            "popup_zh_plain",
            "repo_doc",
            "repo_en",
            "repo_zh",
        ],
        "工作包 6.2 落仓库散文档档一份，6.3 落仓库英文区档一份，7.4 落仓库文档档一份；没有消费方的档案不入库"
    );
}

#[test]
fn the_repo_document_profile_carries_the_whole_document_face_report_only() {
    use gloss_plumb::engine::Status;
    let doc = profile("repo_doc");
    assert_eq!(doc.target, Some(TargetLang::Zh), "仓库文档档声明目标中文");
    assert_eq!(
        doc.scopes,
        [Scope::Document],
        "整篇记录走文档作用面，行内散文档随逐行记录照旧"
    );
    assert!(
        doc.threshold.is_none(),
        "只审计：机械通道门槛缺席即不自动应用"
    );
    assert!(doc.advised.is_empty(), "文档作用面发现恒为只报，无只报名单");
    let mut enabled: Vec<&str> = doc.enabled.iter().map(|id| id.as_str()).collect();
    enabled.sort_unstable();
    let document_rules: Vec<&str> = shipped()
        .rules()
        .iter()
        .filter(|rule| rule.rule.scope() == Scope::Document && rule.status == Status::Active)
        .map(|rule| rule.rule.id().as_str())
        .collect();
    let mut expected = document_rules.clone();
    expected.sort_unstable();
    assert_eq!(
        enabled, expected,
        "启用面恰为文档作用面的在册规则全集，档案零取舍"
    );
    assert!(
        enabled.iter().all(|id| id.starts_with("C4-")),
        "文献面规则随第八批进档，本档只收文档体例"
    );
    assert!(!enabled.is_empty(), "文档体例规则在册是本判据的前提");
}

#[test]
fn the_repo_english_profile_carries_the_audit_face_of_the_design_table() {
    let repo = profile("repo_en");
    assert_eq!(
        repo.target,
        Some(TargetLang::En),
        "仓库英文区档声明目标英文"
    );
    assert!(
        repo.threshold.is_none(),
        "只审计：机械通道门槛缺席即不自动应用"
    );
    for kept in [
        "C5-035.mixed.hanzi-residue",
        "C1-014.character.fullwidth-letter",
        "C1-015.character.fullwidth-digit",
        "C1-016.character.fullwidth-percent",
        "C5-036.mixed.cn-punct-halfwidth",
        "CUS-001.custom.allow-complement",
        "CUS-011.custom.measure-mark-guard",
        "CUS-012.custom.single-letter-guard",
    ] {
        assert!(
            enabled_only(repo, kept),
            "映射表来源与只划区守卫默认启用：{kept}"
        );
    }
    for quote in [
        "C2-022.punctuation.quote-straight",
        "C2-060.punctuation.corner-quote",
    ] {
        assert!(advised(repo, quote), "直引号与直角引号随档案只报：{quote}");
        assert!(
            !enabled_only(repo, quote),
            "只报的规则不在硬判罚通道：{quote}"
        );
    }
    for dropped in [
        "C1-001.character.zero-width-space",
        "C1-020.character.nbsp",
        "C1-021.character.fullwidth-space",
        "CUS-002.custom.script-run-other",
        "CUS-004.custom.emoji",
        "CUS-010.custom.paren-unclosed-halfwidth",
    ] {
        assert!(
            !in_face(repo, dropped),
            "材质族归补集承接、合法空白不判、跨行配对不进仓库档：{dropped}"
        );
    }
}

fn in_semantic_channel(profile: &CompiledProfile, rule: &CompiledRule) -> bool {
    use gloss_plumb::core::weight::Authority;
    use gloss_plumb::engine::{CompiledEmit, Status};
    let advised = profile.advised.contains(rule.rule.id());
    let normalize = matches!(
        rule.emit,
        CompiledEmit::Template { ref normalize, .. } if !normalize.is_empty()
    );
    let mechanical = !advised
        && rule.status == Status::Active
        && rule.auto_fixable
        && (rule.authority.points() >= Authority::B.points() || normalize);
    !mechanical
}

#[allow(clippy::panic)]
fn popup_semantic_face() -> Vec<&'static str> {
    let pack = shipped();
    let profile_ids = [
        "popup_zh_plain",
        "popup_en_plain",
        "popup_zh_markup",
        "popup_en_markup",
    ];
    let mut face: Vec<&str> = Vec::new();
    for id in profile_ids {
        let profile = profile(id);
        for rule_id in profile.enabled.iter().chain(profile.advised.iter()) {
            let rule = pack
                .rule(rule_id)
                .unwrap_or_else(|| panic!("启用面的规则必须在包内：{}", rule_id.as_str()));
            if in_semantic_channel(profile, rule) && !face.contains(&rule_id.as_str()) {
                face.push(rule_id.as_str());
            }
        }
    }
    face.sort_unstable();
    face
}

#[test]
fn the_popup_semantic_face_is_eighty_rules_and_fully_guided() {
    use gloss_plumb::engine::Status;
    let pack = shipped();
    let face = popup_semantic_face();
    assert_eq!(
        face.len(),
        80,
        "语义通道 80 条：plumb 71 加自有组 9，机械资格（B 级以上可修复与逐字符归一）除外"
    );
    let custom: Vec<&str> = face
        .iter()
        .filter(|id| id.starts_with("CUS"))
        .copied()
        .collect();
    assert_eq!(
        custom,
        [
            "CUS-001.custom.allow-complement",
            "CUS-002.custom.script-run-other",
            "CUS-003.custom.pangu",
            "CUS-004.custom.emoji",
            "CUS-005.custom.container-mixing",
            "CUS-008.custom.bare-terms",
            "CUS-010.custom.paren-unclosed-halfwidth",
            "CUS-011.custom.measure-mark-guard",
            "CUS-012.custom.single-letter-guard",
        ],
        "自有组九条按启用面落定，音标档的试验规则单归音标面"
    );
    for id in &face {
        let rule_id = gloss_plumb::core::ids::RuleId::parse(id)
            .unwrap_or_else(|error| panic!("语义通道的规则号必须合法：{error}"));
        let rule = pack
            .rule(&rule_id)
            .unwrap_or_else(|| panic!("语义通道的规则必须在包内：{id}"));
        let guide = rule
            .guide
            .as_ref()
            .unwrap_or_else(|| panic!("语义通道的规则必须带引导：{id}"));
        assert!(
            !guide.action_zh.trim().is_empty() && !guide.action_en.trim().is_empty(),
            "引导必须中英齐全：{id}"
        );
    }
    let mechanical = shipped()
        .rules()
        .iter()
        .filter(|rule| rule.status == Status::Active && rule.auto_fixable)
        .count();
    assert!(mechanical > 0, "机械通道的存在是本判据的前提");
}
