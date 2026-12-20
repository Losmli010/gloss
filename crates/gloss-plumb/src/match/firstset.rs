//! 首字符集：一个匹配器可能以哪些字符起手。组合预筛由同一批模式编译——
//! 触发表读各匹配器的首字符集而不是手写触发条件，手写的触发面一旦写窄就是
//! 静默漏判。模式的集合从解析器的高级中间表示折出：交替取并、连接沿前缀走
//! 到第一段不可空的为止、重复沿用子式、断言零宽放行；可匹配空串的模式处处
//! 可能起手，交回全域。结构面构件（字符表、词表、文字段、配对检出与范围记
//! 号）的集合由各自的键面直接给出。判据是可靠的高估——漏一个起手字符就是
//! 漏判，宁多触发不可写窄；可靠性与性质测试对齐：正则任何命中的起点字符必
//! 须落在集合内。

use regex_syntax::hir::{Class, Hir, HirKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstSet {
    ranges: Vec<(u32, u32)>,
    any: bool,
}

impl FirstSet {
    pub fn any() -> Self {
        Self {
            ranges: Vec::new(),
            any: true,
        }
    }

    pub fn empty() -> &'static Self {
        static EMPTY: std::sync::OnceLock<FirstSet> = std::sync::OnceLock::new();
        EMPTY.get_or_init(|| Self {
            ranges: Vec::new(),
            any: false,
        })
    }

    pub fn from_chars(chars: impl IntoIterator<Item = char>) -> Self {
        let mut ranges: Vec<(u32, u32)> =
            chars.into_iter().map(|ch| (ch as u32, ch as u32)).collect();
        ranges.sort_unstable();
        ranges.dedup();
        Self { ranges, any: false }
    }

    pub fn of_pattern(hir: &Hir) -> Self {
        let (mut ranges, can_empty) = walk(hir);
        if can_empty {
            return Self::any();
        }
        ranges.sort_unstable();
        merge(&mut ranges);
        Self { ranges, any: false }
    }

    pub fn is_any(&self) -> bool {
        self.any
    }

    pub fn ranges(&self) -> &[(u32, u32)] {
        &self.ranges
    }

    pub fn union(&mut self, other: &Self) {
        if other.any {
            self.any = true;
            self.ranges.clear();
            return;
        }
        if self.any {
            return;
        }
        self.ranges.extend_from_slice(other.ranges());
        self.ranges.sort_unstable();
        merge(&mut self.ranges);
    }
}

fn walk(hir: &Hir) -> (Vec<(u32, u32)>, bool) {
    match hir.kind() {
        HirKind::Empty | HirKind::Look(_) => (Vec::new(), true),
        HirKind::Literal(literal) => match core::str::from_utf8(&literal.0) {
            Ok(text) => match text.chars().next() {
                Some(ch) => (vec![(ch as u32, ch as u32)], false),
                None => (Vec::new(), true),
            },
            Err(_) => (full_range(), false),
        },
        HirKind::Class(class) => match class {
            Class::Unicode(ranges) => (
                ranges
                    .iter()
                    .map(|range| (range.start() as u32, range.end() as u32))
                    .collect(),
                false,
            ),
            Class::Bytes(_) => (full_range(), false),
        },
        HirKind::Repetition(rep) => {
            let (ranges, can_empty) = walk(&rep.sub);
            (ranges, can_empty || rep.min == 0)
        }
        HirKind::Capture(cap) => walk(&cap.sub),
        HirKind::Concat(subs) => {
            let mut ranges = Vec::new();
            let mut can_empty = true;
            for sub in subs {
                let (child, empty) = walk(sub);
                ranges.extend(child);
                if !empty {
                    can_empty = false;
                    break;
                }
            }
            (ranges, can_empty)
        }
        HirKind::Alternation(subs) => {
            let mut ranges = Vec::new();
            let mut can_empty = false;
            for sub in subs {
                let (child, empty) = walk(sub);
                ranges.extend(child);
                can_empty = can_empty || empty;
            }
            (ranges, can_empty)
        }
    }
}

fn full_range() -> Vec<(u32, u32)> {
    vec![(0, char::MAX as u32)]
}

fn merge(ranges: &mut Vec<(u32, u32)>) {
    let mut merged: Vec<(u32, u32)> = Vec::with_capacity(ranges.len());
    for &(start, end) in ranges.iter() {
        match merged.last_mut() {
            Some(last) if start <= last.1.saturating_add(1) => {
                if end > last.1 {
                    last.1 = end;
                }
            }
            _ => merged.push((start, end)),
        }
    }
    *ranges = merged;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(pattern: &str) -> FirstSet {
        let hir = regex_syntax::parse(pattern)
            .unwrap_or_else(|error| panic!("fixture pattern must parse: {error}"));
        FirstSet::of_pattern(&hir)
    }

    fn holds(set: &FirstSet, ch: char) -> bool {
        if set.is_any() {
            return true;
        }
        let code = ch as u32;
        set.ranges()
            .iter()
            .any(|&(start, end)| code >= start && code <= end)
    }

    fn chars_of(raw: &str) -> Vec<char> {
        raw.chars().collect()
    }

    #[test]
    fn first_set_reads_literals_classes_alternations_and_anchors() {
        assert_eq!(set("ab").ranges(), &[(b'a' as u32, b'a' as u32)]);
        assert_eq!(set("[0-9]x").ranges(), &[(b'0' as u32, b'9' as u32)]);
        assert_eq!(
            set("abc|xyz").ranges(),
            &[(b'a' as u32, b'a' as u32), (b'x' as u32, b'x' as u32)]
        );
        assert_eq!(
            set("^[0-9]+").ranges(),
            &[(b'0' as u32, b'9' as u32)],
            "the text-start anchor does not constrain the first char"
        );
        assert_eq!(set("\\bx").ranges(), &[(b'x' as u32, b'x' as u32)]);
        let folded = set("(?i)abc");
        assert!(
            holds(&folded, 'a') && holds(&folded, 'A'),
            "case folding widens the first char"
        );
        let cjk = set("[一-龥]");
        assert!(holds(&cjk, '一') && holds(&cjk, '龥') && !holds(&cjk, 'a'));
    }

    #[test]
    fn empty_able_repetitions_and_lookarounds_open_the_set_to_everywhere() {
        assert!(set("a*").is_any(), "a* can match the empty string");
        assert!(set("(?:ab|)*").is_any());
        assert!(!set("a+b").is_any(), "a+ always consumes a char");
        assert!(
            !set("a*b").is_any(),
            "a repetition that can be empty still needs its tail"
        );
        let anchored_head = set("\\bab+");
        assert!(!anchored_head.is_any());
        assert!(holds(&anchored_head, 'a'));
    }

    #[test]
    fn concat_follows_prefixes_until_one_element_consumes() {
        let optional = set("x?y");
        assert!(holds(&optional, 'x') && holds(&optional, 'y'));
        let zero_width_head = set("(?:^|\\b)z");
        assert!(holds(&zero_width_head, 'z'));
    }

    #[test]
    fn structural_sets_come_from_their_key_faces() {
        let keys = FirstSet::from_chars(chars_of("kWhMZ"));
        assert!(holds(&keys, 'k') && holds(&keys, 'M') && !holds(&keys, 'm'));
        assert_eq!(
            keys.ranges(),
            &[
                (b'M' as u32, b'M' as u32),
                (b'W' as u32, b'W' as u32),
                (b'Z' as u32, b'Z' as u32),
                (b'h' as u32, b'h' as u32),
                (b'k' as u32, b'k' as u32),
            ]
        );
        let empty = FirstSet::from_chars(chars_of(""));
        assert!(
            !empty.is_any() && !holds(&empty, 'a'),
            "an empty key face starts nothing, so nothing triggers"
        );
        assert!(!FirstSet::from_chars(chars_of("a")).is_any());
    }

    #[test]
    fn membership_covers_range_edges_and_gaps() {
        let set = set("[a-cx-z]");
        for ch in ['a', 'b', 'c', 'x', 'y', 'z'] {
            assert!(holds(&set, ch), "{ch} is inside");
        }
        for ch in ['d', 'w', '0', '中'] {
            assert!(!holds(&set, ch), "{ch} is outside");
        }
    }

    #[test]
    fn any_set_holds_everything_and_reads_back_its_flag() {
        let set = FirstSet::any();
        assert!(set.is_any());
        assert!(set.ranges().is_empty());
        for ch in ['a', '中', '\u{10FFFF}', '\0'] {
            assert!(holds(&set, ch), "an any set holds {ch:?}");
        }
    }
}

#[cfg(test)]
mod prop {
    use super::FirstSet;
    use proptest::prelude::*;
    use regex::Regex;

    fn leaf() -> impl Strategy<Value = String> {
        prop_oneof![
            4 => prop::char::range('a', 'e').prop_map(|ch| regex::escape(&ch.to_string())),
            2 => Just("[a-e]".to_string()),
            1 => Just("\\d".to_string()),
            1 => Just("\\w".to_string()),
        ]
    }

    fn piece() -> impl Strategy<Value = String> {
        prop_oneof![
            6 => leaf(),
            1 => leaf().prop_map(|leaf| format!("(?:{leaf})?")),
            1 => leaf().prop_map(|leaf| format!("{leaf}*")),
            1 => leaf().prop_map(|leaf| format!("{leaf}+")),
            2 => prop::collection::vec(leaf(), 2..4)
                .prop_map(|leaves| leaves.join("|")),
        ]
    }

    fn pattern() -> impl Strategy<Value = String> {
        prop::collection::vec(piece(), 1..4).prop_map(|pieces| pieces.join(""))
    }

    proptest! {
        #[test]
        fn first_set_covers_every_regex_match_start_char(
            pattern in pattern(),
            text in prop::collection::vec(prop::char::range('a', 'f'), 0..20),
        ) {
            let compiled = match Regex::new(&pattern) {
                Ok(compiled) => compiled,
                Err(_) => return Ok(()),
            };
            let hir = regex_syntax::parse(&pattern)
                .unwrap_or_else(|error| panic!("compiled pattern must parse: {error}"));
            let set = FirstSet::of_pattern(&hir);
            let raw: String = text.into_iter().collect();
            for start in 0..=raw.chars().count() {
                let byte = raw
                    .char_indices()
                    .nth(start)
                    .map(|(byte, _)| byte)
                    .unwrap_or(raw.len());
                if let Some(found) = compiled.find_at(&raw, byte)
                    && found.start() == byte
                {
                    let ch = raw[byte..].chars().next().unwrap_or_default();
                    let code = ch as u32;
                    let inside = set.is_any()
                        || set
                            .ranges()
                            .iter()
                            .any(|&(start, end)| code >= start && code <= end);
                    prop_assert!(
                        inside,
                        "a match starting with {ch:?} escapes the first set of {pattern}"
                    );
                }
            }
        }
    }
}
