//! 文本视图：字符向量与字节偏移的并置。坐标一律字符下标，跨度用区间表达，
//! 按区间切片得到的字符段与该区间内的原文字符逐位相同；区间越界时切片为
//! 空（返回空）。
//!
//! 字节偏移与字符下标的换算只有一处，就在本件：构造时一次建出每个边界位
//! 置的字节偏移前缀表，两个方向的换算互逆。字节偏移不出本件——区间、编
//! 辑与违例都只认字符下标，换算供后续批次的匹配适配器把外部字节跨度折进
//! 字符坐标，不进任何公共接口。

use super::span::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextView {
    chars: Vec<char>,
    byte_offsets: Vec<usize>,
}

impl TextView {
    pub fn new(text: &str) -> Self {
        let chars: Vec<char> = text.chars().collect();
        let mut byte_offsets = Vec::with_capacity(chars.len() + 1);
        let mut offset = 0usize;
        for ch in &chars {
            byte_offsets.push(offset);
            offset += ch.len_utf8();
        }
        byte_offsets.push(offset);
        Self {
            chars,
            byte_offsets,
        }
    }

    pub fn len(&self) -> usize {
        self.chars.len()
    }

    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    pub fn chars(&self) -> &[char] {
        &self.chars
    }

    pub fn slice(&self, span: Span) -> Option<&[char]> {
        if span.end() > self.chars.len() {
            return None;
        }
        self.chars.get(span.start()..span.end())
    }

    pub fn byte_offset(&self, index: usize) -> Option<usize> {
        if index > self.chars.len() {
            return None;
        }
        self.byte_offsets.get(index).copied()
    }

    pub fn char_index(&self, offset: usize) -> Option<usize> {
        self.byte_offsets.binary_search(&offset).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view_of(raw: &str) -> TextView {
        TextView::new(raw)
    }

    fn span(start: usize, end: usize) -> Span {
        Span::new(start, end).unwrap_or_else(|error| panic!("fixture span must be valid: {error}"))
    }

    #[test]
    fn view_is_a_char_vector_of_the_input() {
        let view = view_of("a光泽b");
        assert_eq!(view.len(), 4);
        assert_eq!(view.chars(), &['a', '光', '泽', 'b']);
        assert!(view_of("").is_empty());
        assert_eq!(view_of("").len(), 0);
    }

    #[test]
    fn slice_equals_the_original_interval() {
        let view = view_of("héllo 光泽");
        assert_eq!(view.slice(span(1, 4)), Some(&['é', 'l', 'l'][..]));
        assert_eq!(view.slice(span(6, 8)), Some(&['光', '泽'][..]));
        assert_eq!(view.slice(span(0, 0)), Some(&[][..]));
        assert_eq!(view.slice(span(3, 3)), Some(&[][..]));
        assert_eq!(view.slice(span(0, 8)), Some(view.chars()));
    }

    #[test]
    fn slice_beyond_length_returns_none() {
        let view = view_of("abc");
        assert_eq!(view.slice(span(2, 4)), None);
        assert_eq!(view.slice(span(4, 4)), None);
        assert_eq!(view.slice(span(0, 3)), Some(&['a', 'b', 'c'][..]));
    }

    #[test]
    fn byte_offset_covers_every_boundary_position() {
        let view = view_of("a光泽");
        assert_eq!(view.len(), 3);
        assert_eq!(view.byte_offset(0), Some(0));
        assert_eq!(view.byte_offset(1), Some(1));
        assert_eq!(view.byte_offset(2), Some(4), "second char is three bytes");
        assert_eq!(view.byte_offset(3), Some(7), "the end boundary is total");
        assert_eq!(view.byte_offset(4), None);
    }

    #[test]
    fn char_index_requires_a_char_boundary() {
        let view = view_of("a光泽");
        assert_eq!(view.char_index(0), Some(0));
        assert_eq!(view.char_index(1), Some(1));
        assert_eq!(view.char_index(4), Some(2));
        assert_eq!(view.char_index(7), Some(3), "the total length maps to len");
        assert_eq!(view.char_index(2), None, "mid-char byte is no boundary");
        assert_eq!(view.char_index(8), None);
    }

    #[test]
    fn ascii_and_empty_inputs_map_one_to_one() {
        let view = view_of("");
        assert_eq!(view.byte_offset(0), Some(0));
        assert_eq!(view.char_index(0), Some(0));
        let view = view_of("abc");
        assert_eq!(view.byte_offset(3), Some(3));
        assert_eq!(view.char_index(3), Some(3));
    }
}

#[cfg(test)]
mod prop {
    use super::TextView;
    use proptest::prelude::*;

    fn scattered_text() -> impl Strategy<Value = String> {
        prop::collection::vec(
            prop_oneof![
                6 => prop::char::range('a', 'z'),
                2 => prop::char::range('一', '龥'),
                2 => any::<char>(),
            ],
            0..24,
        )
        .prop_map(|chars| chars.into_iter().collect())
    }

    proptest! {
        #[test]
        fn coordinates_round_trip(raw in scattered_text()) {
            let view = TextView::new(&raw);
            for index in 0..=view.len() {
                let offset = view.byte_offset(index).unwrap_or_else(|| {
                    panic!("char index {index} of {} has a byte offset", view.len())
                });
                prop_assert_eq!(
                    view.char_index(offset),
                    Some(index),
                    "char index {} maps to byte {} and back", index, offset
                );
            }
            let mut offset = 0usize;
            for ch in view.chars() {
                let index = view.char_index(offset).unwrap_or_else(|| {
                    panic!("walked byte offset {offset} is a char boundary")
                });
                prop_assert_eq!(
                    view.byte_offset(index),
                    Some(offset),
                    "byte offset {} maps to char {} and back", offset, index
                );
                offset += ch.len_utf8();
            }
            prop_assert_eq!(
                view.char_index(offset),
                Some(view.len()),
                "the walk ends at the total byte length"
            );
        }
    }
}
