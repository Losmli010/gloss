//! 代码片段识别：围栏块与行内反引号串的跨度检出，区域表代码片段区
//! （code_span）的唯一来源。反引号在中文正文里是标点、在技术稿里是结构标记，引擎只能
//! 先划区再判区外；区间含定界符（落单反引号条目靠避让只报落单的）。
//! 围栏开闭按行首至多三空格加三枚以上反引号判定，行内串等长互配且不越
//! 围栏；不写日志、不读时钟、不取随机数，纯函数。

pub fn spans(chars: &[char]) -> Vec<(usize, usize)> {
    let lines = char_lines(chars);
    let mut spans = fence_spans(chars, &lines);
    spans.extend(inline_spans_outside_fences(chars, &lines, &spans));
    spans.sort_unstable();
    spans
}

fn char_lines(chars: &[char]) -> Vec<(usize, usize)> {
    let mut lines: Vec<(usize, usize)> = Vec::new();
    let mut line_start = 0usize;
    for (index, ch) in chars.iter().enumerate() {
        if *ch == '\n' {
            lines.push((line_start, index));
            line_start = index + 1;
        }
    }
    lines.push((line_start, chars.len()));
    lines
}

fn fence_spans(chars: &[char], lines: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let fence_marks: Vec<Option<usize>> = lines
        .iter()
        .map(|(start, end)| fence_head(chars, *start, *end))
        .collect();
    let mark_at = |number: usize| -> Option<usize> { fence_marks.get(number).copied().flatten() };
    let mut spans = Vec::new();
    let mut number = 0usize;
    while number < lines.len() {
        let Some(open_width) = mark_at(number) else {
            number += 1;
            continue;
        };
        let mut close = None;
        for probe in (number + 1)..lines.len() {
            if mark_at(probe).is_some_and(|width| width >= open_width) {
                close = Some(probe);
                break;
            }
        }
        let Some(close) = close else {
            number += 1;
            continue;
        };
        let open_line = lines.get(number).copied().unwrap_or((0, 0));
        let close_line = lines.get(close).copied().unwrap_or((0, 0));
        spans.push((open_line.0, close_line.1));
        number = close + 1;
    }
    spans
}

fn inline_spans_outside_fences(
    chars: &[char],
    lines: &[(usize, usize)],
    fences: &[(usize, usize)],
) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut segment_start: Option<usize> = None;
    for number in 0..=lines.len() {
        let line_head = lines.get(number).map(|line| line.0);
        let unblocked = line_head.is_some_and(|head| {
            !fences
                .iter()
                .any(|(start, end)| *start <= head && head < *end)
        });
        if unblocked && segment_start.is_none() {
            segment_start = Some(number);
        }
        if !unblocked
            && let Some(first) = segment_start.take()
            && number > 0
            && let Some(first_line) = lines.get(first)
            && let Some(prev_line) = lines.get(number - 1)
        {
            inline_spans(chars, first_line.0, prev_line.1, &mut spans);
        }
    }
    spans
}

fn inline_spans(chars: &[char], start: usize, end: usize, out: &mut Vec<(usize, usize)>) {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut at = start;
    while at < end {
        if chars.get(at) == Some(&'`') {
            let head = at;
            while at < end && chars.get(at) == Some(&'`') {
                at += 1;
            }
            runs.push((head, at));
            continue;
        }
        at += 1;
    }
    let mut index = 0usize;
    while let Some(&(open_start, open_end)) = runs.get(index) {
        let width = open_end - open_start;
        let mut paired = None;
        for probe in runs.iter().skip(index + 1) {
            if probe.1 - probe.0 == width {
                paired = Some((open_start, probe.1));
                break;
            }
        }
        match paired {
            Some(span) => {
                out.push(span);
                index += runs
                    .iter()
                    .skip(index)
                    .take_while(|run| run.1 <= span.1)
                    .count();
            }
            None => index += 1,
        }
    }
}

fn fence_head(chars: &[char], start: usize, end: usize) -> Option<usize> {
    let mut at = start;
    let mut blanks = 0usize;
    while at < end && blanks < 3 && chars.get(at) == Some(&' ') {
        at += 1;
        blanks += 1;
    }
    let head = at;
    while at < end && chars.get(at) == Some(&'`') {
        at += 1;
    }
    let width = at - head;
    (width >= 3).then_some(width)
}

#[cfg(test)]
mod tests {
    use super::spans;

    #[test]
    fn equal_length_inline_code_is_marked_and_stray_ticks_are_not() {
        let marked = spans(
            &"执行 `pip install plumb (可选依赖)` 命令。"
                .chars()
                .collect::<Vec<_>>(),
        );
        assert_eq!(
            marked,
            vec![(3, 29)],
            "the inline span includes both delimiters"
        );
        let stray = spans(&"他在文档里写`重要两个字。".chars().collect::<Vec<_>>());
        assert!(stray.is_empty(), "a stray backtick is no code span");
        let paired = spans(&"他在文档里写`重要`两个字。".chars().collect::<Vec<_>>());
        assert_eq!(paired, vec![(6, 10)]);
    }

    #[test]
    fn fenced_blocks_are_marked_and_ticks_inside_do_not_pair() {
        let raw = "正文如下：\n```python\nx = 1  # 这里的 ` 是代码，不是标点\n```\n";
        let marked = spans(&raw.chars().collect::<Vec<_>>());
        assert_eq!(
            marked,
            vec![(6, 43)],
            "the fence masks as one region from its opening line"
        );
    }

    #[test]
    fn only_equal_length_tick_runs_pair() {
        let raw = "写作 ``a` 与 `b`` 两段。";
        let marked = spans(&raw.chars().collect::<Vec<_>>());
        assert_eq!(marked, vec![(3, 14)], "double ticks pair with double ticks");
    }
}
