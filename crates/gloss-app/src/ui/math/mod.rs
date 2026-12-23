//! 数学记号的排印预处理：公式定界符的切分、行内公式的统一码（Unicode）转写
//! 与块级公式的矢量栅格化。
//!
//! 输出契约允许公式置于美元定界符内，而通用标记渲染库（egui_commonmark）
//! 不识别数学定界符——不预处理时公式以裸记号显示。本模块把正文切成
//! 标记文档段与公式块两类：行内公式转写成统一码（Unicode）数学文本
//! （x²、α、∑ᵢ₌₀ⁿ）直接随正文排版，块级公式经公式渲染库（latex-rust）出
//! 矢量图，再经矢量栅格化库（resvg）转像素，按（源串、字号、像素密度、
//! 颜色）缓存。
//!
//! 转写与栅格化都是纯数据变换，不依赖界面库（egui）绘制侧（像素容器只是数据
//! 载体）；纹理装入随界面库上下文，留在绘制侧的渲染接入点。任何一步失败都
//! 降级不吞错：行内公式转写不完整则整段回退为行内码原文，块级公式栅格化失败
//! 则回退为围栏代码块原文——原始记号永远可见，不静默丢失。

mod block;
mod scan;
mod unicode;

pub(crate) enum Chunk {
    Markdown(String),
    DisplayMath(String),
}

pub(crate) fn chunks(text: &str) -> Vec<Chunk> {
    let mut out = Vec::new();
    let mut markdown = String::new();
    for span in scan::spans(text) {
        match span {
            scan::Span::Text(part) => markdown.push_str(part),
            scan::Span::Inline(latex) => match unicode::to_unicode(latex) {
                Some(transcribed) => markdown.push_str(&transcribed),
                None => markdown.push_str(&fenced_inline(latex)),
            },
            scan::Span::Display(latex) => {
                if !markdown.is_empty() {
                    out.push(Chunk::Markdown(std::mem::take(&mut markdown)));
                }
                out.push(Chunk::DisplayMath(latex.to_owned()));
            }
        }
    }
    if !markdown.is_empty() {
        out.push(Chunk::Markdown(markdown));
    }
    out
}

fn fenced_inline(latex: &str) -> String {
    format!("`${latex}$`")
}

pub(crate) fn fenced_block(latex: &str) -> String {
    let longest = latex
        .split('\n')
        .map(longest_backtick_run)
        .max()
        .unwrap_or(0);
    let fence = "`".repeat(longest.max(2) + 1);
    format!("{fence}\n{latex}\n{fence}")
}

fn longest_backtick_run(line: &str) -> usize {
    let mut longest = 0;
    let mut current = 0;
    for ch in line.chars() {
        if ch == '`' {
            current += 1;
            longest = longest.max(current);
        } else {
            current = 0;
        }
    }
    longest
}

pub(crate) use block::display_math_image;

#[cfg(test)]
mod tests {
    use super::*;

    fn markdown_chunks(text: &str) -> Vec<String> {
        chunks(text)
            .into_iter()
            .map(|chunk| match chunk {
                Chunk::Markdown(md) => md,
                Chunk::DisplayMath(latex) => format!("$$({latex})$$"),
            })
            .collect()
    }

    #[test]
    fn plain_text_stays_one_chunk() {
        assert_eq!(
            markdown_chunks("纯正文，没有公式。"),
            vec!["纯正文，没有公式。"]
        );
    }

    #[test]
    fn inline_math_is_transcribed_into_the_markdown_flow() {
        assert_eq!(
            markdown_chunks("能量为 $E=mc^2$，其中 c 为光速。"),
            vec!["能量为 E=mc²，其中 c 为光速。"]
        );
    }

    #[test]
    fn display_math_splits_into_its_own_block() {
        assert_eq!(
            markdown_chunks("前文。\n\n$$\\sum_{i=0}^{n} i$$\n\n后文。"),
            vec!["前文。\n\n", "$$(\\sum_{i=0}^{n} i)$$", "\n\n后文。"]
        );
    }

    #[test]
    fn inline_math_that_fails_transcription_degrades_to_inline_code() {
        assert_eq!(
            markdown_chunks("矩阵 $\\begin{pmatrix}1\\\\2\\end{pmatrix}$ 不可行内转写。"),
            vec!["矩阵 `$\\begin{pmatrix}1\\\\2\\end{pmatrix}$` 不可行内转写。"]
        );
    }

    #[test]
    fn code_spans_and_fences_keep_dollars_verbatim() {
        assert_eq!(
            markdown_chunks("价格写法 `cost = $5$` 与：\n\n```sh\necho $HOME\n```\n"),
            vec!["价格写法 `cost = $5$` 与：\n\n```sh\necho $HOME\n```\n"]
        );
    }

    #[test]
    fn escaped_dollars_stay_literal() {
        assert_eq!(
            markdown_chunks("价格 \\$5 与 \\$6。"),
            vec!["价格 \\$5 与 \\$6。"]
        );
    }

    #[test]
    fn unterminated_delimiters_stay_literal() {
        assert_eq!(
            markdown_chunks("未闭合的 $x^2 与 $$\\frac{1}{2}。"),
            vec!["未闭合的 $x^2 与 $$\\frac{1}{2}。"]
        );
    }

    #[test]
    fn inline_math_does_not_cross_lines() {
        assert_eq!(
            markdown_chunks("第一行 $x^2\n第二行 y$ 结束。"),
            vec!["第一行 $x^2\n第二行 y$ 结束。"]
        );
    }

    #[test]
    fn display_math_with_a_blank_line_stays_literal() {
        assert_eq!(markdown_chunks("$$a\n\nb$$"), vec!["$$a\n\nb$$"]);
    }

    #[test]
    fn a_lone_dollar_stays_literal() {
        assert_eq!(markdown_chunks("单美元 $ 符号。"), vec!["单美元 $ 符号。"]);
    }

    #[test]
    fn fenced_block_widens_the_fence_past_the_payload() {
        assert_eq!(fenced_block("```\nx\n```"), "````\n```\nx\n```\n````");
    }
}
