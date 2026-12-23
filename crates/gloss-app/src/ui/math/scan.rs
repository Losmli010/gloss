//! 公式定界符扫描：把正文切成原文段与公式段，代码区与转义一律不动。
//!
//! 扫描规则：
//! - 围栏代码块（行首至多三空格缩进，以三枚及以上同类标记开栏：反引号或
//!   波浪线）整体原文，开栏到闭栏之间不做任何公式识别；闭栏是同标记、
//!   长度不小于开栏、行内只余空白的行，找不到闭栏则围栏吞掉余文；
//! - 行内码段（反引号串）整体原文，串内的美元号不是定界符；
//! - 反斜杠转义的字符原文直过；
//! - 连续两枚美元号起界为块级公式：闭合前不得出现空行（段落断行即放弃）；
//! - 单枚美元号起界为行内公式：起界后首字符不得是空白，内容不得为空、
//!   不得跨行，闭界前末字符不得是空白；找不到合法闭界就整段回原文——
//!   宁可原文也不误切。
//!
//! 实现取字符流单趟扫描加字节偏移表：定界判定按字符语义（围栏、转义、
//! 空白规则），切片一律回原文按字节取——不做逐字符拼串，原文段零重编码。

pub(crate) enum Span<'a> {
    Text(&'a str),
    Inline(&'a str),
    Display(&'a str),
}

pub(crate) fn spans(text: &str) -> Vec<Span<'_>> {
    let chars: Vec<char> = text.chars().collect();
    let offs: Vec<usize> = chars
        .iter()
        .scan(0usize, |acc, ch| {
            let at = *acc;
            *acc += ch.len_utf8();
            Some(at)
        })
        .chain(std::iter::once(text.len()))
        .collect();

    let mut out = Vec::new();
    let mut start = 0usize;
    let mut index = 0usize;
    let mut fenced: Option<Fence> = None;
    let mut scanner = Scanner {
        chars: &chars,
        text,
        offs: &offs,
        out: &mut out,
        start,
    };

    while index < chars.len() {
        let at_line_start = index == 0 || chars.get(index - 1) == Some(&'\n');
        if let Some(next) = fence_step(&mut fenced, &chars, index, at_line_start) {
            index = next;
            continue;
        }
        if at_line_start && let Some(open) = Fence::open(&chars, index) {
            index = opening_line_end(&chars, index);
            fenced = Some(open);
            continue;
        }
        match chars.get(index).copied() {
            Some('`') => index = close_backticks(&chars, index),
            Some('\\') => index = (index + 2).min(chars.len()),
            Some('$') => match scanner.dollar_step(index) {
                Some(after) => {
                    scanner.start = after;
                    start = after;
                    index = after;
                }
                None => index += 1,
            },
            _ => index += 1,
        }
    }
    push_text(&mut out, text, &offs, start, chars.len());
    out
}

fn fence_step(
    fenced: &mut Option<Fence>,
    chars: &[char],
    index: usize,
    at_line_start: bool,
) -> Option<usize> {
    let open = fenced.take()?;
    if !at_line_start {
        *fenced = Some(open);
        return Some(index + 1);
    }
    match open.closes(chars, index) {
        Some(after) => Some(after),
        None => {
            *fenced = Some(open);
            Some(index + 1)
        }
    }
}

struct Scanner<'a, 'b> {
    chars: &'b [char],
    text: &'a str,
    offs: &'b [usize],
    out: &'b mut Vec<Span<'a>>,
    start: usize,
}

impl Scanner<'_, '_> {
    fn dollar_step(&mut self, index: usize) -> Option<usize> {
        let display = self.chars.get(index + 1) == Some(&'$');
        let (content, after) = if display {
            close_display(self.chars, index + 2)?
        } else if opens_inline(self.chars, index) {
            close_inline(self.chars, index + 1)?
        } else {
            return None;
        };
        push_text(self.out, self.text, self.offs, self.start, index);
        let span = if display {
            Span::Display(slice(self.text, self.offs, index + 2, content))
        } else {
            Span::Inline(slice(self.text, self.offs, index + 1, content))
        };
        self.out.push(span);
        Some(after)
    }
}

fn opening_line_end(chars: &[char], index: usize) -> usize {
    let mut at = index;
    while at < chars.len() && chars.get(at) != Some(&'\n') {
        at += 1;
    }
    (at + 1).min(chars.len())
}

#[derive(Clone, Copy)]
struct Fence {
    marker: char,
    run: usize,
}

impl Fence {
    fn open(chars: &[char], line_start: usize) -> Option<Self> {
        let mut indent = 0usize;
        while indent < 3 && matches!(chars.get(line_start + indent), Some(' ')) {
            indent += 1;
        }
        let marker = *chars.get(line_start + indent)?;
        if marker != '`' && marker != '~' {
            return None;
        }
        let mut run = 0usize;
        while matches!(chars.get(line_start + indent + run), Some(&ch) if ch == marker) {
            run += 1;
        }
        (run >= 3).then_some(Self { marker, run })
    }

    fn closes(&self, chars: &[char], line_start: usize) -> Option<usize> {
        let mut indent = 0usize;
        while indent < 3 && matches!(chars.get(line_start + indent), Some(' ')) {
            indent += 1;
        }
        let mut at = line_start + indent;
        let mut run = 0usize;
        while matches!(chars.get(at + run), Some(&ch) if ch == self.marker) {
            run += 1;
        }
        if run < self.run {
            return None;
        }
        at += run;
        while matches!(chars.get(at), Some(ch) if ch.is_whitespace() && *ch != '\n') {
            at += 1;
        }
        match chars.get(at) {
            Some('\n') => Some(at + 1),
            None => Some(at),
            _ => None,
        }
    }
}

fn push_text<'a>(out: &mut Vec<Span<'a>>, text: &'a str, offs: &[usize], start: usize, end: usize) {
    if start < end {
        out.push(Span::Text(slice(text, offs, start, end)));
    }
}

fn slice<'a>(text: &'a str, offs: &[usize], from: usize, to: usize) -> &'a str {
    let from = offs.get(from).copied().unwrap_or(text.len());
    let to = offs.get(to).copied().unwrap_or(text.len());
    text.get(from..to).unwrap_or("")
}

fn backtick_run(chars: &[char], index: usize) -> usize {
    let mut run = 0usize;
    while matches!(chars.get(index + run), Some('`')) {
        run += 1;
    }
    run
}

fn close_backticks(chars: &[char], index: usize) -> usize {
    let run = backtick_run(chars, index);
    let mut at = index + run;
    while at < chars.len() {
        if chars.get(at) == Some(&'`') {
            let found = backtick_run(chars, at);
            if found == run {
                return at + found;
            }
            at += found;
        } else {
            at += 1;
        }
    }
    index + run
}

fn opens_inline(chars: &[char], index: usize) -> bool {
    matches!(chars.get(index + 1), Some(ch) if !ch.is_whitespace() && *ch != '$')
}

fn close_display(chars: &[char], mut at: usize) -> Option<(usize, usize)> {
    while at + 1 < chars.len() {
        match chars.get(at).copied() {
            Some('\\') => at += 2,
            Some('\n') if chars.get(at + 1) == Some(&'\n') => return None,
            Some('$') if chars.get(at + 1) == Some(&'$') => return Some((at, at + 2)),
            _ => at += 1,
        }
    }
    None
}

fn close_inline(chars: &[char], content_start: usize) -> Option<(usize, usize)> {
    let mut at = content_start;
    while at < chars.len() {
        match chars.get(at).copied() {
            Some('\\') => at += 2,
            Some('\n') => return None,
            Some('$') => {
                let tight = at > content_start
                    && !chars.get(at - 1).copied().is_some_and(char::is_whitespace);
                return tight.then_some((at, at + 1));
            }
            _ => at += 1,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<(&'static str, String)> {
        spans(text)
            .into_iter()
            .map(|span| match span {
                Span::Text(part) => ("text", part.to_owned()),
                Span::Inline(part) => ("inline", part.to_owned()),
                Span::Display(part) => ("display", part.to_owned()),
            })
            .collect()
    }

    #[test]
    fn plain_text_is_one_span() {
        assert_eq!(kinds("纯正文。"), vec![("text", "纯正文。".into())]);
    }

    #[test]
    fn inline_and_display_spans_are_cut_out() {
        assert_eq!(
            kinds("a $x^2$ b $$\\frac12$$ c"),
            vec![
                ("text", "a ".into()),
                ("inline", "x^2".into()),
                ("text", " b ".into()),
                ("display", "\\frac12".into()),
                ("text", " c".into()),
            ]
        );
    }

    #[test]
    fn code_span_keeps_dollars() {
        assert_eq!(kinds("a `$5$` b"), vec![("text", "a `$5$` b".into())]);
    }

    #[test]
    fn fenced_block_swallows_dollars_until_the_closing_line() {
        assert_eq!(
            kinds("```sh\necho $HOME\n```\nafter $x$"),
            vec![
                ("text", "```sh\necho $HOME\n```\nafter ".into()),
                ("inline", "x".into()),
            ]
        );
    }

    #[test]
    fn unterminated_fence_swallows_the_rest() {
        assert_eq!(
            kinds("```\nx $1$\nrest"),
            vec![("text", "```\nx $1$\nrest".into())]
        );
    }

    #[test]
    fn escaped_dollar_is_verbatim() {
        assert_eq!(kinds("\\$5 与 \\$6"), vec![("text", "\\$5 与 \\$6".into())]);
    }

    #[test]
    fn inline_close_rejects_loose_pads_and_crossing_lines() {
        assert_eq!(kinds("$ x $"), vec![("text", "$ x $".into())]);
        assert_eq!(kinds("$x\ny$"), vec![("text", "$x\ny$".into())]);
    }

    #[test]
    fn display_close_rejects_blank_lines() {
        assert_eq!(kinds("$$a\n\nb$$"), vec![("text", "$$a\n\nb$$".into())]);
    }

    #[test]
    fn escaped_dollar_inside_math_does_not_close_it() {
        assert_eq!(kinds("$$a \\$ b$$"), vec![("display", "a \\$ b".into())]);
    }

    #[test]
    fn consecutive_math_spans_keep_the_text_runs_in_order() {
        assert_eq!(
            kinds("$a$ 中 $b$ 末"),
            vec![
                ("inline", "a".into()),
                ("text", " 中 ".into()),
                ("inline", "b".into()),
                ("text", " 末".into()),
            ]
        );
    }
}
