//! 下一部件标题的词面判定：连写词（致谢、后记、参考文献等）、附录与
//! 英文部件词加编号、摘要与文献词类；词后须只剩空白与至多一个冒号直至行尾，
//! 命中即截断参考文献段。判据字符面是文档结构记号，不是字符判定事实，
//! 各常量行带放行注记（langspec:allow）。

use super::marks::{spaced_starts_with, starts_with_str};
use super::section::title_tail;
use super::section::{Line, heading_prefix_end};

pub(super) fn boundary_line(chars: &[char], line: &Line) -> bool {
    let body = line.body(chars);
    let Some(cursor) = heading_prefix_end(body) else {
        return false;
    };
    let body = body.get(cursor..).unwrap_or(&[]);
    boundary_body(body)
}

fn boundary_body(body: &[char]) -> bool {
    const CONNECTORS: &[&str] = &[
        "致谢",
        "后记",
        "作者简介",
        "注释",
        "参见",
        "外部链接",
        "延伸阅读",
        "参考文献",
        "引用文献",
    ]; // langspec:allow 部件边界连写词
    if CONNECTORS.iter().any(|word| {
        spaced_starts_with(body, word).is_some_and(|consumed| title_tail(body, consumed))
    }) {
        return true;
    }
    if let Some(consumed) = spaced_starts_with(body, "附录") {
        // langspec:allow 附录边界词
        return numbered_tail(body, consumed, is_han_ordinal);
    }
    if starts_with_str(body, "Appendix") {
        let head = "Appendix".chars().count();
        let Some(&lead) = body.get(head) else {
            return title_tail(body, head);
        };
        let consumed = if lead.is_whitespace() {
            head + ws_run(body, head)
        } else {
            head
        };
        return numbered_tail(body, consumed, |c| {
            c.is_ascii_uppercase() || c.is_ascii_digit()
        });
    }
    let latin = body.iter().take_while(|c| c.is_ascii_alphabetic()).count();
    let folded: String = body
        .get(..latin)
        .unwrap_or(&[])
        .iter()
        .collect::<String>()
        .to_lowercase();
    matches!(
        folded.as_str(),
        "abstract" | "keywords" | "keyword" | "reference" | "references"
    ) && title_tail(body, latin)
}

fn numbered_tail(body: &[char], from: usize, suffix: impl Fn(char) -> bool) -> bool {
    let mut cursor = from;
    cursor += ws_run(body, cursor);
    cursor += body
        .get(cursor..)
        .unwrap_or(&[])
        .iter()
        .take_while(|c| c.is_ascii_alphanumeric() || suffix(**c))
        .count();
    title_tail(body, cursor)
}

fn ws_run(body: &[char], from: usize) -> usize {
    body.get(from..)
        .unwrap_or(&[])
        .iter()
        .take_while(|c| c.is_whitespace())
        .count()
}

fn is_han_ordinal(c: char) -> bool {
    matches!(
        c,
        '一' | '二' | '三' | '四' | '五' | '六' | '七' | '八' | '九' | '十'
    ) // langspec:allow 汉字序数，附录边界词
}
