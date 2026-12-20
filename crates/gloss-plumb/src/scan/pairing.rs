//! 配对栈：引号与括号的方向判定与配平。配对同时是两种属性——字符属性
//! （前引号只能开、后引号只能闭）与序列属性（先开后闭交替）——两者冲突时
//! 以全篇约定为准：全文以闭引号开头或闭多于开，说明作者约定是反的，改按位
//! 置交替配对；独立成段的连续前引号（多段引文每段开头只用前引号、只在末段
//! 收后引号）按行首判据放行，不误报失衡。检出字符紧贴英文（两侧皆字母，或
//! 一侧字母且近旁无汉字）时跳出配对栈，词内撇号不进栈；约定携带的跳过跨度
//! （适配器送入的外部区域）里的检出字符不参与配对，代码里的落单引号不与正
//! 文配平。配平交出成对跨度，失衡交回未闭合态；失衡的处置归规则层，本件只
//! 判不修。

use crate::core::span::{Span, SpanError};

use super::class::Sheets;

const SINGLE_CURLY: (char, char) = ('‘', '’'); // langspec:allow 引号家族的中性记号机制常量
const STRAIGHT_DOUBLE_NEUTRAL: [char; 3] = ['"', '＂', '″'];
const STRAIGHT_SINGLE_NEUTRAL: [char; 3] = ['\'', '＇', '′'];
const LINE_INITIAL_BLANKS: [char; 3] = [' ', '\t', '\u{3000}'];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Family {
    pub open: Option<char>,
    pub close: Option<char>,
    pub neutral: Vec<char>,
}

impl Family {
    pub fn double_quotes(curly: (char, char)) -> Family {
        Family {
            open: Some(curly.0),
            close: Some(curly.1),
            neutral: STRAIGHT_DOUBLE_NEUTRAL.to_vec(),
        }
    }

    pub fn single_quotes() -> Family {
        Family {
            open: Some(SINGLE_CURLY.0),
            close: Some(SINGLE_CURLY.1),
            neutral: STRAIGHT_SINGLE_NEUTRAL.to_vec(),
        }
    }

    pub fn bracket(open: char, close: char) -> Family {
        Family {
            open: Some(open),
            close: Some(close),
            neutral: Vec::new(),
        }
    }

    fn detects(&self, ch: char) -> bool {
        Some(ch) == self.open || Some(ch) == self.close || self.neutral.contains(&ch)
    }
}

#[derive(Debug, Clone)]
pub struct Convention<'a> {
    pub family: &'a Family,
    pub skip_english: bool,
    pub skip: &'a [Span],
    pub sheets: &'a Sheets,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Balance {
    Paired,
    Unclosed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pairing {
    pairs: Vec<Span>,
    unclosed: Vec<usize>,
    balance: Balance,
}

impl Pairing {
    pub fn pairs(&self) -> &[Span] {
        &self.pairs
    }

    pub fn into_pairs(self) -> Vec<Span> {
        self.pairs
    }

    pub fn unclosed(&self) -> &[usize] {
        &self.unclosed
    }

    pub fn balance(&self) -> Balance {
        self.balance
    }
}

struct Spot {
    index: usize,
    ch: char,
}

pub fn resolve(chars: &[char], convention: &Convention<'_>) -> Result<Pairing, SpanError> {
    let spots = detected(chars, convention);
    if spots.is_empty() {
        return Ok(Pairing {
            pairs: Vec::new(),
            unclosed: Vec::new(),
            balance: Balance::Paired,
        });
    }
    let family = convention.family;
    let opens = spots
        .iter()
        .filter(|spot| Some(spot.ch) == family.open)
        .count();
    let closes = spots
        .iter()
        .filter(|spot| Some(spot.ch) == family.close)
        .count();
    let opens_reversed = family
        .close
        .is_some_and(|close| spots.first().is_some_and(|spot| spot.ch == close));
    if opens_reversed || closes > opens {
        return alternate(&spots);
    }
    by_direction(chars, &spots, family)
}

fn alternate(spots: &[Spot]) -> Result<Pairing, SpanError> {
    let mut stack: Vec<usize> = Vec::new();
    let mut pairs = Vec::new();
    for spot in spots {
        if let Some(open) = stack.pop() {
            pairs.push(Span::new(open, spot.index + 1)?);
        } else {
            stack.push(spot.index);
        }
    }
    let balance = if stack.is_empty() {
        Balance::Paired
    } else {
        Balance::Unclosed
    };
    Ok(Pairing {
        pairs,
        unclosed: stack,
        balance,
    })
}

fn by_direction(chars: &[char], spots: &[Spot], family: &Family) -> Result<Pairing, SpanError> {
    let mut stack: Vec<usize> = Vec::new();
    let mut pairs = Vec::new();
    let mut orphan_closes: Vec<usize> = Vec::new();
    for spot in spots {
        if Some(spot.ch) == family.open {
            stack.push(spot.index);
        } else if Some(spot.ch) == family.close {
            if let Some(open) = stack.pop() {
                pairs.push(Span::new(open, spot.index + 1)?);
            } else {
                orphan_closes.push(spot.index);
            }
        } else if let Some(open) = stack.pop() {
            pairs.push(Span::new(open, spot.index + 1)?);
        } else {
            stack.push(spot.index);
        }
    }
    if !orphan_closes.is_empty() {
        return Ok(Pairing {
            pairs,
            unclosed: orphan_closes,
            balance: Balance::Unclosed,
        });
    }
    if stack.is_empty() {
        return Ok(Pairing {
            pairs,
            unclosed: Vec::new(),
            balance: Balance::Paired,
        });
    }
    let balance = if multi_paragraph_opens(chars, spots, &stack, family) {
        Balance::Paired
    } else {
        Balance::Unclosed
    };
    let unclosed = if balance == Balance::Paired {
        Vec::new()
    } else {
        stack
    };
    Ok(Pairing {
        pairs,
        unclosed,
        balance,
    })
}

fn multi_paragraph_opens(chars: &[char], spots: &[Spot], stack: &[usize], family: &Family) -> bool {
    let Some(close) = family.close else {
        return false;
    };
    let Some(&first) = stack.first() else {
        return false;
    };
    let tail: Vec<&Spot> = spots.iter().filter(|spot| spot.index > first).collect();
    let closing: Vec<usize> = tail
        .iter()
        .filter(|spot| spot.ch == close)
        .map(|spot| spot.index)
        .collect();
    let last = spots.last().map(|spot| spot.index);
    let only_final_close = closing.len() == 1
        && closing.first().copied() == last
        && tail.last().map(|spot| spot.index) == last;
    only_final_close
        && stack.iter().all(|&index| line_initial(chars, index))
        && tail
            .iter()
            .filter(|spot| Some(spot.ch) == family.open)
            .all(|spot| line_initial(chars, spot.index))
}

fn line_initial(chars: &[char], index: usize) -> bool {
    let mut cursor = index;
    while cursor > 0
        && chars
            .get(cursor - 1)
            .is_some_and(|ch| LINE_INITIAL_BLANKS.contains(ch))
    {
        cursor -= 1;
    }
    cursor == 0 || chars.get(cursor - 1) == Some(&'\n')
}

fn looks_english(chars: &[char], at: usize, sheets: &Sheets) -> bool {
    let left = if at > 0 {
        chars.get(at - 1).copied()
    } else {
        None
    };
    let right = chars.get(at + 1).copied();
    let left_letter = left.is_some_and(|ch| ch.is_ascii_alphabetic());
    let right_letter = right.is_some_and(|ch| ch.is_ascii_alphabetic());
    if left_letter && right_letter {
        return true;
    }
    (left_letter || right_letter) && !near_han(chars, at, sheets)
}

fn near_han(chars: &[char], at: usize, sheets: &Sheets) -> bool {
    let start = at.saturating_sub(3);
    let stop = at.saturating_add(4).min(chars.len());
    chars
        .get(start..stop)
        .into_iter()
        .flatten()
        .any(|&ch| sheets.is_han(ch))
}

fn detected(chars: &[char], convention: &Convention<'_>) -> Vec<Spot> {
    let mut spots = Vec::new();
    for (index, &ch) in chars.iter().enumerate() {
        if !convention.family.detects(ch) {
            continue;
        }
        if convention.skip.iter().any(|span| span.contains(index)) {
            continue;
        }
        if convention.skip_english && looks_english(chars, index, convention.sheets) {
            continue;
        }
        spots.push(Spot { index, ch });
    }
    spots
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars_of(raw: &str) -> Vec<char> {
        raw.chars().collect()
    }

    fn pairing_of(
        raw: &str,
        family: &Family,
        skip_english: bool,
        skip: &[Span],
    ) -> (Vec<(usize, usize)>, Balance) {
        let chars = chars_of(raw);
        let convention = Convention {
            family,
            skip_english,
            skip,
            sheets: &Sheets::minimal(),
        };
        let pairing = resolve(&chars, &convention)
            .unwrap_or_else(|error| panic!("fixture pairing must build: {error}"));
        (
            pairing
                .pairs()
                .iter()
                .map(|span| (span.start(), span.end()))
                .collect(),
            pairing.balance(),
        )
    }

    #[test]
    fn straight_quotes_pair_by_alternation_and_report_unclosed() {
        let family = Family {
            open: None,
            close: None,
            neutral: vec!['"'],
        };
        assert_eq!(
            pairing_of("他说\"好", &family, true, &[]),
            (vec![], Balance::Unclosed)
        );
        assert_eq!(
            pairing_of("这话\"没头没尾\"。\"就到这。", &family, true, &[]),
            (vec![(2, 8)], Balance::Unclosed)
        );
        assert_eq!(
            pairing_of("他说\"好的\"。", &family, true, &[]),
            (vec![(2, 6)], Balance::Paired)
        );
    }

    #[test]
    fn curly_quotes_pair_by_direction_and_flip_when_the_convention_reverses() {
        let family = Family::double_quotes(('“', '”'));
        assert_eq!(
            pairing_of("他说“好的”。", &family, true, &[]),
            (vec![(2, 6)], Balance::Paired)
        );
        assert_eq!(
            pairing_of("”甲“和”乙“", &family, true, &[]),
            (vec![(0, 3), (4, 7)], Balance::Paired)
        );
        assert_eq!(
            pairing_of("他说“好的。", &family, true, &[]),
            (vec![], Balance::Unclosed)
        );
        let nested = pairing_of("“外“内”层”", &family, true, &[]);
        assert_eq!(nested.0, vec![(2, 5), (0, 7)]);
    }

    #[test]
    fn multi_paragraph_quotes_leave_line_initial_opens_unreported() {
        let family = Family::double_quotes(('“', '”'));
        let text = "他这样谈幸福：\n“幸福是知道自己喜欢什么。……\n“幸福是知道自己擅长什么。……”";
        let (pairs, balance) = pairing_of(text, &family, true, &[]);
        assert_eq!(balance, Balance::Paired);
        assert!(
            pairs.len() == 1,
            "the last complete pair still resolves, got {pairs:?}"
        );
        let broken = "段首开了引号\n“这一段后面忘了闭合。再写一行。";
        assert_eq!(pairing_of(broken, &family, true, &[]).1, Balance::Unclosed);
    }

    #[test]
    fn paired_balance_carries_no_unclosed_positions() {
        let family = Family::double_quotes(('“', '”'));
        let text = "他在报告中写道：\n“第一段内容。……\n“第二段内容。……”";
        let chars = chars_of(text);
        let convention = Convention {
            family: &family,
            skip_english: true,
            skip: &[],
            sheets: &Sheets::minimal(),
        };
        let pairing = resolve(&chars, &convention).expect("fixture pairing must build");
        assert_eq!(pairing.balance(), Balance::Paired);
        assert!(
            pairing.unclosed().is_empty(),
            "a paired balance reports no unclosed marks, got {:?}",
            pairing.unclosed()
        );
    }

    #[test]
    fn english_adjacent_and_skipped_positions_stay_off_the_stack() {
        let family = Family::single_quotes();
        assert_eq!(
            pairing_of("唱着 It's My Life 歌", &family, true, &[]),
            (vec![], Balance::Paired)
        );
        let chars = chars_of("执行 `echo 'hi` 即可。");
        let skip = [Span::new(3, 15).unwrap_or_else(|error| panic!("fixture span: {error}"))];
        let convention = Convention {
            family: &family,
            skip_english: true,
            skip: &skip,
            sheets: &Sheets::minimal(),
        };
        let pairing = resolve(&chars, &convention)
            .unwrap_or_else(|error| panic!("fixture pairing must build: {error}"));
        assert_eq!(pairing.balance(), Balance::Paired);
        assert_eq!(pairing.pairs(), &[]);
    }

    #[test]
    fn brackets_pair_by_direction_when_english_adjacency_is_off() {
        let family = Family::bracket('（', '）');
        assert_eq!(
            pairing_of("官网（https://a.com/paper.pdf）。", &family, false, &[]),
            (vec![(2, 27)], Balance::Paired)
        );
        assert_eq!(
            pairing_of("含退休的（17人。", &family, false, &[]),
            (vec![], Balance::Unclosed)
        );
        assert_eq!(
            pairing_of("报告已经发出）请查收。", &family, false, &[]),
            (vec![], Balance::Unclosed)
        );
        assert_eq!(
            pairing_of("（含省辖市（市区））的口径", &family, false, &[]),
            (vec![(5, 9), (0, 10)], Balance::Paired)
        );
    }
}
