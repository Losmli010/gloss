//! 引导表：规则号到动作措辞的中英双册查找——修复件与两个宿主共用的措辞出
//! 口。单源是规则文件的引导段，装载期已把进弹窗语义通道的规则钉成不得缺
//! 段；表在运行期从已编译的规则集构建，只收带引导的规则，缺引导或表外规则
//! 查不到时交回空，由宿主以规则名兜底。只读查找，同输入两次查找逐位相同。

use std::collections::HashMap;

use crate::core::ids::RuleId;
use crate::engine::rule::{CompiledRule, Guide};
use crate::r#match::TargetLang;

pub struct GuideTable<'a> {
    entries: HashMap<RuleId, &'a Guide>,
}

impl<'a> GuideTable<'a> {
    pub fn from_rules(rules: &'a [CompiledRule]) -> Self {
        let mut entries = HashMap::with_capacity(rules.len());
        for compiled in rules {
            if let Some(guide) = &compiled.guide {
                entries.insert(compiled.rule.id().clone(), guide);
            }
        }
        Self { entries }
    }

    pub fn entry(&self, rule: &RuleId) -> Option<&'a Guide> {
        self.entries.get(rule).copied()
    }

    pub fn action(&self, rule: &RuleId, lang: TargetLang) -> Option<&'a str> {
        self.entry(rule).map(|guide| guide.action(lang))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::weight::{Authority, Confidence, Severity};
    use crate::engine::rule::Guide;
    use crate::engine::rule::{CompiledConstraints, CompiledEmit, Status};
    use crate::r#match::{CharsBody, Matcher, Scope};

    fn rule(raw: &str) -> RuleId {
        RuleId::parse(raw).unwrap_or_else(|error| panic!("fixture rule id must parse: {error}"))
    }

    fn fixture(id: &str, guide: Option<Guide>) -> CompiledRule {
        let body = Matcher::Chars(
            CharsBody::try_new(&['　'], None, &Default::default())
                .unwrap_or_else(|error| panic!("fixture body must build: {error}")),
        );
        let rule =
            crate::r#match::Rule::try_new(rule(id), vec![TargetLang::Zh], Scope::Field, body)
                .unwrap_or_else(|error| panic!("fixture rule must build: {error}"));
        CompiledRule {
            rule,
            version: 1,
            name: "夹具规则".to_owned(),
            category: "character".to_owned(),
            status: Status::Active,
            severity: Severity::Warning,
            authority: Authority::B,
            confidence: Confidence::new(95)
                .unwrap_or_else(|error| panic!("fixture confidence must be valid: {error}")),
            auto_fixable: true,
            emit: CompiledEmit::None,
            constraints: CompiledConstraints::empty(),
            guide,
            protects: Vec::new(),
            cases: Vec::new(),
        }
    }

    const QUOTE: &str = "C2-022.punctuation.quote-straight";
    const SPACING: &str = "CUS-003.custom.pangu-spacing";

    #[test]
    fn guide_table_hands_each_language_its_own_wording() {
        let rules = [fixture(
            QUOTE,
            Some(Guide {
                action_zh: "先按语境判断方向再改".to_owned(),
                action_en: "Judge the direction from context first".to_owned(),
            }),
        )];
        let table = GuideTable::from_rules(&rules);
        let id = rule(QUOTE);
        assert_eq!(
            table.action(&id, TargetLang::Zh),
            Some("先按语境判断方向再改"),
            "the zh wording rides verbatim"
        );
        assert_eq!(
            table.action(&id, TargetLang::En),
            Some("Judge the direction from context first"),
            "the en wording rides verbatim"
        );
        assert_eq!(
            table.entry(&id).map(|guide| guide.action_zh.as_str()),
            Some("先按语境判断方向再改"),
            "the whole guide stays reachable for hosts that need both languages"
        );
    }

    #[test]
    fn guide_table_leaves_guideless_and_unknown_rules_uncovered() {
        let rules = [
            fixture(QUOTE, None),
            fixture(
                SPACING,
                Some(Guide {
                    action_zh: "补一个半角空格".to_owned(),
                    action_en: "Add a half-width space".to_owned(),
                }),
            ),
        ];
        let table = GuideTable::from_rules(&rules);
        assert_eq!(table.action(&rule(QUOTE), TargetLang::Zh), None);
        assert!(table.entry(&rule(QUOTE)).is_none());
        assert_eq!(
            table.action(&rule("C5-034.mixed.paren-latin-strip"), TargetLang::En),
            None
        );
    }
}
