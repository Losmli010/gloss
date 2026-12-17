//! 机械产物合规性质（设计 8.3，工作包 5.2）的持续集成测试（第一层，进程内）：
//! 弹窗中文两档（纯文本与标记）的机械通道逐条闭环后，终稿上允许表补集
//! （CUS-001）与盘古间距（CUS-003）两条横切只报规则必须零诊断；样例取机械面
//! 规则自带正例嵌
//! 进洁净宿主句。资格判据与语料生成器同式：命中只来自登记规则、至少一条落
//! 在种植跨度内、期望文本整条零诊断（不动点）——正例的合规形是全规则意义
//! 下的洁净文本，闭环收敛后的终稿才会落在它上；不合格样本不进性质面。闭环
//! 不收敛的样本按生产取舍整体作废、终稿退回原文，机械产物不存在，判据不适
//! 用——跳过并计数。样本宇宙有限（机械面规则乘宿主窗乘位置），逐规则扫描
//! 到首个合格样本即止、扫描预算封顶：预算内到不了资格面的规则按生成器的豁
//! 免口径留痕跳过，资格面整体规模由反空洞下限锁定。宿主句池直接引工具链的
//! 入库数据，纯净由语料校验器的纯净门背书；涉及身份只带规则号与用例名，判
//! 例正文不进断言输出。

use std::sync::OnceLock;

use gloss_plumb::engine::report::Termination;
use gloss_plumb::engine::{
    Budget, CompiledProfile, CompiledRule, DEFAULT_MAX_ROUNDS, Engine, Field, Selection, Status,
    TargetLang,
};
use gloss_plumb::pack::{self, CompiledPack};
use serde::Deserialize;

const HOST_POOL: &str = include_str!("../../../scripts/plumb/host_sentences.toml");
const COMPLEMENT_RULE: &str = "CUS-001.custom.allow-complement";
const PANGU_RULE: &str = "CUS-003.custom.pangu";
const FLOORS: [(&str, usize, usize); 2] = [("popup_zh_plain", 40, 40), ("popup_zh_markup", 40, 40)];
const HOST_WINDOW: usize = 4;
const POSITIONS: usize = 3;
const SCAN_BUDGET: usize = 12;

#[derive(Deserialize)]
struct HostPool {
    zh: HostSection,
    en: HostSection,
}

#[derive(Deserialize)]
struct HostSection {
    sentences: Vec<String>,
}

struct Sample {
    text: String,
    start: usize,
    end: usize,
    expected: String,
}

impl Sample {
    #[allow(clippy::indexing_slicing, reason = "跨度由 embed 在文本长度内构造")]
    fn with_expect(self, expect: &str) -> Sample {
        let Self {
            text, start, end, ..
        } = self;
        let chars: Vec<char> = text.chars().collect();
        let mut out: String = chars[..start].iter().collect();
        out.push_str(expect);
        out.extend(chars[end..].iter().copied());
        Sample {
            text,
            start,
            end,
            expected: out,
        }
    }
}

#[allow(clippy::panic)]
fn hosts(target: TargetLang) -> &'static [String] {
    static POOL: OnceLock<HostPool> = OnceLock::new();
    let pool = POOL.get_or_init(|| {
        toml::from_str(HOST_POOL).unwrap_or_else(|error| panic!("宿主句池数据必须可解析：{error}"))
    });
    match target {
        TargetLang::Zh => &pool.zh.sentences,
        TargetLang::En => &pool.en.sentences,
    }
}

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

fn mechanical_face(profile: &CompiledProfile) -> Vec<&'static CompiledRule> {
    let pack = shipped();
    profile
        .enabled
        .iter()
        .filter_map(|id| pack.rule(id))
        .filter(|rule| {
            rule.status == Status::Active && rule.mechanically_admissible(profile.threshold)
        })
        .collect()
}

#[allow(
    clippy::indexing_slicing,
    reason = "切点由命中位置与长度界在构造上保证"
)]
fn embed(host: &str, wrong: &str, position: usize) -> Option<Sample> {
    let host_chars: Vec<char> = host.chars().collect();
    let wrong_len = wrong.chars().count();
    let (text, start, end) = match position {
        0 => (format!("{wrong}{host}"), 0, wrong_len),
        1 => {
            let point = host_chars
                .iter()
                .position(|ch| matches!(ch, '，' | '、' | '；' | '：'))?
                + 1;
            let head: String = host_chars[..point].iter().collect();
            let tail: String = host_chars[point..].iter().collect();
            (format!("{head}{wrong}{tail}"), point, point + wrong_len)
        }
        2 => {
            let start = host_chars.len();
            (format!("{host}{wrong}"), start, start + wrong_len)
        }
        _ => return None,
    };
    Some(Sample {
        expected: String::new(),
        text,
        start,
        end,
    })
}

#[allow(clippy::panic)]
fn findings_of(
    engine: &Engine<'_>,
    sel: &Selection<'_>,
    text: &str,
) -> Vec<(String, usize, usize)> {
    let findings = engine
        .audit(&Field::plain(text), sel)
        .unwrap_or_else(|error| panic!("审计必须能跑：{error}"));
    findings
        .iter()
        .map(|finding| {
            (
                finding.rule().as_str().to_owned(),
                finding.start(),
                finding.end(),
            )
        })
        .collect()
}

fn qualifies(engine: &Engine<'_>, sel: &Selection<'_>, rule_id: &str, sample: &Sample) -> bool {
    let findings = findings_of(engine, sel, &sample.text);
    if findings.is_empty()
        || findings.iter().any(|(rule, _start, _end)| rule != rule_id)
        || !findings
            .iter()
            .any(|(_rule, f_start, f_end)| *f_start < sample.end && sample.start < *f_end)
    {
        return false;
    }
    findings_of(engine, sel, &sample.expected).is_empty()
}

fn first_qualified<'a>(
    engine: &Engine<'_>,
    sel: &Selection<'_>,
    compiled: &'a CompiledRule,
    pool: &[String],
) -> Option<(Sample, &'a str)> {
    let rule_id = compiled.rule.id().as_str();
    let mut scans = 0usize;
    let with_expect = |case: &'a gloss_plumb::engine::RuleCase| {
        case.expect
            .as_deref()
            .map(|expect| (expect, case.name.as_str()))
    };
    for (case, (expect, case_name)) in compiled
        .cases
        .iter()
        .filter_map(|case| with_expect(case).map(|picked| (case, picked)))
    {
        for host in pool.iter().take(HOST_WINDOW) {
            for position in 0..POSITIONS {
                if scans >= SCAN_BUDGET {
                    return None;
                }
                let Some(sample) = embed(host, &case.input, position) else {
                    continue;
                };
                scans += 1;
                let sample = sample.with_expect(expect);
                if qualifies(engine, sel, rule_id, &sample) {
                    return Some((sample, case_name));
                }
            }
        }
    }
    None
}

#[allow(clippy::panic)]
fn walk_profile(engine: &Engine<'_>, profile_id: &str) -> (usize, usize) {
    let profile = profile(profile_id);
    let lang = profile.target.unwrap_or(TargetLang::Zh);
    let sel = Selection::field(lang, &profile.enabled, &profile.advised, profile.threshold);
    let budget = profile.budget.unwrap_or(Budget {
        max_rounds: DEFAULT_MAX_ROUNDS,
        max_chars: None,
    });
    let pool = hosts(lang);
    assert!(
        pool.len() >= HOST_WINDOW,
        "宿主句池须不少于窗口宽（{HOST_WINDOW}），实得 {}",
        pool.len()
    );
    let mut qualified_total = 0usize;
    let mut judged = 0usize;
    for compiled in &mechanical_face(profile) {
        let rule_id = compiled.rule.id().as_str();
        let Some((sample, case_name)) = first_qualified(engine, &sel, compiled, pool) else {
            continue;
        };
        qualified_total += 1;
        let outcome = engine
            .normalize(&Field::plain(&sample.text), &sel, budget)
            .unwrap_or_else(|error| panic!("闭环必须能跑：{error}"));
        if outcome.termination() != Termination::Converged {
            continue;
        }
        judged += 1;
        let offending: Vec<&str> = outcome
            .findings()
            .iter()
            .filter(|finding| {
                let rule = finding.rule().as_str();
                rule == COMPLEMENT_RULE || rule == PANGU_RULE
            })
            .map(|finding| finding.rule().as_str())
            .collect();
        assert!(
            offending.is_empty(),
            "机械产物合规被破：档案 {profile_id} 规则 {rule_id} 用例 {case_name} \
             终稿带横切违例 {offending:?}（终稿共 {} 条发现）",
            outcome.findings().len()
        );
    }
    (qualified_total, judged)
}

#[test]
#[allow(clippy::panic)]
fn mechanical_products_leave_no_complement_or_pangu_findings() {
    let pack = shipped();
    let engine = Engine::new(pack.rules(), pack.profiles(), pack.sheets());
    for (profile_id, min_qualified, min_judged) in FLOORS {
        let (qualified_total, judged) = walk_profile(&engine, profile_id);
        assert!(
            qualified_total >= min_qualified,
            "资格样本须成规模（反空洞下限 {min_qualified}），档案 {profile_id} 实得 {qualified_total}"
        );
        assert!(
            judged >= min_judged,
            "收敛样本须成规模（反空洞下限 {min_judged}），档案 {profile_id} 实得 {judged}"
        );
    }
}
