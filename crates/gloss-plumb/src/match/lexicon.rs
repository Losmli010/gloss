//! 字符、词表与文字段三个键面匹配器。字符表一键一目标，逐字符查表，命中
//! 即单字符跨度，可携带命名守卫（候选逐个过守卫，否决即弃）；词表是一组词
//! 改成一个目标或只报，走长键优先的交替式——同位优先命中长键，整表编译成
//! 一个正则、一次扫描取跨度，不逐键扫描；文字段是固定的字面段，滑窗逐位比
//! 对。三件的键面在构造期校验：空表、空键、重复键、名册外守卫与空字面段都
//! 拒绝，不静默代修；触发表读键面首字符，与匹配同源编译。

use regex::Regex;

#[cfg(test)]
use super::TargetLang;
use super::firstset::FirstSet;
use super::named::{GuardId, GuardInput, GuardRegistry};
use super::{Body, HitError, HitPayload, MatchCtx};
use crate::core::span::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LexiconError {
    UnknownGuard { guard: String },
    EmptyKeys,
    EmptyTerm { index: usize },
    DuplicateTerm { term: String },
    EmptyLiteral,
    Syntax { message: String },
}

impl core::fmt::Display for LexiconError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::EmptyKeys => write!(f, "the key face is empty"),
            Self::EmptyTerm { index } => write!(f, "term {index} of the key face is empty"),
            Self::DuplicateTerm { term } => {
                write!(f, "term {term:?} appears more than once in the key face")
            }
            Self::EmptyLiteral => write!(f, "the literal segment is empty"),
            Self::UnknownGuard { guard } => {
                write!(f, "guard {guard:?} is not in the registry")
            }
            Self::Syntax { message } => {
                write!(f, "the term alternation does not compile: {message}")
            }
        }
    }
}

impl std::error::Error for LexiconError {}

#[derive(Debug, Clone)]
pub struct CharsBody {
    keys: Vec<char>,
    guard: Option<GuardId>,
    registry: GuardRegistry,
    first: FirstSet,
}

impl CharsBody {
    pub fn try_new(
        keys: &[char],
        guard: Option<GuardId>,
        registry: &GuardRegistry,
    ) -> Result<Self, LexiconError> {
        if keys.is_empty() {
            return Err(LexiconError::EmptyKeys);
        }
        if let Some(id) = &guard
            && registry.resolve(id).is_none()
        {
            return Err(LexiconError::UnknownGuard {
                guard: id.as_str().to_owned(),
            });
        }
        let mut sorted: Vec<char> = keys.to_vec();
        sorted.sort_unstable();
        let duplicated = sorted
            .windows(2)
            .find(|pair| pair.first() == pair.get(1))
            .and_then(|pair| pair.first().copied());
        if let Some(found) = duplicated {
            return Err(LexiconError::DuplicateTerm {
                term: found.to_string(),
            });
        }
        let first = FirstSet::from_chars(sorted.iter().copied());
        Ok(Self {
            keys: sorted,
            guard,
            registry: registry.clone(),
            first,
        })
    }

    pub fn keys(&self) -> &[char] {
        &self.keys
    }
}

impl Body for CharsBody {
    fn first_set(&self) -> &FirstSet {
        &self.first
    }

    fn run(&self, ctx: &MatchCtx<'_>) -> Result<Vec<(Span, HitPayload)>, HitError> {
        let mut out = Vec::new();
        for (index, ch) in ctx.chars.iter().enumerate() {
            if self.keys.binary_search(ch).is_err() {
                continue;
            }
            if let Some(guard) = &self.guard
                && let Some(func) = self.registry.resolve(guard)
            {
                let Ok(span) = Span::new(index, index + 1) else {
                    continue;
                };
                let input = GuardInput {
                    chars: ctx.chars,
                    span,
                    sheets: ctx.sheets,
                };
                if !func(&input) {
                    continue;
                }
            }
            if let Ok(span) = Span::new(index, index + 1) {
                out.push((span, HitPayload::Char { found: *ch }));
            }
        }
        Ok(out)
    }
}

#[derive(Debug, Clone)]
pub struct TermsBody {
    keys: Vec<String>,
    regex: Regex,
    guard: Option<GuardId>,
    registry: GuardRegistry,
    first: FirstSet,
}

impl TermsBody {
    pub fn try_new(
        terms: &[String],
        guard: Option<GuardId>,
        registry: &GuardRegistry,
    ) -> Result<Self, LexiconError> {
        if terms.is_empty() {
            return Err(LexiconError::EmptyKeys);
        }
        if let Some(id) = &guard
            && registry.resolve(id).is_none()
        {
            return Err(LexiconError::UnknownGuard {
                guard: id.as_str().to_owned(),
            });
        }
        for (index, term) in terms.iter().enumerate() {
            if term.is_empty() {
                return Err(LexiconError::EmptyTerm { index });
            }
        }
        let mut keys: Vec<String> = terms.to_vec();
        keys.sort_by(|left, right| {
            right
                .chars()
                .count()
                .cmp(&left.chars().count())
                .then_with(|| left.cmp(right))
        });
        let duplicated = keys
            .windows(2)
            .find(|pair| pair.first() == pair.get(1))
            .and_then(|pair| pair.first().cloned());
        if let Some(term) = duplicated {
            return Err(LexiconError::DuplicateTerm { term });
        }
        let joined = keys
            .iter()
            .map(|term| regex::escape(term))
            .collect::<Vec<_>>()
            .join("|");
        let regex = Regex::new(&joined).map_err(|error| LexiconError::Syntax {
            message: error.to_string(),
        })?;
        let first = FirstSet::from_chars(keys.iter().filter_map(|term| term.chars().next()));
        Ok(Self {
            keys,
            regex,
            guard,
            registry: registry.clone(),
            first,
        })
    }

    pub fn keys(&self) -> &[String] {
        &self.keys
    }
}

impl Body for TermsBody {
    fn first_set(&self) -> &FirstSet {
        &self.first
    }

    fn run(&self, ctx: &MatchCtx<'_>) -> Result<Vec<(Span, HitPayload)>, HitError> {
        let mut out = Vec::new();
        'scan: for found in self.regex.find_iter(&ctx.hay.text) {
            let start = ctx.hay.char_of(found.start());
            let end = ctx.hay.char_of(found.end());
            if let Some(guard) = &self.guard
                && let Some(func) = self.registry.resolve(guard)
            {
                let Ok(span) = Span::new(start, end) else {
                    continue;
                };
                let input = GuardInput {
                    chars: ctx.chars,
                    span,
                    sheets: ctx.sheets,
                };
                if !func(&input) {
                    continue 'scan;
                }
            }
            let matched = ctx.chars.get(start..end).unwrap_or(&[]);
            let index = match self
                .keys
                .iter()
                .position(|term| term.chars().eq(matched.iter().copied()))
            {
                Some(index) => index,
                None => continue,
            };
            if let Ok(span) = Span::new(start, end) {
                out.push((span, HitPayload::Term { index }));
            }
        }
        Ok(out)
    }
}

#[derive(Debug, Clone)]
pub struct TextBody {
    literal: Vec<char>,
    first: FirstSet,
}

impl TextBody {
    pub fn try_new(literal: &str) -> Result<Self, LexiconError> {
        let chars: Vec<char> = literal.chars().collect();
        if chars.is_empty() {
            return Err(LexiconError::EmptyLiteral);
        }
        let first = FirstSet::from_chars(chars.iter().copied().take(1));
        Ok(Self {
            literal: chars,
            first,
        })
    }

    pub fn literal(&self) -> &[char] {
        &self.literal
    }
}

impl Body for TextBody {
    fn first_set(&self) -> &FirstSet {
        &self.first
    }

    fn run(&self, ctx: &MatchCtx<'_>) -> Result<Vec<(Span, HitPayload)>, HitError> {
        let width = self.literal.len();
        let mut out = Vec::new();
        for start in 0..=ctx.chars.len().saturating_sub(width) {
            if ctx.chars.get(start..start + width) == Some(self.literal.as_slice())
                && let Ok(span) = Span::new(start, start + width)
            {
                out.push((span, HitPayload::Text));
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::super::Haystack;
    use super::*;
    use crate::scan::class::Sheets;
    use crate::scan::structure;

    fn spans_of(raw: &str, body: &impl Body) -> Vec<(usize, usize)> {
        let chars: Vec<char> = raw.chars().collect();
        let sheets = Sheets::minimal();
        let built = structure(&chars, &sheets, &[])
            .unwrap_or_else(|error| panic!("fixture structure must build: {error}"));
        let hay = Haystack::of(&chars);
        let ctx = MatchCtx::new(&chars, &built, &sheets, &hay, TargetLang::Zh);
        body.run(&ctx)
            .unwrap_or_else(|error| panic!("fixture run must succeed: {error}"))
            .iter()
            .map(|(span, _)| (span.start(), span.end()))
            .collect()
    }

    fn terms(keys: &[&str]) -> TermsBody {
        let owned: Vec<String> = keys.iter().map(|key| (*key).to_owned()).collect();
        TermsBody::try_new(&owned, None, &GuardRegistry::default())
            .unwrap_or_else(|error| panic!("fixture terms must compile: {error}"))
    }

    #[test]
    fn char_table_hits_every_registered_char_once_per_position() {
        let body = CharsBody::try_new(&['，', 'y'], None, &GuardRegistry::default())
            .unwrap_or_else(|error| panic!("fixture: {error}"));
        assert_eq!(body.keys(), &['y', '，'], "keys read back sorted");
        assert_eq!(spans_of("a，y，", &body), vec![(1, 2), (2, 3), (3, 4)]);
        assert_eq!(spans_of("x", &body), vec![]);
    }

    #[test]
    fn char_table_rejects_empty_and_duplicated_key_faces() {
        assert!(matches!(
            CharsBody::try_new(&[], None, &GuardRegistry::default()),
            Err(LexiconError::EmptyKeys)
        ));
        assert!(matches!(
            CharsBody::try_new(&['a', 'b', 'a'], None, &GuardRegistry::default()),
            Err(LexiconError::DuplicateTerm { .. })
        ));
        assert!(
            LexiconError::EmptyKeys.to_string().contains("empty"),
            "the error is readable"
        );
    }

    #[test]
    fn terms_hit_the_longest_key_at_each_position() {
        let body = terms(&["kWh", "kW", "MHz"]);
        let chars: Vec<char> = "一只kW，两只kWh，MHz。".chars().collect();
        let sheets = Sheets::minimal();
        let built = structure(&chars, &sheets, &[])
            .unwrap_or_else(|error| panic!("fixture structure must build: {error}"));
        let hay = Haystack::of(&chars);
        let ctx = MatchCtx::new(&chars, &built, &sheets, &hay, TargetLang::Zh);
        let found: Vec<(usize, usize, usize)> = body
            .run(&ctx)
            .unwrap_or_else(|error| panic!("fixture run must succeed: {error}"))
            .iter()
            .map(|(span, payload)| match payload {
                HitPayload::Term { index } => (span.start(), span.end(), *index),
                _ => panic!("fixture hits must be terms"),
            })
            .collect();
        assert_eq!(found, vec![(2, 4, 2), (7, 10, 1), (11, 14, 0)]);
        assert_eq!(
            body.keys(),
            &["MHz".to_owned(), "kWh".to_owned(), "kW".to_owned()],
            "keys read back longest first, ties broken lexicographically"
        );
    }

    #[test]
    fn terms_reject_empty_and_duplicated_key_faces() {
        assert!(matches!(
            TermsBody::try_new(&[String::new()], None, &GuardRegistry::default()),
            Err(LexiconError::EmptyTerm { index: 0 })
        ));
        assert!(matches!(
            TermsBody::try_new(&[], None, &GuardRegistry::default()),
            Err(LexiconError::EmptyKeys)
        ));
        assert!(matches!(
            TermsBody::try_new(
                &["ab".to_owned(), "ab".to_owned()],
                None,
                &GuardRegistry::default()
            ),
            Err(LexiconError::DuplicateTerm { .. })
        ));
        assert!(
            LexiconError::DuplicateTerm {
                term: "ab".to_owned()
            }
            .to_string()
            .contains("ab")
        );
    }

    #[test]
    fn text_literal_hits_each_occurrence_exactly() {
        let body = TextBody::try_new("10-20").unwrap_or_else(|error| panic!("fixture: {error}"));
        assert_eq!(body.literal(), &['1', '0', '-', '2', '0']);
        assert_eq!(spans_of("x10-20y10-20", &body), vec![(1, 6), (7, 12)]);
        assert_eq!(spans_of("10-2", &body), vec![]);
    }

    #[test]
    fn text_literal_rejects_the_empty_segment() {
        assert!(matches!(
            TextBody::try_new(""),
            Err(LexiconError::EmptyLiteral)
        ));
        assert!(
            LexiconError::EmptyLiteral.to_string().contains("literal"),
            "the error is readable"
        );
    }
}
