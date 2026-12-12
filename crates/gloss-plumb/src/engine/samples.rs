//! 闭环层内联性质的共享样例构造：任意文本与游标行走折出的互不相交候选集。
//! 只随测试构建存在，生产面不见此件；三份性质组共用同一构造，判据各自独立
//! ——样例同源不等于判据同源，各性质的断言分别住在各自源文件。

use crate::core::edit::{DisjointEdits, Edit};
use crate::core::span::Span;
use proptest::prelude::*;

pub(crate) fn text_and_disjoint_edits() -> impl Strategy<Value = (Vec<char>, DisjointEdits)> {
    (
        prop::collection::vec(
            prop_oneof![
                6 => prop::char::range('a', 'z'),
                2 => prop::char::range('一', '龥'),
            ],
            0..=16,
        ),
        prop::collection::vec((0usize..=6, 1usize..=5, 0usize..=4), 0..=5),
    )
        .prop_map(|(text, pieces)| {
            let mut edits = Vec::new();
            let mut cursor = 0usize;
            for (gap, len, replacement) in pieces {
                let start = cursor + gap;
                let end = start + len;
                cursor = end;
                if end > text.len() {
                    break;
                }
                let span = Span::new(start, end)
                    .unwrap_or_else(|error| panic!("bounded fixtures stay valid: {error}"));
                let after: Vec<char> = "，。！乙丙丁".chars().cycle().take(replacement).collect();
                let edit = Edit::new(span, after)
                    .unwrap_or_else(|error| panic!("non-empty fixtures stay valid: {error}"));
                edits.push(edit);
            }
            let proven = DisjointEdits::try_new(edits)
                .unwrap_or_else(|error| panic!("walked fixtures must be disjoint: {error}"));
            (text, proven)
        })
}
