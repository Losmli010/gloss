//! 命名守卫登记：从冗长正则改写成纯函数的启发式判据，一个名字对一个纯函
//! 数，有名字、有单元测试、可进有界证明。登记表是构造期校验的封闭名册——
//! 名字文法与规则号的段文法同源（小写起头、连字小段、首尾不落连字符），
//! 名册按名字字典序存取、名字唯一由构造保证；模式体在构造期解析守卫引用，
//! 运行期不再查表。守卫判定收候选前后的字符、跨度与事实表，返回布尔，不做
//! 输入输出。名册内容随规则迁入批次逐条登记，本件只立机制。

use core::fmt;

use crate::core::span::Span;
use crate::scan::class::Sheets;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GuardId(String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardIdError {
    Empty,
    FirstChar(char),
    Char(char),
    DoubleHyphen,
    TrailingHyphen,
}

impl fmt::Display for GuardIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "guard id is empty"),
            Self::FirstChar(ch) => {
                write!(f, "guard id starts with {ch}, expected a lowercase letter")
            }
            Self::Char(ch) => write!(
                f,
                "guard id carries {ch} outside lowercase letters, digits and hyphens"
            ),
            Self::DoubleHyphen => write!(f, "guard id carries a double hyphen"),
            Self::TrailingHyphen => write!(f, "guard id ends with a hyphen"),
        }
    }
}

impl std::error::Error for GuardIdError {}

impl GuardId {
    pub fn parse(raw: &str) -> Result<Self, GuardIdError> {
        let mut chars = raw.chars();
        let Some(head) = chars.next() else {
            return Err(GuardIdError::Empty);
        };
        if !head.is_ascii_lowercase() {
            return Err(GuardIdError::FirstChar(head));
        }
        let mut previous = head;
        for ch in chars {
            if !(ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-') {
                return Err(GuardIdError::Char(ch));
            }
            if ch == '-' && previous == '-' {
                return Err(GuardIdError::DoubleHyphen);
            }
            previous = ch;
        }
        if previous == '-' {
            return Err(GuardIdError::TrailingHyphen);
        }
        Ok(Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

pub type GuardFn = fn(&GuardInput<'_>) -> bool;

pub struct GuardInput<'a> {
    pub chars: &'a [char],
    pub span: Span,
    pub sheets: &'a Sheets,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardRegistryError {
    Duplicate(GuardId),
}

impl fmt::Display for GuardRegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self::Duplicate(id) = self;
        write!(f, "guard {} is registered more than once", id.as_str())
    }
}

impl std::error::Error for GuardRegistryError {}

#[derive(Debug, Clone, Default)]
pub struct GuardRegistry {
    entries: Vec<(GuardId, GuardFn)>,
}

impl GuardRegistry {
    pub fn try_new(
        entries: impl IntoIterator<Item = (GuardId, GuardFn)>,
    ) -> Result<Self, GuardRegistryError> {
        let mut entries: Vec<(GuardId, GuardFn)> = entries.into_iter().collect();
        entries.sort_by(|left, right| left.0.cmp(&right.0));
        for window in entries.windows(2) {
            if let [first, second] = window
                && first.0 == second.0
            {
                return Err(GuardRegistryError::Duplicate(first.0.clone()));
            }
        }
        Ok(Self { entries })
    }

    pub fn resolve(&self, id: &GuardId) -> Option<GuardFn> {
        self.entries
            .binary_search_by(|(name, _)| name.as_str().cmp(id.as_str()))
            .ok()
            .and_then(|index| self.entries.get(index))
            .map(|(_, func)| *func)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(raw: &str) -> GuardId {
        GuardId::parse(raw).unwrap_or_else(|error| panic!("fixture guard id must parse: {error}"))
    }

    fn guard(_input: &GuardInput<'_>) -> bool {
        true
    }

    #[test]
    fn guard_id_accepts_word_segments_and_rejects_the_rest() {
        for raw in ["sentence-end-punct", "time-phrase-v2", "a", "x1-y2"] {
            assert_eq!(id(raw).as_str(), raw, "{raw} parses to itself");
        }
        assert!(matches!(GuardId::parse(""), Err(GuardIdError::Empty)));
        assert!(matches!(
            GuardId::parse("Sentence-end"),
            Err(GuardIdError::FirstChar('S'))
        ));
        assert!(matches!(
            GuardId::parse("sentence_end"),
            Err(GuardIdError::Char('_'))
        ));
        assert!(matches!(
            GuardId::parse("sen--tence"),
            Err(GuardIdError::DoubleHyphen)
        ));
        assert!(matches!(
            GuardId::parse("sentence-"),
            Err(GuardIdError::TrailingHyphen)
        ));
        assert_eq!(
            GuardId::parse("-sentence"),
            Err(GuardIdError::FirstChar('-'))
        );
    }

    #[test]
    fn guard_registry_resolves_names_and_rejects_duplicates() {
        let first = id("quote-direction");
        let second = id("sentence-end-punct");
        let registered: GuardFn = guard;
        let registry =
            GuardRegistry::try_new(vec![(first.clone(), registered), (second, registered)])
                .unwrap_or_else(|error| panic!("fixture registry must build: {error}"));
        assert_eq!(registry.len(), 2);
        assert!(registry.resolve(&first).is_some());
        assert!(registry.resolve(&id("quote-direction")).is_some());
        assert!(registry.resolve(&id("absent-guard")).is_none());
        let registered: GuardFn = guard;
        let duplicated = GuardRegistry::try_new(vec![
            (first.clone(), registered),
            (first.clone(), registered),
        ]);
        assert!(matches!(duplicated, Err(GuardRegistryError::Duplicate(_))));
        assert!(
            GuardRegistryError::Duplicate(first)
                .to_string()
                .contains("more than once")
        );
    }

    #[test]
    fn guard_registry_defaults_to_empty_and_stays_inert() {
        let registry = GuardRegistry::default();
        assert!(registry.is_empty());
        assert!(registry.resolve(&id("anything")).is_none());
        let built = GuardRegistry::try_new(Vec::new())
            .unwrap_or_else(|error| panic!("empty registry must build: {error}"));
        assert!(built.is_empty());
    }
}
