//! 匹配层：封闭的匹配器枚举加上下文谓词，结构层划好的区域之上取跨度。字段
//! 族八种——字符、词表、模式、文字段、配对、范围、守卫与补集；文档族两种
//! 在要素表上判定——要素序列与全文计票只在整篇入口走文档路径，不产字符跨
//! 度；文献族随批次接入——著录项目匹配器（fields），类型表的行式缺项判断
//! 与文献条目表上的缺项、出形两支谓词，同样只在整篇入口走文档路径。目标语
//! 言由数据承载：每条规则声明适用的目标语言与作用面，入口声明本次的语言与
//! 种类（字段或整篇文档），门在运行前滤掉不相符的规则——英文入口下不含英
//! 文的规则产出恒为空，字段入口下文档与文献作用面的规则产出恒为空，音标作
//! 用面与正文同走字段入口，两道隔离由构造成立并由性质测试锁定。运行入口三
//! 段：按门取启用面、组合预筛定出可能命中的规则、逐条取跨度；预筛与匹配同
//! 源编译，漏筛即漏判，等价性由性质对齐。本层只读文本与结构，不写日志、不
//! 读时钟、不取随机数，异常都是返回值。

pub(crate) mod annotate_guards;
pub(crate) mod bib_guard;
pub(crate) mod complement;
pub(crate) mod container_gates;
pub(crate) mod counterpart;
pub(crate) mod custom_guards;
pub(crate) mod fields;
pub(crate) mod firstset;
pub(crate) mod guard;
pub(crate) mod guard_test_kit;
pub(crate) mod guards;
pub(crate) mod key_rows;
pub(crate) mod lexicon;
pub(crate) mod named;
pub(crate) mod pattern;
pub(crate) mod predicates;
pub(crate) mod prescreen;
pub(crate) mod prose_guards;
pub(crate) mod sequence;
mod sequence_shape;
pub(crate) mod structure;
pub(crate) mod tally;
pub(crate) mod text_guards;

pub use complement::{ComplementBody, ComplementError, SceneFaces};
pub use fields::{BibKindName, FieldsBody, FieldsError};
pub use guard::{GuardBody, GuardError};
pub use lexicon::{CharsBody, LexiconError, TermsBody, TextBody};
pub use named::{GuardFn, GuardId, GuardIdError, GuardInput, GuardRegistry, GuardRegistryError};
pub use pattern::{PatternBody, PatternError};
pub use predicates::repeat_positions;
pub use sequence::{ElementName, KeyName, KindFilter, PredicateName, SequenceBody, SequenceParams};
pub use sequence_shape::SequenceError;
pub use structure::{PairsBody, PairsError, PairsGroup, RangeBody, RangeError};
pub use tally::{TallyBody, TallyError};

use core::fmt;

use crate::core::ids::RuleId;
use crate::core::span::{Span, SpanError};
use crate::scan::Structure;
use crate::scan::class::Sheets;
use crate::scan::range::RangeKind;

use self::firstset::FirstSet;
use self::prescreen::TriggerTable;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TargetLang {
    Zh,
    En,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetLangError {
    Unknown(String),
}

impl fmt::Display for TargetLangError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self::Unknown(raw) = self;
        write!(f, "target language {raw:?} is not in the closed set")
    }
}

impl std::error::Error for TargetLangError {}

impl TargetLang {
    pub fn parse(raw: &str) -> Result<Self, TargetLangError> {
        match raw {
            "zh" => Ok(Self::Zh),
            "en" => Ok(Self::En),
            _ => Err(TargetLangError::Unknown(raw.to_owned())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Field,
    Phonetic,
    Document,
    Refs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Field,
    Document,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub lang: TargetLang,
    pub kind: EntryKind,
}

fn scope_admits(scope: Scope, kind: EntryKind) -> bool {
    matches!(
        (scope, kind),
        (Scope::Field, EntryKind::Field)
            | (Scope::Phonetic, EntryKind::Field)
            | (Scope::Document, EntryKind::Document)
            | (Scope::Refs, EntryKind::Document)
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleError {
    NoTargets,
}

impl fmt::Display for RuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self::NoTargets = self;
        write!(f, "the rule declares no applicable target language")
    }
}

impl std::error::Error for RuleError {}

#[derive(Debug, Clone)]
pub struct Rule {
    id: RuleId,
    targets: Vec<TargetLang>,
    scope: Scope,
    body: Matcher,
}

impl Rule {
    pub fn try_new(
        id: RuleId,
        targets: Vec<TargetLang>,
        scope: Scope,
        body: Matcher,
    ) -> Result<Self, RuleError> {
        if targets.is_empty() {
            return Err(RuleError::NoTargets);
        }
        Ok(Self {
            id,
            targets,
            scope,
            body,
        })
    }

    pub fn id(&self) -> &RuleId {
        &self.id
    }

    pub fn targets(&self) -> &[TargetLang] {
        &self.targets
    }

    pub fn scope(&self) -> Scope {
        self.scope
    }

    pub fn body(&self) -> &Matcher {
        &self.body
    }

    pub fn admits(&self, entry: &Entry) -> bool {
        self.targets.contains(&entry.lang) && scope_admits(self.scope, entry.kind)
    }
}

#[derive(Debug, Clone)]
pub enum Matcher {
    Chars(CharsBody),
    Complement(ComplementBody),
    Terms(TermsBody),
    Text(TextBody),
    Pattern(PatternBody),
    Pairs(PairsGroup),
    Range(RangeBody),
    Guard(GuardBody),
    Sequence(SequenceBody),
    Tally(TallyBody),
    Fields(FieldsBody),
}

impl Matcher {
    fn needs_haystack(&self) -> bool {
        matches!(self, Self::Pattern(_) | Self::Terms(_) | Self::Guard(_))
    }
}

pub(crate) trait Body {
    fn first_set(&self) -> &FirstSet;
    fn run(&self, ctx: &MatchCtx<'_>) -> Result<Vec<(Span, HitPayload)>, HitError>;
}

impl Body for Matcher {
    fn first_set(&self) -> &FirstSet {
        match self {
            Self::Chars(body) => body.first_set(),
            Self::Complement(body) => body.first_set(),
            Self::Terms(body) => body.first_set(),
            Self::Text(body) => body.first_set(),
            Self::Pattern(body) => body.first_set(),
            Self::Pairs(group) => group.first_set(),
            Self::Range(body) => body.first_set(),
            Self::Guard(body) => body.first_set(),
            Self::Sequence(_) | Self::Tally(_) | Self::Fields(_) => FirstSet::empty(),
        }
    }

    fn run(&self, ctx: &MatchCtx<'_>) -> Result<Vec<(Span, HitPayload)>, HitError> {
        match self {
            Self::Chars(body) => body.run(ctx),
            Self::Complement(body) => body.run(ctx),
            Self::Terms(body) => body.run(ctx),
            Self::Text(body) => body.run(ctx),
            Self::Pattern(body) => body.run(ctx),
            Self::Pairs(group) => group.run(ctx),
            Self::Range(body) => body.run(ctx),
            Self::Guard(body) => body.run(ctx),
            Self::Sequence(_) | Self::Tally(_) | Self::Fields(_) => Ok(Vec::new()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub rule: RuleId,
    pub span: Span,
    pub payload: HitPayload,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HitPayload {
    Char {
        found: char,
    },
    Term {
        index: usize,
    },
    Pattern {
        captures: Vec<(String, String)>,
    },
    Text,
    Pairs {
        family: String,
    },
    PairsUnclosed {
        family: String,
    },
    Range {
        kind: RangeKind,
        left: Span,
        right: Span,
        separator: char,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HitError {
    Coverage(SpanError),
}

impl fmt::Display for HitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self::Coverage(error) = self;
        write!(f, "a pairing pass failed to build a span: {error}")
    }
}

impl std::error::Error for HitError {}

pub(crate) struct MatchCtx<'a> {
    pub(crate) chars: &'a [char],
    pub(crate) structure: &'a Structure,
    pub(crate) sheets: &'a Sheets,
    pub(crate) hay: &'a Haystack,
    pub(crate) lang: TargetLang,
}

impl<'a> MatchCtx<'a> {
    pub(crate) fn new(
        chars: &'a [char],
        structure: &'a Structure,
        sheets: &'a Sheets,
        hay: &'a Haystack,
        lang: TargetLang,
    ) -> Self {
        Self {
            chars,
            structure,
            sheets,
            hay,
            lang,
        }
    }
}

pub(crate) struct Haystack {
    pub(crate) text: String,
    pub(crate) offsets: Vec<usize>,
}

impl Haystack {
    pub(crate) fn of(chars: &[char]) -> Self {
        let text: String = chars.iter().collect();
        let mut offsets = Vec::with_capacity(chars.len() + 1);
        let mut offset = 0usize;
        for ch in chars {
            offsets.push(offset);
            offset += ch.len_utf8();
        }
        offsets.push(offset);
        Self { text, offsets }
    }

    pub(crate) fn absent() -> Self {
        Self {
            text: String::new(),
            offsets: vec![0],
        }
    }

    pub(crate) fn byte_of(&self, index: usize) -> usize {
        self.offsets.get(index).copied().unwrap_or(self.text.len())
    }

    pub(crate) fn char_of(&self, byte: usize) -> usize {
        self.offsets.partition_point(|&offset| offset <= byte) - 1
    }
}

pub fn hits(
    rules: &[&Rule],
    chars: &[char],
    structure: &Structure,
    sheets: &Sheets,
    entry: Entry,
) -> Result<Vec<Hit>, HitError> {
    let admitted: Vec<&Rule> = rules
        .iter()
        .copied()
        .filter(|rule| rule.admits(&entry))
        .collect();
    let firsts: Vec<&FirstSet> = admitted.iter().map(|rule| rule.body.first_set()).collect();
    let table = TriggerTable::build(&firsts);
    let marks = table.scan(chars);
    let needs_hay = admitted.iter().enumerate().any(|(index, rule)| {
        marks.get(index).copied().unwrap_or(false) && rule.body.needs_haystack()
    });
    let hay = if needs_hay {
        Haystack::of(chars)
    } else {
        Haystack::absent()
    };
    let ctx = MatchCtx::new(chars, structure, sheets, &hay, entry.lang);
    let mut out = Vec::new();
    for (index, rule) in admitted.iter().enumerate() {
        if !marks.get(index).copied().unwrap_or(false) {
            continue;
        }
        for (span, payload) in rule.body.run(&ctx)? {
            out.push(Hit {
                rule: rule.id.clone(),
                span,
                payload,
            });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::class::Sheets;
    use crate::scan::structure as scan_structure;

    fn rule_of(index: usize, targets: &[TargetLang], scope: Scope, body: Matcher) -> Rule {
        let id = RuleId::parse(&format!(
            "CUS-{:03}.custom.isolation-{}",
            index + 1,
            index + 1
        ))
        .unwrap_or_else(|error| panic!("fixture rule id must parse: {error}"));
        Rule::try_new(id, targets.to_vec(), scope, body)
            .unwrap_or_else(|error| panic!("fixture rule must build: {error}"))
    }

    fn text_body(literal: &str) -> Matcher {
        Matcher::Text(TextBody::try_new(literal).unwrap_or_else(|error| panic!("fixture: {error}")))
    }

    fn prepared(raw: &str) -> (Vec<char>, Structure, Sheets) {
        let chars: Vec<char> = raw.chars().collect();
        let sheets = Sheets::minimal();
        let built = scan_structure(&chars, &sheets, &[])
            .unwrap_or_else(|error| panic!("fixture structure must build: {error}"));
        (chars, built, sheets)
    }

    #[test]
    fn target_language_parse_reads_the_two_codes_and_rejects_the_rest() {
        assert_eq!(TargetLang::parse("zh"), Ok(TargetLang::Zh));
        assert_eq!(TargetLang::parse("en"), Ok(TargetLang::En));
        assert_eq!(
            TargetLang::parse("fr"),
            Err(TargetLangError::Unknown("fr".to_owned()))
        );
        assert!(
            TargetLangError::Unknown("fr".to_owned())
                .to_string()
                .contains("closed set")
        );
    }

    #[test]
    fn admission_follows_targets_and_scope() {
        let zh_field = rule_of(0, &[TargetLang::Zh], Scope::Field, text_body("a"));
        assert!(zh_field.admits(&Entry {
            lang: TargetLang::Zh,
            kind: EntryKind::Field,
        }));
        assert!(
            !zh_field.admits(&Entry {
                lang: TargetLang::En,
                kind: EntryKind::Field,
            }),
            "an entry outside the targets is refused"
        );
        assert!(
            !zh_field.admits(&Entry {
                lang: TargetLang::Zh,
                kind: EntryKind::Document,
            }),
            "a field rule stays silent on document entries"
        );
        for (scope, kind) in [
            (Scope::Field, EntryKind::Field),
            (Scope::Phonetic, EntryKind::Field),
            (Scope::Document, EntryKind::Document),
            (Scope::Refs, EntryKind::Document),
        ] {
            let rule = rule_of(1, &[TargetLang::Zh], scope, text_body("a"));
            assert!(rule.admits(&Entry {
                lang: TargetLang::Zh,
                kind,
            }));
        }
        assert!(matches!(
            Rule::try_new(
                RuleId::parse("CUS-001.custom.isolation-x")
                    .unwrap_or_else(|error| panic!("fixture: {error}")),
                Vec::new(),
                Scope::Field,
                text_body("a"),
            ),
            Err(RuleError::NoTargets)
        ));
    }

    #[test]
    fn run_collects_hits_in_rule_order_with_payloads() {
        let rules = [
            rule_of(0, &[TargetLang::Zh], Scope::Field, text_body("a")),
            rule_of(
                1,
                &[TargetLang::Zh],
                Scope::Field,
                Matcher::Chars(
                    CharsBody::try_new(&['b'], None, &Default::default())
                        .unwrap_or_else(|error| panic!("fixture: {error}")),
                ),
            ),
        ];
        let (chars, built, sheets) = prepared("abab");
        let entry = Entry {
            lang: TargetLang::Zh,
            kind: EntryKind::Field,
        };
        let refs: Vec<&Rule> = rules.iter().collect();
        let found = hits(&refs, &chars, &built, &sheets, entry)
            .unwrap_or_else(|error| panic!("fixture run must succeed: {error}"));
        let spans: Vec<(usize, usize)> = found
            .iter()
            .map(|hit| (hit.span.start(), hit.span.end()))
            .collect();
        assert_eq!(spans, vec![(0, 1), (2, 3), (1, 2), (3, 4)]);
        assert!(matches!(found[0].payload, HitPayload::Text));
        assert!(matches!(found[2].payload, HitPayload::Char { found: 'b' }));
        assert_eq!(found[0].rule.as_str(), "CUS-001.custom.isolation-1");
    }

    #[test]
    fn gated_out_rules_contribute_nothing_even_when_their_body_matches() {
        let english = rule_of(0, &[TargetLang::En], Scope::Field, text_body("a"));
        let document = rule_of(1, &[TargetLang::Zh], Scope::Document, text_body("a"));
        let (chars, built, sheets) = prepared("aaa");
        let entry = Entry {
            lang: TargetLang::Zh,
            kind: EntryKind::Field,
        };
        let found = hits(&[&english, &document], &chars, &built, &sheets, entry)
            .unwrap_or_else(|error| panic!("fixture run must succeed: {error}"));
        assert!(found.is_empty(), "both gates refuse their rules");
    }

    #[test]
    fn haystack_converts_byte_and_char_indices_both_ways() {
        let (chars, _, _) = prepared("a光泽b");
        let hay = Haystack::of(&chars);
        assert_eq!(hay.char_of(hay.byte_of(0)), 0);
        assert_eq!(hay.char_of(hay.byte_of(1)), 1);
        assert_eq!(hay.char_of(hay.byte_of(2)), 2);
        assert_eq!(
            hay.char_of(hay.byte_of(4)),
            4,
            "the end boundary maps to len"
        );
        assert_eq!(hay.byte_of(9), 8, "past the end clamps to the total");
        let absent = Haystack::absent();
        assert_eq!(absent.byte_of(0), 0);
        assert_eq!(absent.char_of(0), 0);
    }
}

#[cfg(test)]
mod prop {
    use super::{
        Body, Entry, EntryKind, Haystack, Hit, MatchCtx, Matcher, Rule, RuleId, Scope, TargetLang,
        TextBody, hits,
    };
    use crate::scan::class::Sheets;
    use crate::scan::structure as scan_structure;
    use proptest::prelude::*;

    fn small_text() -> impl Strategy<Value = String> {
        prop::collection::vec(
            prop_oneof![
                6 => prop::char::range('a', 'c'),
                2 => Just('中'),
                2 => Just('，'),
                2 => prop::char::range('0', '9'),
            ],
            0..24,
        )
        .prop_map(|chars| chars.into_iter().collect())
    }

    fn literal() -> impl Strategy<Value = String> {
        prop::collection::vec(prop::char::range('a', 'c'), 1..3)
            .prop_map(|chars| chars.into_iter().collect())
    }

    fn languages() -> impl Strategy<Value = Vec<TargetLang>> {
        prop::collection::vec(
            prop_oneof![Just(TargetLang::Zh), Just(TargetLang::En)],
            1..3,
        )
    }

    fn scope() -> impl Strategy<Value = Scope> {
        prop_oneof![
            Just(Scope::Field),
            Just(Scope::Phonetic),
            Just(Scope::Document),
            Just(Scope::Refs),
        ]
    }

    fn entry() -> impl Strategy<Value = Entry> {
        (
            prop_oneof![Just(TargetLang::Zh), Just(TargetLang::En)],
            prop_oneof![Just(EntryKind::Field), Just(EntryKind::Document)],
        )
            .prop_map(|(lang, kind)| Entry { lang, kind })
    }

    fn text_rules(literals: &[String], targets: Vec<TargetLang>, scope: Scope) -> Vec<Rule> {
        literals
            .iter()
            .enumerate()
            .map(|(index, literal)| {
                let id = RuleId::parse(&format!(
                    "CUS-{:03}.custom.isolation-{}",
                    index + 1,
                    index + 1
                ))
                .unwrap_or_else(|error| panic!("fixture rule id must parse: {error}"));
                let body = Matcher::Text(
                    TextBody::try_new(literal)
                        .unwrap_or_else(|error| panic!("fixture body must build: {error}")),
                );
                Rule::try_new(id, targets.clone(), scope, body)
                    .unwrap_or_else(|error| panic!("fixture rule must build: {error}"))
            })
            .collect()
    }

    proptest! {
        #[test]
        fn rules_outside_the_entry_language_never_produce_hits(
            raw in small_text(),
            literals in prop::collection::vec(literal(), 1..4),
            targets in languages(),
            scope in scope(),
            picked in entry(),
        ) {
            let rules = text_rules(&literals, targets, scope);
            let chars: Vec<char> = raw.chars().collect();
            let sheets = Sheets::minimal();
            let built = scan_structure(&chars, &sheets, &[])
                .unwrap_or_else(|error| panic!("fixture structure must build: {error}"));
            let refs: Vec<&Rule> = rules.iter().collect();
            let found = hits(&refs, &chars, &built, &sheets, picked)
                .unwrap_or_else(|error| panic!("fixture run must succeed: {error}"));
            for hit in found {
                let owner = rules
                    .iter()
                    .find(|rule| rule.id == hit.rule)
                    .unwrap_or_else(|| panic!("every hit names a rule of this run"));
                prop_assert!(
                    owner.admits(&picked),
                    "a rule outside the entry language reported a hit"
                );
            }
        }

        #[test]
        fn document_and_refs_scope_rules_never_produce_hits_on_field_entries(
            raw in small_text(),
            literals in prop::collection::vec(literal(), 1..4),
            targets in languages(),
            scope in prop_oneof![Just(Scope::Document), Just(Scope::Refs)],
        ) {
            let rules = text_rules(&literals, targets, scope);
            let chars: Vec<char> = raw.chars().collect();
            let sheets = Sheets::minimal();
            let built = scan_structure(&chars, &sheets, &[])
                .unwrap_or_else(|error| panic!("fixture structure must build: {error}"));
            let picked = Entry {
                lang: TargetLang::Zh,
                kind: EntryKind::Field,
            };
            let refs: Vec<&Rule> = rules.iter().collect();
            let found = hits(&refs, &chars, &built, &sheets, picked)
                .unwrap_or_else(|error| panic!("fixture run must succeed: {error}"));
            prop_assert!(found.is_empty(), "field entries stay silent for non-field scopes");
        }

        #[test]
        fn prescreen_selection_never_drops_a_hit(
            raw in small_text(),
            literals in prop::collection::vec(literal(), 1..3),
            targets in languages(),
        ) {
            let rules = text_rules(&literals, targets, Scope::Field);
            let chars: Vec<char> = raw.chars().collect();
            let sheets = Sheets::minimal();
            let built = scan_structure(&chars, &sheets, &[])
                .unwrap_or_else(|error| panic!("fixture structure must build: {error}"));
            let picked = Entry {
                lang: TargetLang::Zh,
                kind: EntryKind::Field,
            };
            let refs: Vec<&Rule> = rules.iter().collect();
            let found = hits(&refs, &chars, &built, &sheets, picked)
                .unwrap_or_else(|error| panic!("fixture run must succeed: {error}"));
            let hay = Haystack::of(&chars);
            let ctx = MatchCtx::new(&chars, &built, &sheets, &hay, picked.lang);
            let full: Vec<Hit> = rules
                .iter()
                .filter(|rule| rule.admits(&picked))
                .flat_map(|rule| {
                    rule.body
                        .run(&ctx)
                        .unwrap_or_else(|error| panic!("fixture run must succeed: {error}"))
                        .into_iter()
                        .map(move |(span, payload)| Hit {
                            rule: rule.id.clone(),
                            span,
                            payload,
                        })
                })
                .collect();
            prop_assert_eq!(found, full, "the screened run equals the full run");
        }
    }
}
