//! 自有组守卫：从现行判定器与仓库判定模块译来的判据面——盘古豁免（设计已
//! 定的豁免面：日期、时刻、序次、量级、概数后缀与计量单位名）、注记括号
//! 锚点（悬空、虚词粘着与单字粘着）、锚连贯（塞英文退化形态的提示级启发
//! 式）与英文行无汉字守卫；容器面两具（混语与汉字豁免）住容器守卫件。一
//! 个名字对一个纯函数，有名字、有单元测试；判据与被替代的原判定一一对应
//! （对照关系登记在各规则的迁移记录里）；字符表以常量收口并与事实表登记
//! 面互指：汉字区段三区间（扩展甲区加基本区加兼容区，与登记表镜像互指）、
//! 注记括号锚点判定面的虚词面与例外词表、数字附随面的分秒号计量成员，改
//! 面先改表再同步此处。守卫收候选前后的字符、跨度与事实表，返回
//! 放行与否，不做输入输出、不读时钟、不取随机数、不写日志。

use super::container_gates::{ScriptClass, body_of, body_script_runs};
use super::named::{GuardFn, GuardId};

fn is_han(ch: char) -> bool {
    let code = ch as u32;
    (0x3400..=0x4DBF).contains(&code)
        || (0x4E00..=0x9FFF).contains(&code)
        || (0xF900..=0xFAFF).contains(&code)
}

fn char_before(chars: &[char], start: usize) -> Option<char> {
    start
        .checked_sub(1)
        .and_then(|index| chars.get(index))
        .copied()
}

const DATE_TIME_UNITS: [char; 6] = ['年', '月', '日', '时', '分', '秒'];

const SCALE_APPROX_SUFFIX: [char; 7] = ['万', '亿', '兆', '多', '余', '几', '来'];

const MEASURE_UNIT_WORDS: [char; 57] = [
    '米', '厘', '毫', '公', '千', '里', '吨', '克', '斤', '两', '升', '斗', '石', '寸', '尺', '磅',
    '度', '贝', '瓦', '赫', '帕', '牛', '焦', '安', '伏', '欧', '库', '卡', '摩', '坎', '尔', '斯',
    '天', '号', '元', '角',
    '个', // langspec:allow 与事实表镜像互指的机制常量，改面先改表再同步
    '项', '章', '节', '条', '款', '页', '行', '卷', '篇', '位', '名', '次', '遍', '回', '趟', '步',
    '种', '家', '层', '辆',
];

const ORDINAL_PREFIX: [char; 4] = ['第', '图', '表', '式'];

const GLOSS_FUNCTION_WORDS: [char; 3] = ['的', '是', '个']; // langspec:allow 与事实表镜像互指的机制常量，改面先改表再同步

const GLOSS_EXEMPT_RUNS: [&str; 2] = ["目的", "标的"]; // langspec:allow 与事实表镜像互指的机制常量，改面先改表再同步

pub fn pangu_pair_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let (start, end) = (input.span.start(), input.span.end());
    if end - start != 1 {
        return false;
    }
    let Some(west) = chars.get(start).copied() else {
        return false;
    };
    if west.is_ascii_digit() {
        return digit_adjacency_judged(chars, start);
    }
    let prev_han = char_before(chars, start).is_some_and(is_han);
    let next_han = chars.get(start + 1).copied().is_some_and(is_han);
    if !prev_han && !next_han {
        return false;
    }
    if input.sheets.has_term(&term_token(chars, start)) {
        return true;
    }
    segment_letter_runs_lone(&west_segment(chars, start))
}

fn digit_adjacency_judged(chars: &[char], west_at: usize) -> bool {
    if digit_run_preceded_by_ordinal(chars, west_at) {
        return false;
    }
    let prev_judged =
        char_before(chars, west_at).is_some_and(|ch| is_han(ch) && !exempt_han_member(ch));
    let next_judged = chars
        .get(west_at + 1)
        .copied()
        .is_some_and(|ch| is_han(ch) && !exempt_han_member(ch));
    prev_judged || next_judged
}

fn exempt_han_member(ch: char) -> bool {
    DATE_TIME_UNITS.contains(&ch)
        || SCALE_APPROX_SUFFIX.contains(&ch)
        || MEASURE_UNIT_WORDS.contains(&ch)
}

fn digit_run_preceded_by_ordinal(chars: &[char], west_at: usize) -> bool {
    let mut head = west_at;
    while head > 0 && char_before(chars, head).is_some_and(|ch| ch.is_ascii_digit()) {
        head -= 1;
    }
    char_before(chars, head).is_some_and(|ch| ORDINAL_PREFIX.contains(&ch))
}

fn term_token(chars: &[char], west_at: usize) -> Vec<char> {
    let mut low = west_at;
    while low > 0 && char_before(chars, low).is_some_and(is_term_char) {
        low -= 1;
    }
    let mut high = west_at + 1;
    while chars.get(high).is_some_and(|&ch| is_term_char(ch)) {
        high += 1;
    }
    chars.get(low..high).unwrap_or(&[]).to_vec()
}

fn is_term_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '+')
}

fn west_segment(chars: &[char], west_at: usize) -> Vec<char> {
    let mut low = west_at;
    while low > 0 && char_before(chars, low).is_some_and(|ch| ch.is_ascii_alphanumeric()) {
        low -= 1;
    }
    let mut high = west_at + 1;
    while chars.get(high).is_some_and(|ch| ch.is_ascii_alphanumeric()) {
        high += 1;
    }
    chars.get(low..high).unwrap_or(&[]).to_vec()
}

pub fn pangu_registered_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let (start, end) = (input.span.start(), input.span.end());
    if end - start != 1 {
        return false;
    }
    let Some(west) = chars.get(start).copied() else {
        return false;
    };
    if west.is_ascii_digit() {
        return digit_adjacency_judged(chars, start);
    }
    let prev_han = char_before(chars, start).is_some_and(is_han);
    let next_han = chars.get(start + 1).copied().is_some_and(is_han);
    if !prev_han && !next_han {
        return false;
    }
    input.sheets.has_term(&term_token(chars, start))
}

fn segment_letter_runs_lone(segment: &[char]) -> bool {
    let mut index = 0usize;
    let mut lone = false;
    while index < segment.len() {
        if !segment
            .get(index)
            .copied()
            .is_some_and(|ch| ch.is_ascii_alphabetic())
        {
            index += 1;
            continue;
        }
        let head = index;
        while index < segment.len()
            && segment
                .get(index)
                .copied()
                .is_some_and(|ch| ch.is_ascii_alphabetic())
        {
            index += 1;
        }
        if index - head >= 2 || segment.get(index) == Some(&'.') {
            return false;
        }
        lone = true;
    }
    lone
}

pub fn gloss_anchor_gate(input: &super::named::GuardInput<'_>) -> bool {
    let (start, end) = (input.span.start(), input.span.end());
    if end - start < 2 {
        return false;
    }
    let carries_foreign = body_script_runs(body_of(input.chars, (start, end)))
        .iter()
        .any(|(class, length)| *class == ScriptClass::Other && *length >= 2);
    carries_foreign && anchor_missing(input.chars, start)
}

fn anchor_missing(chars: &[char], start: usize) -> bool {
    let Some(prev) = char_before(chars, start) else {
        return true;
    };
    if prev == '\n' {
        let continuation = start
            .checked_sub(2)
            .and_then(|index| chars.get(index))
            .copied()
            .is_some_and(is_han);
        return !continuation;
    }
    if !is_han(prev) {
        return true;
    }
    let mut run = 0usize;
    while run < start && char_before(chars, start - run).is_some_and(is_han) {
        run += 1;
    }
    let tail: String = chars
        .get(start - run..start)
        .unwrap_or(&[])
        .iter()
        .collect();
    if GLOSS_EXEMPT_RUNS.iter().any(|word| tail.ends_with(word)) {
        return false;
    }
    if GLOSS_FUNCTION_WORDS.contains(&prev) {
        return true;
    }
    run == 1
}

pub fn gloss_coherence_gate(input: &super::named::GuardInput<'_>) -> bool {
    const FUNCTION_WORDS: [&str; 20] = [
        "a", "an", "the", "of", "to", "in", "on", "at", "by", "for", "with", "from", "and", "or",
        "but", "is", "are", "was", "were", "be",
    ];
    const MAX_LENGTH: usize = 24;
    let (start, end) = (input.span.start(), input.span.end());
    if end - start < 2 {
        return false;
    }
    let body = body_of(input.chars, (start, end));
    let runs = body_script_runs(body);
    let has_target = runs
        .iter()
        .any(|(class, length)| *class == ScriptClass::Han && *length >= 2);
    let has_foreign = runs
        .iter()
        .any(|(class, length)| *class == ScriptClass::Other && *length >= 2);
    if !has_foreign || has_target {
        return false;
    }
    let gloss: String = body.iter().collect();
    let words: Vec<String> = gloss
        .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '\''))
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    if words.len() >= 2
        && words
            .iter()
            .any(|word| FUNCTION_WORDS.contains(&word.as_str()))
    {
        return true;
    }
    gloss.split_whitespace().count() >= 3 && gloss.chars().count() > MAX_LENGTH
}

pub fn line_han_free_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let at = input.span.start();
    let mut head = at;
    while head > 0 && char_before(chars, head).is_some_and(|ch| ch != '\n') {
        head -= 1;
    }
    let mut tail = at;
    while tail < chars.len() && chars.get(tail).copied().is_some_and(|ch| ch != '\n') {
        tail += 1;
    }
    !chars
        .get(head..tail)
        .unwrap_or(&[])
        .iter()
        .copied()
        .any(is_han)
}

#[allow(
    clippy::expect_used,
    reason = "名册条目的守卫号是本文件常量字面量，解析不可能失败"
)]
pub fn entries() -> Vec<(GuardId, GuardFn)> {
    vec![
        (
            GuardId::parse("pangu-pair-gate").expect("built-in id must parse"),
            pangu_pair_gate as GuardFn,
        ),
        (
            GuardId::parse("pangu-registered-gate").expect("built-in id must parse"),
            pangu_registered_gate as GuardFn,
        ),
        (
            GuardId::parse("gloss-anchor-gate").expect("built-in id must parse"),
            gloss_anchor_gate as GuardFn,
        ),
        (
            GuardId::parse("gloss-coherence-gate").expect("built-in id must parse"),
            gloss_coherence_gate as GuardFn,
        ),
        (
            GuardId::parse("line-han-free-gate").expect("built-in id must parse"),
            line_han_free_gate as GuardFn,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::super::guard_test_kit::judge;
    use super::*;
    use crate::r#match::named::GuardInput;

    #[test]
    fn pangu_gate_judges_plain_adjacency_and_exempts_the_decided_faces() {
        assert!(
            judge("部署版本3服务", 4, 5, pangu_pair_gate),
            "版本3 仍判缺空格"
        );
        assert!(
            judge("负重5公斤", 2, 3, pangu_pair_gate),
            "the han side before the digit run is judged"
        );
        assert!(
            !judge("写于2008年8月8日", 5, 6, pangu_pair_gate),
            "dates stay exempt"
        );
        assert!(!judge("用时9时30分", 2, 3, pangu_pair_gate));
        assert!(!judge("备货，5万件起。", 3, 4, pangu_pair_gate));
        assert!(
            !judge("修订第3章与图3说明。", 3, 4, pangu_pair_gate),
            "ordinals led by the prefix stay exempt"
        );
        assert!(!judge("修订第3章与图3说明。", 7, 8, pangu_pair_gate));
        assert!(
            judge("读了300多万字", 2, 3, pangu_pair_gate),
            "a han side outside the exempt face is judged"
        );
    }

    #[test]
    fn pangu_gate_splits_registered_terms_from_unregistered_letter_runs() {
        use crate::core::span::Span;
        use crate::scan::class::Sheets;
        let registered = Sheets::try_new(
            Vec::new(),
            ('“', '”'),
            Vec::new(),
            Vec::new(),
            vec!["JSON".to_owned()],
        )
        .unwrap_or_else(|error| panic!("fixture fact sheet must be valid: {error}"));
        let term_chars = ['把', 'J', 'S', 'O', 'N', '数'];
        let open = GuardInput {
            chars: &term_chars,
            span: Span::new(1, 2).unwrap_or_else(|error| panic!("fixture span: {error}")),
            sheets: &registered,
        };
        assert!(
            pangu_pair_gate(&open),
            "registered term adjacency is pangu's to judge"
        );
        let close = GuardInput {
            chars: &term_chars,
            span: Span::new(4, 5).unwrap_or_else(|error| panic!("fixture span: {error}")),
            sheets: &registered,
        };
        assert!(pangu_pair_gate(&close), "both ends of the term judge");
        let run_chars = ['写', 'R', 'u', 's', 't', '码'];
        let run_input = GuardInput {
            chars: &run_chars,
            span: Span::new(4, 5).unwrap_or_else(|error| panic!("fixture span: {error}")),
            sheets: &Sheets::minimal(),
        };
        assert!(
            !pangu_pair_gate(&run_input),
            "a two-letter run belongs to the foreign rule"
        );
        let lone_chars = ['变', '量', 'x', '与', 'y'];
        let lone_input = GuardInput {
            chars: &lone_chars,
            span: Span::new(2, 3).unwrap_or_else(|error| panic!("fixture span: {error}")),
            sheets: &Sheets::minimal(),
        };
        assert!(
            pangu_pair_gate(&lone_input),
            "a lone letter stays on the pangu face"
        );
    }

    #[test]
    fn pangu_registered_gate_keeps_digits_and_terms_and_drops_lone_letters() {
        use crate::core::span::Span;
        use crate::r#match::named::GuardInput;
        use crate::scan::class::Sheets;
        let registered = Sheets::try_new(
            Vec::new(),
            ('“', '”'),
            Vec::new(),
            Vec::new(),
            vec!["JSON".to_owned()],
        )
        .unwrap_or_else(|error| panic!("fixture fact sheet must be valid: {error}"));
        assert!(
            judge("部署版本3服务", 4, 5, pangu_registered_gate),
            "the digit side judges like the pair gate"
        );
        assert!(
            !judge("写于2008年8月8日", 5, 6, pangu_registered_gate),
            "the decided exemption faces stay exempt"
        );
        let term_chars = ['把', 'J', 'S', 'O', 'N', '数'];
        let open = GuardInput {
            chars: &term_chars,
            span: Span::new(1, 2).unwrap_or_else(|error| panic!("fixture span: {error}")),
            sheets: &registered,
        };
        assert!(
            pangu_registered_gate(&open),
            "a registered term keeps its pangu judgment"
        );
        let lone_input = GuardInput {
            chars: &['变', '量', 'x', '与', 'y'],
            span: Span::new(2, 3).unwrap_or_else(|error| panic!("fixture span: {error}")),
            sheets: &Sheets::minimal(),
        };
        assert!(
            !pangu_registered_gate(&lone_input),
            "a lone letter leaves the pangu face for the foreign rule"
        );
    }

    #[test]
    fn gloss_anchor_gate_flags_dangling_function_and_single_han_anchors() {
        assert!(
            judge("开会了。（pipeline）工具", 4, 14, gloss_anchor_gate),
            "a bracket after a period is dangling"
        );
        assert!(
            judge("工具的（pipeline）形态", 3, 13, gloss_anchor_gate),
            "a function word is sticky"
        );
        assert!(
            judge("径（pipeline）形态", 1, 11, gloss_anchor_gate),
            "a single han char is sticky"
        );
        assert!(
            !judge("管道（pipeline）工具", 2, 12, gloss_anchor_gate),
            "a two-char term anchors"
        );
        assert!(
            !judge("工作目的（deadline）管理", 4, 14, gloss_anchor_gate),
            "the exempt runs pass"
        );
        assert!(
            !judge("（神经网）络", 0, 5, gloss_anchor_gate),
            "a han-only body is out of scope"
        );
    }

    #[test]
    fn gloss_coherence_gate_flags_phrase_like_and_overlong_glosses() {
        assert!(
            judge("（state of the art）技术", 0, 18, gloss_coherence_gate),
            "function words read like a phrase"
        );
        assert!(
            judge(
                "（distributed machine learning system）架构",
                0,
                37,
                gloss_coherence_gate
            ),
            "an overlong gloss reads like a clause"
        );
        assert!(
            !judge("（pipeline）工具", 0, 10, gloss_coherence_gate),
            "a short term gloss passes"
        );
        assert!(
            !judge("（深度学习 pipeline）工具", 0, 13, gloss_coherence_gate),
            "a mixed body is the mixing rule's face"
        );
    }

    #[test]
    fn guards_read_the_registered_han_face_beyond_the_basic_block() {
        assert!(
            !judge("㐀㐁（pipeline）形", 2, 12, gloss_anchor_gate),
            "a two-glyph compatibility-range run anchors the bracket"
        );
        assert!(
            judge("，5㐀", 1, 2, pangu_pair_gate),
            "a digit beside an extension block glyph is judged"
        );
        assert!(
            !judge("数值豈,done", 3, 4, line_han_free_gate),
            "a compatibility range glyph silences the han-free line gate"
        );
    }

    #[test]
    fn line_han_free_gate_silences_lines_carrying_han() {
        assert!(judge("value，done", 5, 6, line_han_free_gate));
        assert!(!judge("数值，done", 3, 4, line_han_free_gate));
        assert!(
            judge("第一行\nvalue，done", 7, 8, line_han_free_gate),
            "the line bound stops at the newline"
        );
    }
}
