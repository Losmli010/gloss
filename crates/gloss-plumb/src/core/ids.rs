//! 标识文法：规则号与档案号两个新类型，解析即校验，非法形态装不进来。
//!
//! 规则号三段点分：组号取在册六组加自有组的封闭集（第一到第五组、文献组、
//! 自有组），组号连三位序号成头段，组词与短名是小写字母开头的连字小段——
//! 段内字母数字相连、段间以连字号线分，头尾不落连字符。前六组与迁移来源
//! 的规则号逐字相同，语料差分不必换算。
//!
//! 档案号是下划线分节的小写标识：字母起头，后接字母、数字与下划线。两号
//! 的全序就是字符串字典序，供排序键直接取用。

use core::fmt;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RuleId(String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleIdError {
    Empty,
    SegmentCount(usize),
    UnknownGroup(String),
    OrdinalFormat(String),
    GroupWordFormat(String),
    ShortNameFormat(String),
}

impl fmt::Display for RuleIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "rule id is empty"),
            Self::SegmentCount(count) => {
                write!(f, "rule id has {count} dot segments, expected three")
            }
            Self::UnknownGroup(group) => write!(f, "rule group {group} is not in the closed set"),
            Self::OrdinalFormat(raw) => write!(f, "rule ordinal {raw} is not three digits"),
            Self::GroupWordFormat(raw) => write!(f, "rule group word {raw} is malformed"),
            Self::ShortNameFormat(raw) => write!(f, "rule short name {raw} is malformed"),
        }
    }
}

impl std::error::Error for RuleIdError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileIdError {
    Empty,
    FirstChar(char),
    Char(char),
}

impl fmt::Display for ProfileIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "profile id is empty"),
            Self::FirstChar(ch) => write!(
                f,
                "profile id starts with {ch}, expected a lowercase letter"
            ),
            Self::Char(ch) => write!(
                f,
                "profile id carries {ch} outside lowercase letters, digits and underscores"
            ),
        }
    }
}

impl std::error::Error for ProfileIdError {}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProfileId(String);

impl RuleId {
    pub fn parse(raw: &str) -> Result<Self, RuleIdError> {
        if raw.is_empty() {
            return Err(RuleIdError::Empty);
        }
        let segments: Vec<&str> = raw.split('.').collect();
        let [head, group_word, short_name] = segments.as_slice() else {
            return Err(RuleIdError::SegmentCount(segments.len()));
        };
        let (group, ordinal) = head
            .split_once('-')
            .ok_or_else(|| RuleIdError::UnknownGroup((*head).to_owned()))?;
        if !matches!(group, "C1" | "C2" | "C3" | "C4" | "C5" | "REF" | "CUS") {
            return Err(RuleIdError::UnknownGroup(group.to_owned()));
        }
        if ordinal.len() != 3 || !ordinal.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(RuleIdError::OrdinalFormat(ordinal.to_owned()));
        }
        if !is_word_segment(group_word) {
            return Err(RuleIdError::GroupWordFormat((*group_word).to_owned()));
        }
        if !is_word_segment(short_name) {
            return Err(RuleIdError::ShortNameFormat((*short_name).to_owned()));
        }
        Ok(Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl ProfileId {
    pub fn parse(raw: &str) -> Result<Self, ProfileIdError> {
        let mut chars = raw.chars();
        let head = chars.next().ok_or(ProfileIdError::Empty)?;
        if !head.is_ascii_lowercase() {
            return Err(ProfileIdError::FirstChar(head));
        }
        for ch in chars {
            if !(ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_') {
                return Err(ProfileIdError::Char(ch));
            }
        }
        Ok(Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_word_segment(raw: &str) -> bool {
    let mut chars = raw.chars();
    let Some(head) = chars.next() else {
        return false;
    };
    if !head.is_ascii_lowercase() {
        return false;
    }
    let mut previous = head;
    for ch in chars {
        let legal =
            ch.is_ascii_lowercase() || ch.is_ascii_digit() || (ch == '-' && previous != '-');
        if !legal {
            return false;
        }
        previous = ch;
    }
    previous != '-'
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(raw: &str) -> RuleId {
        RuleId::parse(raw).unwrap_or_else(|error| panic!("fixture rule id must parse: {error}"))
    }

    fn profile(raw: &str) -> ProfileId {
        ProfileId::parse(raw)
            .unwrap_or_else(|error| panic!("fixture profile id must parse: {error}"))
    }

    #[test]
    fn rule_id_accepts_canonical_forms() {
        for raw in [
            "C1-001.character.zero-width-space",
            "C5-032.mixed.paren-latin-strip",
            "C2-022.punctuation.quote-straight",
            "C3-040.numeral.ratio-colon-mix",
            "C4-048.style.figure-ref-void",
            "REF-012.refs.book-title",
            "CUS-001.custom.allow-complement",
            "CUS-010.custom.gloss-anchor",
        ] {
            assert_eq!(rule(raw).as_str(), raw, "{raw} parses to itself");
        }
    }

    #[test]
    fn rule_id_rejects_groups_outside_the_closed_set() {
        for raw in [
            "X1-001.group.short",
            "c1-001.character.zero-width-space",
            "C6-001.group.short",
        ] {
            assert!(RuleId::parse(raw).is_err(), "{raw} must be rejected");
        }
        assert!(
            RuleId::parse("C101.group.short").is_err(),
            "a head without a hyphen is no group"
        );
    }

    #[test]
    fn rule_id_requires_three_digits_after_the_group() {
        assert!(RuleId::parse("C1-01.character.short").is_err());
        assert!(RuleId::parse("C1-0001.character.short").is_err());
        assert!(RuleId::parse("C1-abc.character.short").is_err());
        assert!(RuleId::parse("C1-12a.character.short").is_err());
    }

    #[test]
    fn rule_id_requires_three_dot_segments() {
        assert!(matches!(
            RuleId::parse("C1-001.character"),
            Err(RuleIdError::SegmentCount(2))
        ));
        assert!(matches!(
            RuleId::parse("C1-001.character.short.extra"),
            Err(RuleIdError::SegmentCount(4))
        ));
        assert!(matches!(RuleId::parse(""), Err(RuleIdError::Empty)));
    }

    #[test]
    fn rule_id_word_segments_must_start_and_end_alphanumeric() {
        assert!(RuleId::parse("C1-001.-character.short").is_err());
        assert!(RuleId::parse("C1-001.character-.short").is_err());
        assert!(RuleId::parse("C1-001.char--acter.short").is_err());
        assert!(RuleId::parse("C1-001.Character.short").is_err());
        assert!(RuleId::parse("C1-001.character.-short").is_err());
        assert!(RuleId::parse("C1-001.character.short-").is_err());
        assert!(RuleId::parse("C1-001..short").is_err());
        assert!(RuleId::parse("C1-001.character0.short").is_ok());
        assert!(RuleId::parse("C1-001.character.heteronym-gf1001").is_ok());
        assert!(RuleId::parse("C1-028.character.heteronym-gf1001").is_ok());
    }

    #[test]
    fn rule_ids_order_lexicographically() {
        let mut ids = [
            rule("REF-001.refs.title"),
            rule("C2-010.punctuation.a"),
            rule("CUS-001.custom.allow-complement"),
            rule("C2-009.punctuation.a"),
        ];
        ids.sort_unstable();
        let order: Vec<&str> = ids.iter().map(|id| id.as_str()).collect();
        assert_eq!(
            order,
            [
                "C2-009.punctuation.a",
                "C2-010.punctuation.a",
                "CUS-001.custom.allow-complement",
                "REF-001.refs.title",
            ]
        );
    }

    #[test]
    fn profile_id_accepts_the_sample_forms() {
        for raw in ["popup_zh_plain", "popup_en_plain", "repo_zh_document", "a"] {
            assert_eq!(profile(raw).as_str(), raw, "{raw} parses to itself");
        }
    }

    #[test]
    fn profile_id_rejects_malformed_shapes() {
        assert!(matches!(ProfileId::parse(""), Err(ProfileIdError::Empty)));
        assert!(matches!(
            ProfileId::parse("Popup_zh"),
            Err(ProfileIdError::FirstChar('P'))
        ));
        assert!(matches!(
            ProfileId::parse("_popup"),
            Err(ProfileIdError::FirstChar('_'))
        ));
        assert!(matches!(
            ProfileId::parse("popup-zh"),
            Err(ProfileIdError::Char('-'))
        ));
        assert!(matches!(
            ProfileId::parse("popup中文"),
            Err(ProfileIdError::Char('中'))
        ));
        assert_eq!(
            profile("popup_2nd").as_str(),
            "popup_2nd",
            "digits after the head are legal"
        );
    }
}
