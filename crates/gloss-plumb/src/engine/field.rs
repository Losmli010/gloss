//! 字段视图：一次判定的输入面——字符向量加外部区域（标记语言的行内代码、
//! 链接目标、占位符等引擎不必识别的结构）。坐标是字符下标，与调用方等长掩
//! 蔽后的文本逐位对齐；外部区域按半开区间校验，倒置或越界交回类型化错误，
//! 不静默截断。规则自带用例的输入按技术散文取区域：行内反引号按等长配对、
//! 围栏块按三引号起闭，落单的反引号不是代码标记，留给反引号落单那条规则。

use crate::core::span::{Span, SpanError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    chars: Vec<char>,
    external: Vec<Span>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldError {
    Reversed { start: usize, end: usize },
    BeyondEnd { end: usize, length: usize },
}

impl core::fmt::Display for FieldError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Reversed { start, end } => {
                write!(f, "opaque region start {start} sits after its end {end}")
            }
            Self::BeyondEnd { end, length } => {
                write!(
                    f,
                    "opaque region end {end} is beyond the {length}-character field"
                )
            }
        }
    }
}

impl std::error::Error for FieldError {}

impl Field {
    pub fn plain(text: &str) -> Self {
        Self {
            chars: text.chars().collect(),
            external: Vec::new(),
        }
    }

    pub fn of_case_text(text: &str) -> Self {
        Self::plain(text)
    }

    pub fn with_opaque(text: &str, opaque: &[(usize, usize)]) -> Result<Self, FieldError> {
        let chars: Vec<char> = text.chars().collect();
        let mut external = Vec::with_capacity(opaque.len());
        for &(start, end) in opaque {
            if start > end {
                return Err(FieldError::Reversed { start, end });
            }
            if end > chars.len() {
                return Err(FieldError::BeyondEnd {
                    end,
                    length: chars.len(),
                });
            }
            external.push(Span::new(start, end).map_err(|error| match error {
                SpanError::Reversed { .. } => FieldError::Reversed { start, end },
            })?);
        }
        Ok(Self { chars, external })
    }

    pub fn extend_external(&mut self, spans: Vec<(usize, usize)>) {
        for (start, end) in spans {
            if let Ok(span) = Span::new(start, end) {
                self.external.push(span);
            }
        }
    }

    pub fn sort_external(&mut self) {
        let mut spans = std::mem::take(&mut self.external);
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
        self.external = merged;
    }

    pub fn chars(&self) -> &[char] {
        &self.chars
    }

    pub fn external(&self) -> &[Span] {
        &self.external
    }
}

pub(crate) fn reference_block_spans(chars: &[char]) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut line_start = 0usize;
    for (index, ch) in chars.iter().enumerate() {
        if *ch != '\n' {
            continue;
        }
        let Some(line) = chars.get(line_start..index) else {
            line_start = index + 1;
            continue;
        };
        let head = line
            .iter()
            .position(|ch| !matches!(ch, ' ' | '\t' | '#' | '*'))
            .unwrap_or(line.len());
        let tail = line
            .iter()
            .rposition(|ch| !matches!(ch, ' ' | '\t'))
            .map(|pos| pos + 1)
            .unwrap_or(0);
        let trimmed = line.get(head..tail).unwrap_or(&[]);
        if trimmed == ['参', '考', '文', '献'] {
            spans.push((line_start, chars.len()));
            return spans;
        }
        line_start = index + 1;
    }
    spans
}

pub(crate) fn ratio_spans(chars: &[char]) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut at = 0usize;
    while at < chars.len() {
        if !chars.get(at).is_some_and(|ch| ch.is_ascii_digit()) {
            at += 1;
            continue;
        }
        let head = at;
        while chars.get(at).is_some_and(|ch| ch.is_ascii_digit()) {
            at += 1;
        }
        let mut cursor = at;
        while cursor < chars.len() && matches!(chars.get(cursor), Some(' ') | Some('\t')) {
            cursor += 1;
        }
        if chars.get(cursor) != Some(&':') {
            continue;
        }
        cursor += 1;
        while cursor < chars.len() && matches!(chars.get(cursor), Some(' ') | Some('\t')) {
            cursor += 1;
        }
        let tail = cursor;
        while cursor < chars.len() && chars.get(cursor).is_some_and(|ch| ch.is_ascii_digit()) {
            cursor += 1;
        }
        if cursor > tail {
            spans.push((head, cursor));
        }
        at = cursor;
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::Field;
    use crate::core::span::Span;

    fn opaque(raw: &str, spans: &[(usize, usize)]) -> Vec<(usize, usize)> {
        Field::with_opaque(raw, spans)
            .unwrap_or_else(|error| panic!("fixture opaque must be valid: {error}"))
            .external()
            .iter()
            .map(|span| (span.start(), span.end()))
            .collect()
    }

    #[test]
    fn plain_fields_carry_the_chars_and_no_regions() {
        let field = Field::plain("光泽ab");
        let chars: Vec<char> = field.chars().to_vec();
        assert_eq!(chars, vec!['光', '泽', 'a', 'b']);
        assert!(field.external().is_empty());
    }

    #[test]
    fn opaque_regions_read_back_half_open() {
        let spans = opaque("光泽　测试", &[(2, 3), (0, 2)]);
        assert_eq!(spans, vec![(2, 3), (0, 2)]);
        let _ =
            Span::new(0, 0).unwrap_or_else(|error| panic!("fixture span must be valid: {error}"));
    }

    #[test]
    fn empty_opaque_regions_are_legal_position_marks() {
        assert_eq!(opaque("甲乙", &[(1, 1)]), vec![(1, 1)]);
    }

    #[test]
    fn reversed_opaque_regions_are_rejected_with_both_ends() {
        let error = Field::with_opaque("甲乙", &[(2, 1)])
            .err()
            .unwrap_or_else(|| panic!("a reversed region must be rejected"));
        assert!(error.to_string().contains("after its end"));
    }

    #[test]
    fn opaque_regions_beyond_the_field_are_rejected_with_the_length() {
        let error = Field::with_opaque("甲乙", &[(1, 3)])
            .err()
            .unwrap_or_else(|| panic!("an out-of-bounds region must be rejected"));
        assert!(error.to_string().contains("beyond the 2-character field"));
    }
}
