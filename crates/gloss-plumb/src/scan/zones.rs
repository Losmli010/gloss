//! 自有规范的三张保护区：单字母放行区、计量记号区与裸词登记区。判据沿现
//! 行判定器的放行面与登记面口径——单字母放行区收全单字母且词尾不跟下脚点
//! 的字母数字连串（字母段两个字母以上才是外文段，紧跟下脚点的单字母缩写
//! 不在此列），计量记号区收前邻数字的分秒号与英寸记号（成员与数字附随面
//! 共用面的计量成员一致，常量镜像，改面先改成员再同步），裸词登记区收登
//! 记面单词形态连串的整词精确匹配（大小写敏感）。本件只划区域，不做对错
//! 判断；外文规则与引号规则在区内让开，盘古间距照常。

use crate::core::span::Span;

use super::class::Sheets;

const MEASURE_MARKS: [char; 2] = ['′', '″']; // langspec:allow 括注区的结构判据常量，与事实表括号对镜像互指
const SUBSCRIPT_DOT: char = '.';
const TERM_INNER: [char; 3] = ['.', '-', '+'];

pub fn single_letter_zones(chars: &[char]) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    let mut at = 0usize;
    while at < chars.len() {
        let Some(ch) = chars.get(at).copied() else {
            break;
        };
        if !ch.is_ascii_alphanumeric() {
            at += 1;
            continue;
        }
        let head = at;
        while chars.get(at).is_some_and(|ch| ch.is_ascii_alphanumeric()) {
            at += 1;
        }
        let lone_letters = lone_letter_runs(chars.get(head..at).unwrap_or(&[]));
        let subscripted = chars.get(at) == Some(&SUBSCRIPT_DOT);
        if lone_letters
            && !subscripted
            && let Ok(span) = Span::new(head, at)
        {
            out.push(span);
        }
    }
    out
}

pub fn measure_marks(chars: &[char]) -> Vec<Span> {
    let mut out = Vec::new();
    for (index, ch) in chars.iter().enumerate() {
        let digit_before = index > 0
            && chars
                .get(index - 1)
                .copied()
                .is_some_and(|ch| ch.is_ascii_digit());
        if MEASURE_MARKS.contains(ch)
            && digit_before
            && let Ok(span) = Span::new(index, index + 1)
        {
            out.push(span);
        }
    }
    out
}

pub fn bare_terms(chars: &[char], sheets: &Sheets) -> Vec<Span> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < chars.len() {
        let Some(ch) = chars.get(at).copied() else {
            break;
        };
        if !is_term_char(ch) {
            at += 1;
            continue;
        }
        let head = at;
        while chars.get(at).is_some_and(|&ch| is_term_char(ch)) {
            at += 1;
        }
        let token = chars.get(head..at).unwrap_or(&[]);
        if sheets.has_term(token)
            && let Ok(span) = Span::new(head, at)
        {
            out.push(span);
        }
    }
    out
}

fn is_term_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || TERM_INNER.contains(&ch)
}

fn lone_letter_runs(token: &[char]) -> bool {
    let mut index = 0usize;
    while index < token.len() {
        let Some(&ch) = token.get(index) else {
            break;
        };
        if !ch.is_ascii_alphabetic() {
            index += 1;
            continue;
        }
        let head = index;
        while index < token.len()
            && token
                .get(index)
                .copied()
                .is_some_and(|ch| ch.is_ascii_alphabetic())
        {
            index += 1;
        }
        if index - head > 1 {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::super::class::Sheets;
    use super::*;
    use crate::core::span::Span as TestSpan;

    fn chars_of(raw: &str) -> Vec<char> {
        raw.chars().collect()
    }

    fn zones_of(raw: &str) -> Vec<(usize, usize)> {
        single_letter_zones(&chars_of(raw))
            .into_iter()
            .map(|span| (span.start(), span.end()))
            .collect()
    }

    fn marks_of(raw: &str) -> Vec<(usize, usize)> {
        measure_marks(&chars_of(raw))
            .into_iter()
            .map(|span| (span.start(), span.end()))
            .collect()
    }

    #[test]
    fn single_letter_zones_claim_lonely_letter_tokens_not_subscripted_ones() {
        assert_eq!(zones_of("取值x与y为坐标"), vec![(2, 3), (4, 5)]);
        assert_eq!(
            zones_of("分辨率1920x1080支持"),
            vec![(3, 12)],
            "digits around the lone letter ride in one zone"
        );
        assert!(zones_of("他说 OK 然后").is_empty());
        assert!(
            zones_of("版本a.甲").is_empty(),
            "a single letter before the subscript dot stays judgeable"
        );
        assert_eq!(
            zones_of("型号x2y3可行"),
            vec![(2, 6)],
            "x2y3 is one all-lone-letter token, so it claims one zone"
        );
        assert!(
            zones_of("写着a1bc编码").is_empty(),
            "a two-letter run inside the token leaves the zone"
        );
        assert!(zones_of("纯中文没有字母").is_empty());
    }

    #[test]
    fn measure_marks_claim_digit_adjacent_primes_only() {
        assert_eq!(marks_of("时长5′30″整"), vec![(3, 4), (6, 7)]);
        assert!(
            marks_of("身高六′尺").is_empty(),
            "a prime without a digit before it is no measure mark"
        );
        assert_eq!(marks_of("他说“5′30″可以”"), vec![(4, 5), (7, 8)]);
    }

    #[test]
    fn bare_term_zones_claim_registered_tokens_exactly() {
        let sheets = Sheets::try_new(
            Vec::new(),
            ('“', '”'),
            Vec::new(),
            Vec::new(),
            vec!["JSON".to_owned()],
        )
        .unwrap_or_else(|error| panic!("fixture fact sheet must be valid: {error}"));
        let chars = chars_of("把JSON数据存进JSONify。");
        let found: Vec<(usize, usize)> = bare_terms(&chars, &sheets)
            .into_iter()
            .map(|span: TestSpan| (span.start(), span.end()))
            .collect();
        assert_eq!(
            found,
            vec![(1, 5)],
            "the registered token claims its own span, JSONify stays out"
        );
        let mixed = chars_of("用api键");
        assert!(bare_terms(&mixed, &sheets).is_empty());
    }
}
