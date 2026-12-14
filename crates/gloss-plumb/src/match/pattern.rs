//! 模式体：数量最多的一种匹配器，线性正则加上下文谓词与命名守卫。编译走
//! 线性门——写进环视或反向引用的模式装不进来，保证由构造成立；命名捕获随
//! 命中读回，产出模板按名取值；首字符集由同一解析折出，组合预筛与匹配同源
//! 编译，触发面不手写。
//!
//! 扫描循环钉死两条实现细节，写错任何一条都会漏判：候选被谓词或守卫否决
//! 后，从候选起点后一位继续扫描，不是从终点——否则与前一条候选重叠的匹配
//! 一处也报不出（三字模式加前邻拒绝的重叠命中应落在末段三字，例证见记录文
//! 件）；空匹配紧接在空匹配之后时不接受，与主流引擎的迭代规则一致。循环每
//! 轮光标至少前进一位，终止是平凡的全函数。

use regex::Regex;

#[cfg(test)]
use super::TargetLang;
use super::firstset::FirstSet;
use super::named::{GuardFn, GuardId, GuardInput, GuardRegistry};
use super::{Body, Haystack, HitError, HitPayload, MatchCtx};
use crate::context::{PatternRefusal, Predicate, PredicateInput, compile_pattern};
use crate::core::span::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatternError {
    Empty,
    Refusal(PatternRefusal),
    UnknownGuard { guard: String },
    Parse { message: String },
}

impl core::fmt::Display for PatternError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Empty => write!(f, "the pattern is empty"),
            Self::Refusal(error) => write!(f, "{error}"),
            Self::UnknownGuard { guard } => {
                write!(f, "guard {guard:?} is not in the registry")
            }
            Self::Parse { message } => {
                write!(f, "the compiled pattern does not parse: {message}")
            }
        }
    }
}

impl std::error::Error for PatternError {}

#[derive(Debug, Clone)]
pub struct PatternBody {
    regex: Regex,
    context: Vec<Predicate>,
    guard: Option<GuardFn>,
    captures: Vec<String>,
    first: FirstSet,
}

impl PatternBody {
    pub fn try_new(
        pattern: &str,
        context: Vec<Predicate>,
        guard: Option<GuardId>,
        registry: &GuardRegistry,
    ) -> Result<Self, PatternError> {
        if pattern.is_empty() {
            return Err(PatternError::Empty);
        }
        let regex = compile_pattern(pattern).map_err(PatternError::Refusal)?;
        let captures = regex.capture_names().flatten().map(str::to_owned).collect();
        let guard = match guard {
            None => None,
            Some(id) => match registry.resolve(&id) {
                Some(func) => Some(func),
                None => {
                    return Err(PatternError::UnknownGuard {
                        guard: id.as_str().to_owned(),
                    });
                }
            },
        };
        let first = match regex_syntax::parse(pattern) {
            Ok(hir) => FirstSet::of_pattern(&hir),
            Err(error) => {
                return Err(PatternError::Parse {
                    message: error.to_string(),
                });
            }
        };
        Ok(Self {
            regex,
            context,
            guard,
            captures,
            first,
        })
    }

    pub fn pattern_predicates(&self) -> &[Predicate] {
        &self.context
    }
}

impl Body for PatternBody {
    fn first_set(&self) -> &FirstSet {
        &self.first
    }

    fn run(&self, ctx: &MatchCtx<'_>) -> Result<Vec<(Span, HitPayload)>, HitError> {
        let mut out = Vec::new();
        let mut cursor = 0usize;
        let mut last_empty = false;
        let limit = ctx.chars.len();
        while cursor <= limit {
            let byte = ctx.hay.byte_of(cursor);
            let found = match self.regex.find_at(&ctx.hay.text, byte) {
                Some(found) => found,
                None => break,
            };
            let start = ctx.hay.char_of(found.start());
            let end = ctx.hay.char_of(found.end());
            let span = match Span::new(start, end) {
                Ok(span) => span,
                Err(_) => break,
            };
            if span.is_empty() && last_empty {
                cursor = start + 1;
                continue;
            }
            let accepted = self.admits(ctx, span);
            last_empty = span.is_empty();
            if accepted {
                out.push((span, self.payload(ctx.hay, byte)));
                cursor = end.max(start + 1);
            } else {
                cursor = start + 1;
            }
        }
        Ok(out)
    }
}

impl PatternBody {
    fn admits(&self, ctx: &MatchCtx<'_>, span: Span) -> bool {
        let input = PredicateInput {
            chars: ctx.chars,
            text: &ctx.hay.text,
            offsets: &ctx.hay.offsets,
            span,
            sheets: ctx.sheets,
        };
        self.context
            .iter()
            .all(|predicate| predicate.allows(&input))
            && self.guard_allows(ctx, span)
    }

    fn guard_allows(&self, ctx: &MatchCtx<'_>, span: Span) -> bool {
        match self.guard {
            None => true,
            Some(func) => {
                let input = GuardInput {
                    chars: ctx.chars,
                    span,
                    sheets: ctx.sheets,
                };
                func(&input)
            }
        }
    }

    fn payload(&self, hay: &Haystack, byte: usize) -> HitPayload {
        let captures = match self.regex.captures_at(&hay.text, byte) {
            Some(captured) => self
                .captures
                .iter()
                .filter_map(|name| {
                    captured
                        .name(name)
                        .map(|value| (name.clone(), value.as_str().to_owned()))
                })
                .collect(),
            None => Vec::new(),
        };
        HitPayload::Pattern { captures }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::{CharSheet, PredicateSpec, Side};
    use crate::scan::class::Sheets;
    use crate::scan::structure;

    fn sheet(name: &str) -> CharSheet {
        CharSheet::parse(name).unwrap_or_else(|error| panic!("fixture sheet must parse: {error}"))
    }

    fn registry() -> GuardRegistry {
        GuardRegistry::default()
    }

    fn body_of(pattern: &str, context: Vec<Predicate>) -> PatternBody {
        let registry = registry();
        PatternBody::try_new(pattern, context, None, &registry)
            .unwrap_or_else(|error| panic!("fixture pattern must compile: {error}"))
    }

    fn with_ctx<T>(raw: &str, external: &[Span], inspect: impl FnOnce(&MatchCtx<'_>) -> T) -> T {
        let chars: Vec<char> = raw.chars().collect();
        let sheets = Sheets::minimal();
        let built = structure(&chars, &sheets, external)
            .unwrap_or_else(|error| panic!("fixture structure must build: {error}"));
        let hay = Haystack::of(&chars);
        let ctx = MatchCtx::new(&chars, &built, &sheets, &hay, TargetLang::Zh);
        inspect(&ctx)
    }

    fn spans(ctx: &MatchCtx<'_>, body: &PatternBody) -> Vec<(usize, usize)> {
        body.run(ctx)
            .unwrap_or_else(|error| panic!("fixture run must succeed: {error}"))
            .iter()
            .map(|(span, _)| (span.start(), span.end()))
            .collect()
    }

    #[test]
    fn pattern_compiles_linear_syntax_and_refuses_lookaround_and_backreference() {
        let registry = registry();
        assert!(matches!(
            PatternBody::try_new("(?<!\\d),", Vec::new(), None, &registry),
            Err(PatternError::Refusal(PatternRefusal::Lookaround))
        ));
        assert!(matches!(
            PatternBody::try_new("(a)\\1", Vec::new(), None, &registry),
            Err(PatternError::Refusal(PatternRefusal::Backreference))
        ));
        assert!(matches!(
            PatternBody::try_new("", Vec::new(), None, &registry),
            Err(PatternError::Empty)
        ));
        assert!(matches!(
            PatternBody::try_new("a[", Vec::new(), None, &registry),
            Err(PatternError::Refusal(PatternRefusal::Syntax { .. }))
        ));
        assert!(
            PatternError::UnknownGuard {
                guard: "x".to_owned()
            }
            .to_string()
            .contains("registry")
        );
    }

    #[test]
    fn pattern_with_before_predicate_hits_the_overlapping_tail() {
        let before_a =
            Predicate::try_new(Side::Before, PredicateSpec::RejectPattern("a".to_owned()))
                .unwrap_or_else(|error| panic!("fixture predicate must build: {error}"));
        let body = body_of("aba", vec![before_a]);
        let found = with_ctx("aababa", &[], |ctx| spans(ctx, &body));
        assert_eq!(
            found,
            vec![(3, 6)],
            "the vetoed head candidate hands the scan to the start-plus-one, so the tail still reports"
        );
        let body = body_of("aba", Vec::new());
        let found = with_ctx("aababa", &[], |ctx| spans(ctx, &body));
        assert_eq!(found, vec![(1, 4)], "without the predicate the head wins");
    }

    #[test]
    fn sheet_predicates_gate_candidates_by_neighbor_glyphs() {
        let not_digit =
            Predicate::try_new(Side::Before, PredicateSpec::RejectSheet(sheet("digit")))
                .unwrap_or_else(|error| panic!("fixture predicate must build: {error}"));
        let after_not_digit =
            Predicate::try_new(Side::After, PredicateSpec::RejectSheet(sheet("digit")))
                .unwrap_or_else(|error| panic!("fixture predicate must build: {error}"));
        let body = body_of(",", vec![not_digit, after_not_digit]);
        let found = with_ctx("甲,乙 a,b 1,2", &[], |ctx| spans(ctx, &body));
        assert_eq!(
            found,
            vec![(1, 2), (5, 6)],
            "digits on either side veto the comma"
        );
    }

    #[test]
    fn empty_matches_are_rejected_only_when_consecutive() {
        let body = body_of("c*", Vec::new());
        let found = with_ctx("ba", &[], |ctx| spans(ctx, &body));
        assert_eq!(
            found,
            vec![(0, 0)],
            "the first empty match reports, its immediate followers do not"
        );
        let body = body_of("b*", Vec::new());
        let found = with_ctx("ba", &[], |ctx| spans(ctx, &body));
        assert_eq!(
            found,
            vec![(0, 1), (1, 1)],
            "a non-empty match between empties resets the chain"
        );
        let body = body_of("ab", Vec::new());
        let found = with_ctx("abab", &[], |ctx| spans(ctx, &body));
        assert_eq!(found, vec![(0, 2), (2, 4)]);
    }

    #[test]
    fn named_guard_vetoes_candidates_from_the_registry() {
        fn deny(_input: &GuardInput<'_>) -> bool {
            false
        }
        fn allow(_input: &GuardInput<'_>) -> bool {
            true
        }
        let deny: GuardFn = deny;
        let allow: GuardFn = allow;
        let id = GuardId::parse("test-guard").unwrap_or_else(|error| panic!("fixture: {error}"));
        let denying = GuardRegistry::try_new(vec![(id.clone(), deny)])
            .unwrap_or_else(|error| panic!("fixture: {error}"));
        let body = PatternBody::try_new("a", Vec::new(), Some(id.clone()), &denying)
            .unwrap_or_else(|error| panic!("fixture pattern must compile: {error}"));
        let found = with_ctx("aba", &[], |ctx| spans(ctx, &body));
        assert!(found.is_empty(), "a denying guard silences every candidate");
        let missing = PatternBody::try_new("a", Vec::new(), Some(id), &registry());
        assert!(matches!(missing, Err(PatternError::UnknownGuard { .. })));
        let permissive = GuardRegistry::try_new(vec![(
            GuardId::parse("test-guard").unwrap_or_else(|error| panic!("fixture: {error}")),
            allow,
        )])
        .unwrap_or_else(|error| panic!("fixture: {error}"));
        let body = PatternBody::try_new(
            "a",
            Vec::new(),
            Some(GuardId::parse("test-guard").unwrap_or_else(|error| panic!("fixture: {error}"))),
            &permissive,
        )
        .unwrap_or_else(|error| panic!("fixture pattern must compile: {error}"));
        let found = with_ctx("aba", &[], |ctx| spans(ctx, &body));
        assert_eq!(
            found,
            vec![(0, 1), (2, 3)],
            "an allowing guard passes every candidate"
        );
    }

    #[test]
    fn captures_read_back_named_groups_of_each_hit() {
        let body = body_of("(?P<year>\\d{4})-(?P<month>\\d{2})", Vec::new());
        let found = with_ctx("发表于 2016-05 与 1999-12。", &[], |ctx| {
            body.run(ctx)
                .unwrap_or_else(|error| panic!("fixture run must succeed: {error}"))
                .iter()
                .map(|(span, payload)| match payload {
                    HitPayload::Pattern { captures } => {
                        (span.start(), span.end(), captures.clone())
                    }
                    _ => panic!("fixture hits must carry pattern payloads"),
                })
                .collect::<Vec<_>>()
        });
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].0, 4);
        assert_eq!(
            found[0].2,
            vec![
                ("year".to_owned(), "2016".to_owned()),
                ("month".to_owned(), "05".to_owned())
            ]
        );
        assert_eq!(
            found[1].2,
            vec![
                ("year".to_owned(), "1999".to_owned()),
                ("month".to_owned(), "12".to_owned())
            ]
        );
    }
}
