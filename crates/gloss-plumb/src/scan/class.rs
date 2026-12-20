//! 字符归类：事实表驱动的单一分类出口。事实表收五样——汉字区段、弯双引
//! 号对、括号对、单位符号表与裸词登记面，构造时校验：区段升序互斥且不倒
//! 挂，弯引号两端相异，括号对两端相异且不重复，单位符号与登记词非空且按
//! 字典序升序无重；校验不过交回类型化错误，不静默代修。
//!
//! 字符归类把任一字符折进封闭的八类：拉丁字母、数字、空白、半角标点、汉
//! 字、中文标点区段、全角形式区段与其他。前四类按字符自身性质判定；汉字
//! 区段读事实表；两个区段是定死的统一码（Unicode）块面；其余归其他。结构
//! 层各件共用这个出口，不各自私存字符判据。

use core::fmt;

const CJK_PUNCT_BLOCK: (u32, u32) = (0x3000, 0x303F);
const FULLWIDTH_BLOCK: (u32, u32) = (0xFF00, 0xFFEF);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Letter,
    Digit,
    Space,
    AsciiPunct,
    Han,
    CjkPunct,
    Fullwidth,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sheets {
    han: Vec<(u32, u32)>,
    curly: (char, char),
    brackets: Vec<(char, char)>,
    units: Vec<String>,
    terms: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SheetsError {
    HanRangeReversed {
        start: u32,
        end: u32,
    },
    HanRangesMisordered {
        previous: (u32, u32),
        next: (u32, u32),
    },
    CurlyPairCollapses {
        open: char,
        close: char,
    },
    BracketPairCollapses {
        open: char,
        close: char,
    },
    BracketPairRepeats {
        open: char,
        close: char,
    },
    UnitIsEmpty,
    UnitsMisordered {
        previous: String,
        next: String,
    },
    TermIsEmpty,
    TermsMisordered {
        previous: String,
        next: String,
    },
}

impl fmt::Display for SheetsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HanRangeReversed { start, end } => {
                write!(f, "fact sheet han range {start:X}-{end:X} is reversed")
            }
            Self::HanRangesMisordered { previous, next } => write!(
                f,
                "fact sheet han ranges misordered or overlapping: {:X}-{:X} then {:X}-{:X}",
                previous.0, previous.1, next.0, next.1
            ),
            Self::CurlyPairCollapses { open, close } => {
                write!(
                    f,
                    "fact sheet curly pair {open:?}-{close:?} collapses onto one glyph"
                )
            }
            Self::BracketPairCollapses { open, close } => {
                write!(
                    f,
                    "fact sheet bracket pair {open:?}-{close:?} collapses onto one glyph"
                )
            }
            Self::BracketPairRepeats { open, close } => {
                write!(f, "fact sheet bracket pair {open:?}-{close:?} repeats")
            }
            Self::UnitIsEmpty => write!(f, "fact sheet carries an empty unit symbol"),
            Self::UnitsMisordered { previous, next } => write!(
                f,
                "fact sheet unit symbols must ascend: {previous:?} comes after {next:?}"
            ),
            Self::TermIsEmpty => write!(f, "fact sheet carries an empty registered term"),
            Self::TermsMisordered { previous, next } => write!(
                f,
                "fact sheet registered terms must ascend: {previous:?} comes after {next:?}"
            ),
        }
    }
}

impl std::error::Error for SheetsError {}

impl Sheets {
    pub fn try_new(
        han: Vec<(u32, u32)>,
        curly: (char, char),
        brackets: Vec<(char, char)>,
        units: Vec<String>,
        terms: Vec<String>,
    ) -> Result<Self, SheetsError> {
        validate_han(&han)?;
        if curly.0 == curly.1 {
            return Err(SheetsError::CurlyPairCollapses {
                open: curly.0,
                close: curly.1,
            });
        }
        validate_brackets(&brackets)?;
        validate_tokens(&units, true)?;
        validate_tokens(&terms, false)?;
        Ok(Self {
            han,
            curly,
            brackets,
            units,
            terms,
        })
    }

    pub fn minimal() -> Self {
        Self {
            han: vec![(0x3400, 0x4DBF), (0x4E00, 0x9FFF), (0xF900, 0xFAFF)],
            curly: ('“', '”'), // langspec:allow 最小底座的样例常量，仅随测试构建消费
            brackets: vec![('（', '）')],
            units: [
                "A", "GB", "J", "KB", "L", "MB", "N", "Pa", "V", "W", "dB", "g", "h", "kg", "km",
                "min", "mol", "ms", "s", "t",
            ]
            .iter()
            .map(|symbol| symbol.to_string())
            .collect(),
            terms: Vec::new(),
        }
    }

    pub fn glyph(&self, ch: char) -> Glyph {
        if ch.is_ascii_alphabetic() {
            Glyph::Letter
        } else if ch.is_ascii_digit() {
            Glyph::Digit
        } else if ch.is_whitespace() {
            Glyph::Space
        } else if ch.is_ascii_punctuation() {
            Glyph::AsciiPunct
        } else if self.is_han(ch) {
            Glyph::Han
        } else if in_block(ch, CJK_PUNCT_BLOCK) {
            Glyph::CjkPunct
        } else if in_block(ch, FULLWIDTH_BLOCK) {
            Glyph::Fullwidth
        } else {
            Glyph::Other
        }
    }

    pub fn is_han(&self, ch: char) -> bool {
        let code = u32::from(ch);
        self.han
            .iter()
            .any(|&(start, end)| code >= start && code <= end)
    }

    pub fn han(&self) -> &[(u32, u32)] {
        &self.han
    }

    pub fn curly(&self) -> (char, char) {
        self.curly
    }

    pub fn brackets(&self) -> &[(char, char)] {
        &self.brackets
    }

    pub fn has_unit(&self, token: &[char]) -> bool {
        self.units
            .iter()
            .any(|unit| unit.chars().eq(token.iter().copied()))
    }

    pub fn has_term(&self, token: &[char]) -> bool {
        self.terms
            .iter()
            .any(|term| term.chars().eq(token.iter().copied()))
    }
}

fn validate_brackets(brackets: &[(char, char)]) -> Result<(), SheetsError> {
    for &(open, close) in brackets {
        if open == close {
            return Err(SheetsError::BracketPairCollapses { open, close });
        }
    }
    for (index, &pair) in brackets.iter().enumerate() {
        for other in brackets.iter().skip(index + 1) {
            if pair == *other {
                return Err(SheetsError::BracketPairRepeats {
                    open: pair.0,
                    close: pair.1,
                });
            }
        }
    }
    Ok(())
}

fn validate_tokens(tokens: &[String], units: bool) -> Result<(), SheetsError> {
    let misordered = |previous: &str, next: &str| {
        if units {
            SheetsError::UnitsMisordered {
                previous: previous.to_owned(),
                next: next.to_owned(),
            }
        } else {
            SheetsError::TermsMisordered {
                previous: previous.to_owned(),
                next: next.to_owned(),
            }
        }
    };
    for window in tokens.windows(2) {
        if let [before, after] = window
            && before >= after
        {
            return Err(misordered(before, after));
        }
    }
    let empty = |kind: bool| {
        if kind {
            SheetsError::UnitIsEmpty
        } else {
            SheetsError::TermIsEmpty
        }
    };
    if tokens.iter().any(String::is_empty) {
        return Err(empty(units));
    }
    Ok(())
}

fn validate_han(han: &[(u32, u32)]) -> Result<(), SheetsError> {
    for &(start, end) in han {
        if start > end {
            return Err(SheetsError::HanRangeReversed { start, end });
        }
    }
    for pair in han.windows(2) {
        if let [previous, next] = pair
            && next.0 <= previous.1
        {
            return Err(SheetsError::HanRangesMisordered {
                previous: *previous,
                next: *next,
            });
        }
    }
    Ok(())
}

fn in_block(ch: char, block: (u32, u32)) -> bool {
    let code = u32::from(ch);
    code >= block.0 && code <= block.1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheets(
        han: Vec<(u32, u32)>,
        curly: (char, char),
        brackets: Vec<(char, char)>,
        units: Vec<&str>,
    ) -> Result<Sheets, SheetsError> {
        Sheets::try_new(
            han,
            curly,
            brackets,
            units.iter().map(|s| s.to_string()).collect(),
            Vec::new(),
        )
    }

    fn rejected(result: Result<Sheets, SheetsError>) -> SheetsError {
        result
            .err()
            .unwrap_or_else(|| panic!("fixture fact sheet must be rejected"))
    }

    #[test]
    fn minimal_sheets_classify_the_sample_glyphs() {
        let sheets = Sheets::minimal();
        assert_eq!(sheets.glyph('a'), Glyph::Letter);
        assert_eq!(sheets.glyph('7'), Glyph::Digit);
        assert_eq!(sheets.glyph(' '), Glyph::Space);
        assert_eq!(sheets.glyph('\u{3000}'), Glyph::Space);
        assert_eq!(sheets.glyph(','), Glyph::AsciiPunct);
        assert_eq!(sheets.glyph('泽'), Glyph::Han);
        assert_eq!(
            sheets.glyph('\u{3400}'),
            Glyph::Han,
            "extension block reads too"
        );
        assert_eq!(sheets.glyph('。'), Glyph::CjkPunct);
        assert_eq!(sheets.glyph('，'), Glyph::Fullwidth);
        assert_eq!(sheets.glyph('％'), Glyph::Fullwidth);
        assert_eq!(sheets.glyph('é'), Glyph::Other);
        assert_eq!(sheets.glyph('«'), Glyph::Other);
        assert_eq!(sheets.glyph('あ'), Glyph::Other);
        assert!(sheets.is_han('泽'));
        assert!(!sheets.is_han('，'));
    }

    #[test]
    fn sheets_read_back_the_construction_faces() {
        let sheets = sheets(
            vec![(0x4E00, 0x9FFF)],
            ('“', '”'),
            vec![('（', '）'), ('「', '」')],
            vec!["kg", "km"],
        )
        .unwrap_or_else(|error| panic!("fixture fact sheet must be valid: {error}"));
        assert_eq!(sheets.curly(), ('“', '”'));
        assert_eq!(sheets.brackets(), &[('（', '）'), ('「', '」')]);
        assert!(sheets.has_unit(&['k', 'g']));
        assert!(!sheets.has_unit(&['k', 'm', 's']));
        assert!(
            !sheets.has_term(&['J', 'S', 'O', 'N']),
            "the fixture sheet registers no terms"
        );
    }

    #[test]
    fn sheets_match_registered_terms_exactly_and_case_sensitively() {
        let terms = Sheets::try_new(
            vec![(0x4E00, 0x9FFF)],
            ('“', '”'),
            Vec::new(),
            Vec::new(),
            vec!["JSON".to_owned()],
        )
        .unwrap_or_else(|error| panic!("fixture fact sheet must be valid: {error}"));
        assert!(terms.has_term(&['J', 'S', 'O', 'N']));
        assert!(
            !terms.has_term(&['j', 's', 'o', 'n']),
            "term matching is case sensitive"
        );
        assert!(
            !terms.has_term(&['J', 'S', 'O', 'N', 'i', 'f', 'y']),
            "a longer token is not the registered term"
        );
    }

    #[test]
    fn sheets_reject_empty_and_unsorted_term_faces() {
        let misordered = Sheets::try_new(
            Vec::new(),
            ('“', '”'),
            Vec::new(),
            Vec::new(),
            vec!["JSON".to_owned(), "API".to_owned()],
        );
        assert!(matches!(
            misordered,
            Err(SheetsError::TermsMisordered { .. })
        ));
        let equal_neighbors = Sheets::try_new(
            Vec::new(),
            ('“', '”'),
            Vec::new(),
            Vec::new(),
            vec!["API".to_owned(), "API".to_owned()],
        );
        assert!(
            matches!(equal_neighbors, Err(SheetsError::TermsMisordered { .. })),
            "equal neighbors stay rejected, only distinct terms ascend"
        );
        let empty_term = Sheets::try_new(
            Vec::new(),
            ('“', '”'),
            Vec::new(),
            Vec::new(),
            vec![String::new()],
        );
        assert!(matches!(empty_term, Err(SheetsError::TermIsEmpty)));
        assert!(
            SheetsError::TermsMisordered {
                previous: "JSON".to_owned(),
                next: "API".to_owned()
            }
            .to_string()
            .contains("ascend"),
            "the error is readable"
        );
    }

    #[test]
    fn sheets_reject_reversed_and_overlapping_han_ranges() {
        assert_eq!(
            rejected(sheets(
                vec![(0x9FFF, 0x4E00)],
                ('“', '”'),
                Vec::new(),
                vec!["kg"]
            )),
            SheetsError::HanRangeReversed {
                start: 0x9FFF,
                end: 0x4E00
            }
        );
        assert!(matches!(
            rejected(sheets(
                vec![(0x4E00, 0x9FFF), (0x9FFF, 0xA000)],
                ('“', '”'),
                Vec::new(),
                vec!["kg"]
            )),
            SheetsError::HanRangesMisordered { .. }
        ));
    }

    #[test]
    fn sheets_reject_collapsing_and_repeated_pairs() {
        assert_eq!(
            rejected(sheets(Vec::new(), ('“', '“'), Vec::new(), vec!["kg"])),
            SheetsError::CurlyPairCollapses {
                open: '“',
                close: '“'
            }
        );
        assert_eq!(
            rejected(sheets(
                Vec::new(),
                ('“', '”'),
                vec![('（', '（')],
                vec!["kg"]
            )),
            SheetsError::BracketPairCollapses {
                open: '（',
                close: '（'
            }
        );
        assert!(matches!(
            rejected(sheets(
                Vec::new(),
                ('“', '”'),
                vec![('（', '）'), ('（', '）')],
                vec!["kg"]
            )),
            SheetsError::BracketPairRepeats { .. }
        ));
    }

    #[test]
    fn sheets_reject_empty_and_unsorted_unit_tables() {
        assert_eq!(
            rejected(sheets(Vec::new(), ('“', '”'), Vec::new(), vec![""])),
            SheetsError::UnitIsEmpty
        );
        assert!(matches!(
            rejected(sheets(Vec::new(), ('“', '”'), Vec::new(), vec!["kg", "GB"])),
            SheetsError::UnitsMisordered { .. }
        ));
        assert!(
            sheets(Vec::new(), ('“', '”'), Vec::new(), vec!["GB", "kg"]).is_ok(),
            "equal neighbors still ascend only when distinct"
        );
        assert!(
            rejected(sheets(Vec::new(), ('“', '”'), Vec::new(), vec!["kg", "kg"]))
                .to_string()
                .contains("ascend")
        );
    }
}
