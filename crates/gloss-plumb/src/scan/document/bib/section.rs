//! 参考文献区的定位与条目切分：标题锚取最后一处“参考文献”类标题，目
//! 录同名条目在前、正文后的实际标题在后，缺标题回退文末连续编号条目；
//! 段内切条目按两级边界，条目编号行起条，编号缺席时空行分段、段内顶格
//! 强锚点再切；外部区域行整行跳过，条目区间在片段起点截断；混进条目之
//! 间的说明文字按引导词、顶格长行与句读形态拆出单独成块。判据字符面是
//! 文档结构记号，不是字符判定事实，各常量行带放行注记，标记为

use crate::core::span::Span;

use super::boundary::boundary_line;
use super::marks::{contains_type_marker, contains_url, spaced_starts_with, starts_with_str};
use super::recognize::{is_prose_line, looks_bibliographic_line, looks_reference_start};

pub(super) struct Line {
    start: usize,
    end: usize,
    text: (usize, usize),
}

impl Line {
    pub(super) fn body<'a>(&self, chars: &'a [char]) -> &'a [char] {
        chars.get(self.text.0..self.text.1).unwrap_or(&[])
    }

    fn is_blank(&self, chars: &[char]) -> bool {
        self.body(chars).iter().all(|c| c.is_whitespace())
    }

    fn indent(&self, chars: &[char]) -> usize {
        self.body(chars)
            .iter()
            .take_while(|c| matches!(c, ' ' | '\t' | '\u{3000}')) // langspec:allow 缩进空白，排版记号
            .count()
    }
}

fn iter_lines(chars: &[char], start: usize, end: usize) -> Vec<Line> {
    let stop = end.min(chars.len());
    let mut lines = Vec::new();
    let mut pos = start;
    while pos < stop {
        let line_end = chars
            .get(pos..stop)
            .unwrap_or(&[])
            .iter()
            .position(|c| *c == '\n')
            .map_or(stop, |offset| pos + offset + 1);
        let mut text_end = line_end;
        while text_end > pos && matches!(chars.get(text_end - 1), Some('\n' | '\r')) {
            text_end -= 1;
        }
        if Span::new(pos, line_end).is_ok() {
            lines.push(Line {
                start: pos,
                end: line_end,
                text: (pos, text_end),
            });
        }
        pos = line_end;
    }
    lines
}

fn in_spans(pos: usize, spans: &[Span]) -> bool {
    spans.iter().any(|span| span.contains(pos))
}

fn strip(chars: &[char]) -> &[char] {
    let head = chars
        .iter()
        .position(|c| !c.is_whitespace())
        .unwrap_or(chars.len());
    let tail = chars
        .get(head..)
        .unwrap_or(&[])
        .iter()
        .rposition(|c| !c.is_whitespace())
        .map_or(head, |offset| head + offset + 1);
    chars.get(head..tail).unwrap_or(&[])
}

fn ends_with_cn_period(chars: &[char]) -> bool {
    chars.last().is_some_and(|c| matches!(c, '.' | '。')) // langspec:allow 句点收尾，体例记号
}

fn heading_line(chars: &[char], line: &Line) -> bool {
    let body = line.body(chars);
    match heading_prefix_end(body) {
        Some(cursor) => is_section_title(body.get(cursor..).unwrap_or(&[])),
        None => false,
    }
}

pub(super) fn heading_prefix_end(body: &[char]) -> Option<usize> {
    let mut cursor = body
        .iter()
        .take_while(|c| matches!(c, ' ' | '\t' | '\u{3000}')) // langspec:allow 行首空白，排版记号
        .count();
    let hashes = body
        .get(cursor..)
        .unwrap_or(&[])
        .iter()
        .take_while(|c| **c == '#')
        .count();
    if hashes == 0 {
        return Some(cursor);
    }
    if (1..=6).contains(&hashes) && matches!(body.get(cursor + hashes), Some(' ') | Some('\t')) {
        cursor += hashes;
        cursor += body
            .get(cursor..)
            .unwrap_or(&[])
            .iter()
            .take_while(|c| matches!(c, ' ' | '\t')) // langspec:allow 井号后空白，排版记号
            .count();
        return Some(cursor);
    }
    None
}

fn is_section_title(body: &[char]) -> bool {
    if let Some(consumed) = spaced_starts_with(body, "参考文献") {
        // langspec:allow 参考文献段标题词
        return title_tail(body, consumed);
    }
    for word in ["主要参考文献", "引用文献", "引用书目"] {
        // langspec:allow 段标题连写词
        if starts_with_str(body, word) {
            return title_tail(body, word.chars().count());
        }
    }
    let latin = body.iter().take_while(|c| c.is_ascii_alphabetic()).count();
    let folded: String = body
        .get(..latin)
        .unwrap_or(&[])
        .iter()
        .collect::<String>()
        .to_lowercase();
    if folded == "reference" || folded == "references" {
        return title_tail(body, latin);
    }
    false
}

pub(super) fn title_tail(body: &[char], consumed: usize) -> bool {
    let mut cursor = consumed;
    while matches!(body.get(cursor), Some(' ') | Some('\t') | Some('\u{3000}')) {
        cursor += 1;
    }
    if matches!(body.get(cursor), Some(':') | Some('：')) {
        // langspec:allow 标题尾冒号，体例记号
        cursor += 1;
    }
    while matches!(body.get(cursor), Some(' ') | Some('\t') | Some('\u{3000}')) {
        cursor += 1;
    }
    cursor == body.len()
}

pub(super) fn find_section(chars: &[char], external: &[Span]) -> Option<(usize, usize)> {
    let mut last: Option<(usize, usize)> = None;
    for line in iter_lines(chars, 0, chars.len()) {
        if in_spans(line.start, external) || line.is_blank(chars) {
            continue;
        }
        if heading_line(chars, &line) {
            last = Some((line.start, line.text.1));
        }
    }
    let Some((_, head_text_end)) = last else {
        return find_headingless_section(chars, external);
    };
    let content_start = chars
        .get(head_text_end..)
        .unwrap_or(&[])
        .iter()
        .position(|c| *c == '\n')
        .map_or(chars.len(), |offset| head_text_end + offset + 1);
    let mut content_end = chars.len();
    for line in iter_lines(chars, content_start, chars.len()) {
        if in_spans(line.start, external) || line.is_blank(chars) {
            continue;
        }
        if boundary_line(chars, &line) {
            content_end = line.start;
            break;
        }
    }
    Some((content_start, content_end))
}

struct Run {
    start: usize,
    end: usize,
    count: usize,
    typed_count: usize,
    all_anchored: bool,
}

fn find_headingless_section(chars: &[char], external: &[Span]) -> Option<(usize, usize)> {
    let lines = iter_lines(chars, 0, chars.len());
    let last_nonblank_end = lines
        .iter()
        .filter(|line| !line.is_blank(chars))
        .map(|line| line.end)
        .max()
        .unwrap_or(0);
    let runs = collect_runs(chars, &lines, external);
    runs.iter().rev().find_map(|run| {
        let extends_to_end = run.end == last_nonblank_end;
        let dense = run.count >= 2 && run.typed_count >= 2 && run.all_anchored;
        (extends_to_end && dense).then_some((run.start, run.end))
    })
}

fn collect_runs(chars: &[char], lines: &[Line], external: &[Span]) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    let mut current: Option<Run> = None;
    for line in lines {
        if in_spans(line.start, external) {
            continue;
        }
        if line.is_blank(chars) {
            if let Some(run) = current.take() {
                runs.push(run);
            }
            continue;
        }
        let typed = contains_type_marker(line.body(chars)) || contains_url(line.body(chars));
        if super::marker::scan_entry_marker(line.body(chars)).is_some() {
            let run = current.get_or_insert(Run {
                start: line.start,
                end: line.end,
                count: 0,
                typed_count: 0,
                all_anchored: true,
            });
            run.end = line.end;
            run.count += 1;
            if !looks_bibliographic_line(line.body(chars)) {
                run.all_anchored = false;
            }
            if typed {
                run.typed_count += 1;
            }
        } else if current.is_some() {
            if line.indent(chars) == 0 && is_prose_line(line.body(chars), &[], 0) {
                if let Some(run) = current.take() {
                    runs.push(run);
                }
                continue;
            }
            if let Some(run) = current.as_mut() {
                run.end = line.end;
                if typed {
                    run.typed_count += 1;
                }
            }
        }
    }
    if let Some(run) = current.take() {
        runs.push(run);
    }
    runs
}

fn paragraph_blocks(chars: &[char], lines: &[&Line]) -> Vec<(usize, usize)> {
    let mut blocks = Vec::new();
    let mut current: Option<(usize, usize)> = None;
    let mut previous_indent = 0usize;
    let mut previous_text: &[char] = &[];
    for line in lines {
        if line.is_blank(chars) {
            if let Some(block) = current.take() {
                blocks.push(block);
            }
            previous_indent = 0;
            previous_text = &[];
            continue;
        }
        let indent = line.indent(chars);
        match current.as_mut() {
            None => current = Some((line.start, line.end)),
            Some(block) => {
                let mut new_entry = false;
                if looks_reference_start(line.body(chars)) && indent == 0 {
                    new_entry = previous_indent > 0 || ends_with_cn_period(strip(previous_text));
                }
                if new_entry {
                    blocks.push(core::mem::replace(block, (line.start, line.end)));
                } else {
                    block.1 = line.end;
                }
            }
        }
        previous_indent = indent;
        previous_text = line.body(chars);
    }
    if let Some(block) = current.take() {
        blocks.push(block);
    }
    blocks
}

fn line_segments<'a>(lines: &[&'a Line], external: &[Span]) -> Vec<Vec<&'a Line>> {
    let mut segments: Vec<Vec<&Line>> = Vec::new();
    let mut current: Vec<&Line> = Vec::new();
    for line in lines {
        if let Some(last) = current.last() {
            let gap_touched = external
                .iter()
                .any(|span| span.start() >= last.end && span.start() < line.start);
            if gap_touched {
                segments.push(core::mem::take(&mut current));
            }
        }
        current.push(line);
    }
    if !current.is_empty() {
        segments.push(current);
    }
    segments
}

fn split_unmarked_tail(
    chars: &[char],
    start: usize,
    end: usize,
    lines: &[&Line],
) -> Vec<(usize, usize)> {
    let mut blocks = Vec::new();
    let mut seg_start = start;
    let mut previous_text: &[char] = &[];
    for line in lines {
        if line.start < start || line.start >= end {
            continue;
        }
        if line.is_blank(chars) {
            previous_text = &[];
            continue;
        }
        let indent = line.indent(chars);
        if line.start > start && is_prose_line(line.body(chars), previous_text, indent) {
            blocks.push((seg_start, line.start));
            seg_start = line.start;
        }
        previous_text = line.body(chars);
    }
    blocks.push((seg_start, end));
    blocks
}

pub(super) fn segment_blocks(
    chars: &[char],
    section_start: usize,
    section_end: usize,
    external: &[Span],
) -> Vec<(usize, usize)> {
    let lines: Vec<Line> = iter_lines(chars, section_start, section_end)
        .into_iter()
        .filter(|line| !in_spans(line.start, external))
        .collect();
    let refs: Vec<&Line> = lines.iter().collect();
    let mut markers: Vec<(usize, usize)> = Vec::new();
    for line in &refs {
        if let Some((marker_start, marker_end, _)) =
            super::marker::scan_entry_marker(line.body(chars))
        {
            markers.push((line.text.0 + marker_start, line.text.0 + marker_end));
        }
    }
    let mut blocks: Vec<(usize, usize)> = Vec::new();
    if let Some(&(marker_start, _)) = markers.first() {
        let preamble: Vec<&Line> = refs
            .iter()
            .copied()
            .filter(|line| line.start < marker_start)
            .collect();
        if preamble.iter().any(|line| !line.is_blank(chars)) {
            for segment in line_segments(&preamble, external) {
                blocks.extend(paragraph_blocks(chars, &segment));
            }
        }
        for (index, &(start, _)) in markers.iter().enumerate() {
            let end = markers
                .get(index + 1)
                .map_or(section_end, |&(next, _)| next);
            blocks.extend(split_unmarked_tail(chars, start, end, &refs));
        }
    } else {
        for segment in line_segments(&refs, external) {
            blocks.extend(paragraph_blocks(chars, &segment));
        }
    }
    clip_blocks_at_fence(blocks, external)
        .into_iter()
        .filter_map(|(start, end)| {
            let (start, end) = trim(chars, start, end);
            Span::new(start, end).ok().map(|_| (start, end))
        })
        .collect()
}

fn clip_blocks_at_fence(blocks: Vec<(usize, usize)>, external: &[Span]) -> Vec<(usize, usize)> {
    blocks
        .into_iter()
        .filter_map(|(start, end)| {
            let cut = external
                .iter()
                .find(|span| span.start() >= start && span.start() < end)
                .map(|span| span.start())
                .unwrap_or(end);
            (cut > start).then_some((start, cut))
        })
        .collect()
}

fn trim(chars: &[char], start: usize, end: usize) -> (usize, usize) {
    let mut start = start;
    let mut end = end;
    while start < end
        && matches!(
            chars.get(start),
            Some(' ' | '\t' | '\u{3000}' | '\r' | '\n')
        )
    {
        start += 1;
    }
    while end > start
        && matches!(
            chars.get(end - 1),
            Some(' ' | '\t' | '\u{3000}' | '\r' | '\n')
        )
    {
        end -= 1;
    }
    (start, end)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sections(raw: &str) -> Vec<(usize, usize)> {
        let chars: Vec<char> = raw.chars().collect();
        find_section(&chars, &[]).into_iter().collect()
    }

    fn blocks(raw: &str) -> Vec<(usize, usize)> {
        let chars: Vec<char> = raw.chars().collect();
        let Some((start, end)) = find_section(&chars, &[]) else {
            return Vec::new();
        };
        segment_blocks(&chars, start, end, &[])
    }

    fn slice(raw: &str, span: (usize, usize)) -> String {
        raw.chars().collect::<Vec<_>>()[span.0..span.1]
            .iter()
            .collect()
    }

    #[test]
    fn section_anchor_takes_the_last_heading_and_stops_at_boundary() {
        let raw = "目录\n参考文献\n正文\n\n参考文献\n[1] 王力. 汉语史稿[M]. 北京: 中华书局, 1980.\n附录\n尾件\n";
        let found = sections(raw);
        assert_eq!(found.len(), 1, "anchored section found exactly once");
        let (start, end) = found[0];
        assert_eq!(
            slice(raw, (start, end)),
            "[1] 王力. 汉语史稿[M]. 北京: 中华书局, 1980.\n",
            "section span runs to end of text"
        );
    }

    #[test]
    fn headingless_fallback_requires_dense_anchored_tail() {
        let dense = "正文\n[1] 王力. 汉语史稿[M]. 1980.\n[2] 李四. 论文题名[J]. 2020.\n";
        assert_eq!(sections(dense).len(), 1);
        let sparse = "正文\n1. 安装依赖\n2. 访问站点\n";
        assert!(sections(sparse).is_empty());
    }

    #[test]
    fn unmarked_tail_splits_prose_lines_out_of_numbered_entries() {
        let raw = "参考文献\n[1] 王力. 汉语史稿[M]. 1980.\n注：以下按时间排序。\n[2] 李四. 论文题名[J]. 2020.\n";
        let raw_blocks = blocks(raw);
        assert_eq!(raw_blocks.len(), 3);
        assert_eq!(slice(raw, raw_blocks[1]), "注：以下按时间排序。");
    }

    #[test]
    fn external_region_lines_are_skipped_and_blocks_clipped() {
        let raw = "参考文献\n[1] 王力. 汉语史稿[M]. 1980.\n```text\n示例[2]\n```\n[3] 李四. 论文题名[J]. 2020.\n";
        let chars: Vec<char> = raw.chars().collect();
        let chars_vec: Vec<char> = raw.chars().collect();
        let fence = chars_vec
            .iter()
            .position(|c| *c == '`')
            .expect("fence present");
        let closing = chars_vec
            .windows(4)
            .position(|window| window == ['\n', '`', '`', '`'])
            .expect("closing fence present");
        let external = [Span::new(fence, closing + 4).expect("fence span valid")];
        let Some((start, end)) = find_section(&chars, &external) else {
            panic!("section found");
        };
        let span_blocks = segment_blocks(&chars, start, end, &external);
        assert_eq!(span_blocks.len(), 2);
        assert_eq!(slice(raw, span_blocks[0]), "[1] 王力. 汉语史稿[M]. 1980.");
    }
}
