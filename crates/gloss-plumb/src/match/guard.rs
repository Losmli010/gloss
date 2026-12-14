//! 守卫体：保护区规则的匹配器——主模式加逐条豁免模式各自编译成一个模式体，
//! 命中取各部件的并集。守卫体不产出编辑：命中跨度由运行入口装配成保护区，
//! 撞进保护区的候选在裁决层让开并留一条可见诊断；豁免条目的匹配式同过线性
//! 门，写进环视或反向引用的条目装不进包，保证由构造成立。

#[cfg(test)]
use super::TargetLang;
use super::firstset::FirstSet;
use super::pattern::{PatternBody, PatternError};
use super::{Body, HitError, HitPayload, MatchCtx};
use crate::core::span::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardError {
    Empty,
    Parts(Vec<PatternError>),
}

impl core::fmt::Display for GuardError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Empty => write!(f, "the guard declares no matching part"),
            Self::Parts(errors) => {
                write!(f, "the guard parts failed to compile: {errors:?}")
            }
        }
    }
}

impl std::error::Error for GuardError {}

#[derive(Debug, Clone)]
pub struct GuardBody {
    parts: Vec<PatternBody>,
    first: FirstSet,
}

impl GuardBody {
    pub fn try_new(parts: Vec<PatternBody>) -> Result<Self, GuardError> {
        if parts.is_empty() {
            return Err(GuardError::Empty);
        }
        let mut first = FirstSet::from_chars(std::iter::empty::<char>());
        for part in &parts {
            first.union(part.first_set());
        }
        Ok(Self { parts, first })
    }

    pub(super) fn zone_spans(&self, ctx: &MatchCtx<'_>) -> Result<Vec<Span>, HitError> {
        let mut spans: Vec<Span> = Vec::new();
        for part in &self.parts {
            spans.extend(part.run(ctx)?.into_iter().map(|(span, _)| span));
        }
        spans.sort_by_key(|span| (span.start(), span.end()));
        let mut merged: Vec<Span> = Vec::with_capacity(spans.len());
        for span in spans {
            match merged.last_mut() {
                Some(last) if span.start() <= last.end() => {
                    if span.end() > last.end()
                        && let Ok(joined) = Span::new(last.start(), span.end())
                    {
                        *last = joined;
                    }
                }
                _ => merged.push(span),
            }
        }
        Ok(merged)
    }
}

impl Body for GuardBody {
    fn first_set(&self) -> &FirstSet {
        &self.first
    }

    fn run(&self, ctx: &MatchCtx<'_>) -> Result<Vec<(Span, HitPayload)>, HitError> {
        let mut out = Vec::new();
        for span in self.zone_spans(ctx)? {
            out.push((span, HitPayload::Text));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::super::named::GuardRegistry;
    use super::super::pattern::PatternBody;
    use super::*;
    use crate::context::{Predicate, PredicateSpec, Side};
    use crate::r#match::Haystack;
    use crate::scan::class::Sheets;
    use crate::scan::structure;

    fn registry() -> GuardRegistry {
        GuardRegistry::default()
    }

    fn part(pattern: &str) -> PatternBody {
        PatternBody::try_new(pattern, Vec::new(), None, &registry())
            .unwrap_or_else(|error| panic!("fixture part must compile: {error}"))
    }

    fn with_ctx(raw: &str, inspect: impl FnOnce(&MatchCtx<'_>)) {
        let chars: Vec<char> = raw.chars().collect();
        let sheets = Sheets::minimal();
        let built = structure(&chars, &sheets, &[])
            .unwrap_or_else(|error| panic!("fixture structure must build: {error}"));
        let hay = Haystack::of(&chars);
        inspect(&MatchCtx::new(
            &chars,
            &built,
            &sheets,
            &hay,
            TargetLang::Zh,
        ));
    }

    #[test]
    fn guard_zones_merge_part_hits_into_ordered_spans() {
        let body = GuardBody::try_new(vec![part("01\\d-\\d"), part("978-\\d")])
            .unwrap_or_else(|error| panic!("fixture guard must build: {error}"));
        with_ctx("电话010-88842603与ISBN 978-0143122791。", |ctx| {
            let zones = body
                .zone_spans(ctx)
                .unwrap_or_else(|error| panic!("fixture zones must build: {error}"));
            let spans: Vec<(usize, usize)> = zones
                .iter()
                .map(|span| (span.start(), span.end()))
                .collect();
            assert_eq!(
                spans,
                vec![(2, 7), (20, 25)],
                "each part reports its own short zone"
            );
        });
    }

    #[test]
    fn adjacent_zone_hits_join_into_one_span() {
        let body = GuardBody::try_new(vec![part("a-"), part("b-")])
            .unwrap_or_else(|error| panic!("fixture guard must build: {error}"));
        with_ctx("ab-", |ctx| {
            let zones = body
                .zone_spans(ctx)
                .unwrap_or_else(|error| panic!("fixture zones must build: {error}"));
            assert_eq!(zones.len(), 1, "touching spans join");
        });
    }

    #[test]
    fn guard_body_refuses_an_empty_part_list() {
        assert!(matches!(
            GuardBody::try_new(Vec::new()),
            Err(GuardError::Empty)
        ));
        assert!(
            GuardError::Empty.to_string().contains("no matching part"),
            "the error names the cause"
        );
    }

    #[test]
    fn guard_part_predicates_veto_only_their_own_part() {
        let raw = "13-乙";
        let chars: Vec<char> = raw.chars().collect();
        let sheets = Sheets::minimal();
        let built = structure(&chars, &sheets, &[])
            .unwrap_or_else(|error| panic!("fixture structure must build: {error}"));
        let hay = Haystack::of(&chars);
        let ctx = MatchCtx::new(&chars, &built, &sheets, &hay, TargetLang::Zh);
        let plain = part("\\d-");
        let gated = {
            let veto = Predicate::try_new(
                Side::Before,
                PredicateSpec::RejectPattern("[0-9]".to_owned()),
            )
            .unwrap_or_else(|error| panic!("fixture predicate must build: {error}"));
            PatternBody::try_new("\\d-", vec![veto], None, &registry())
                .unwrap_or_else(|error| panic!("fixture part must compile: {error}"))
        };
        let open = GuardBody::try_new(vec![plain])
            .unwrap_or_else(|error| panic!("fixture guard must build: {error}"));
        let gated = GuardBody::try_new(vec![gated])
            .unwrap_or_else(|error| panic!("fixture guard must build: {error}"));
        assert_eq!(
            open.zone_spans(&ctx)
                .unwrap_or_else(|error| panic!("fixture zones must build: {error}"))
                .len(),
            1,
            "the ungated part reports the digit hit"
        );
        assert!(
            gated
                .zone_spans(&ctx)
                .unwrap_or_else(|error| panic!("fixture zones must build: {error}"))
                .is_empty(),
            "the digit-preceded candidate is vetoed, so the part stays silent"
        );
    }
}
