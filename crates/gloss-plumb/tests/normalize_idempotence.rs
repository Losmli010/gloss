//! 幂等性质（设计 8.3，工作包 5.2）的持续集成测试（第一层，进程内）：弹窗
//! 档案启用面上的规则自带正例，规范化两次等于一次——首趟闭环落地机械修正
//! 或整体作废退回原文，第二趟必须在同一份文本上收敛到同一终稿。样本宇宙是
//! 有限的（面内规则的正例清单），穷举走完：有限宇宙上的穷举是抽样变量的加
//! 强形式。三份字段档（中文纯文本、中文标记、英文纯文本）逐档穷举，每档锁
//! 样本下限防空洞。判例正文不进断言输出，点名只带档案、规则号与用例名。

use std::sync::OnceLock;

use gloss_plumb::engine::{
    Budget, CompiledProfile, DEFAULT_MAX_ROUNDS, Engine, Field, Selection, TargetLang,
};
use gloss_plumb::pack::{self, CompiledPack};

const MIN_SAMPLES: [(&str, usize); 3] = [
    ("popup_zh_plain", 150),
    ("popup_zh_markup", 150),
    ("popup_en_plain", 20),
];

#[allow(clippy::panic)]
fn shipped() -> &'static CompiledPack {
    static PACK: OnceLock<CompiledPack> = OnceLock::new();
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

#[allow(clippy::panic)]
fn normalize_face_twice(engine: &Engine<'_>, profile_id: &str) -> usize {
    let profile = profile(profile_id);
    let lang = profile.target.unwrap_or(TargetLang::Zh);
    let sel = Selection::field(lang, &profile.enabled, &profile.advised, profile.threshold);
    let budget = profile.budget.unwrap_or(Budget {
        max_rounds: DEFAULT_MAX_ROUNDS,
        max_chars: None,
    });
    let pack = shipped();
    let mut sampled = 0usize;
    for id in profile.enabled.iter().chain(profile.advised.iter()) {
        let Some(compiled) = pack.rule(id) else {
            continue;
        };
        for case in compiled.cases.iter().filter(|case| case.expect.is_some()) {
            sampled += 1;
            let first = engine
                .normalize(&Field::plain(&case.input), &sel, budget)
                .unwrap_or_else(|error| {
                    panic!(
                        "首趟闭环必须能跑：档案 {profile_id} 规则 {} 用例 {}：{error}",
                        compiled.rule.id().as_str(),
                        case.name
                    )
                });
            let once: String = first.text().iter().collect();
            let second = engine
                .normalize(&Field::plain(&once), &sel, budget)
                .unwrap_or_else(|error| {
                    panic!(
                        "第二趟闭环必须能跑：档案 {profile_id} 规则 {} 用例 {}：{error}",
                        compiled.rule.id().as_str(),
                        case.name
                    )
                });
            let twice: String = second.text().iter().collect();
            assert_eq!(
                once,
                twice,
                "幂等被破：档案 {profile_id} 规则 {} 用例 {}，规范化两次与一次不等",
                compiled.rule.id().as_str(),
                case.name
            );
        }
    }
    sampled
}

#[test]
#[allow(clippy::panic)]
fn normalize_twice_equals_once_on_every_positive_case() {
    let pack = shipped();
    let engine = Engine::new(pack.rules(), pack.profiles(), pack.sheets());
    for (profile_id, min_samples) in MIN_SAMPLES {
        let sampled = normalize_face_twice(&engine, profile_id);
        assert!(
            sampled >= min_samples,
            "档案 {profile_id} 的正例样本须成规模（下限 {min_samples}），实得 {sampled}"
        );
    }
}
