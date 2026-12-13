//! 字段视图：一次判定的输入面——字符向量加外部区域（标记语言的行内代码、
//! 链接目标、占位符等引擎不必识别的结构）。坐标是字符下标，与调用方等长掩
//! 蔽后的文本逐位对齐；外部区域按半开区间校验，倒置或越界交回类型化错误，
//! 不静默截断。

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

    pub fn chars(&self) -> &[char] {
        &self.chars
    }

    pub fn external(&self) -> &[Span] {
        &self.external
    }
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
