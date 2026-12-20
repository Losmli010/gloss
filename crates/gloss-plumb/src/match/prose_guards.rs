//! 散文组内置守卫：混排组与杂项规则从冗长正则改写来的语境判据，一个名字对
//! 一个纯函数。判据与原式分支一一对应（对照关系登记在各规则的迁移记录
//! 里）；字符集与词表一律以常量收口，与被替代的原式逐字对应，改判据先改
//! 原式口径，差分批次复核。不写日志、不读时钟、不取随机数，纯函数。

use super::named::{GuardFn, GuardId};

fn is_han(ch: char) -> bool {
    ('\u{4E00}'..='\u{9FFF}').contains(&ch)
}

fn char_before(chars: &[char], start: usize, offset: usize) -> Option<char> {
    start
        .checked_sub(offset + 1)
        .and_then(|index| chars.get(index))
        .copied()
}

fn char_after(chars: &[char], end: usize, offset: usize) -> Option<char> {
    chars.get(end + offset).copied()
}

const WORDS_COMMON: [&str; 52] = [
    "is", "are", "was", "were", "be", "been", "being", "am", "do", "does", "did", "can", "could",
    "will", "would", "shall", "should", "may", "might", "must", "have", "has", "had", "to", "of",
    "in", "on", "at", "for", "with", "by", "that", "this", "those", "what", "why", "how", "who",
    "whom", "whose", "where", "when", "which", "if", "not", "no", "you", "we", "they", "he", "she",
    "it",
];

const WORDS_COLON: [&str; 39] = [
    "all", "is", "are", "was", "were", "be", "been", "am", "do", "does", "did", "has", "have",
    "had", "will", "would", "can", "could", "shall", "should", "must", "may", "might", "not", "no",
    "never", "here", "there", "i", "you", "he", "she", "it", "we", "they", "this", "that", "these",
    "those",
];

fn contains_word(text: &[char], word: &str) -> bool {
    let units: Vec<char> = word.chars().collect();
    if units.len() > text.len() {
        return false;
    }
    for at in 0..=(text.len() - units.len()) {
        let head_ok = !text.get(at).is_some_and(|ch| ch.is_ascii_alphabetic())
            || at == 0
            || !text.get(at - 1).is_some_and(|ch| ch.is_ascii_alphabetic());
        let matched = text.get(at..at + units.len()).is_some_and(|window| {
            window
                .iter()
                .zip(units.iter())
                .all(|(left, right)| left.to_ascii_lowercase() == *right)
        });
        let tail = at + units.len();
        let tail_ok =
            tail == text.len() || !text.get(tail).is_some_and(|ch| ch.is_ascii_alphabetic());
        if head_ok && matched && tail_ok {
            return true;
        }
    }
    false
}

const PROPER_NOUN_FORMS: [&str; 10] = [
    "javascript",
    "iphone",
    "github",
    "python",
    "macos",
    "ipad",
    "java",
    "dna",
    "rna",
    "ios",
];

pub fn quoted_proper_noun_yield_gate(input: &super::named::GuardInput<'_>) -> bool {
    let span = input
        .chars
        .get(input.span.start()..input.span.end())
        .unwrap_or(&[]);
    !PROPER_NOUN_FORMS
        .iter()
        .any(|form| contains_word(span, form))
}

pub fn quoted_word_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let (start, end) = (input.span.start(), input.span.end());
    if char_before(chars, start, 0).is_some_and(is_han) {
        return true;
    }
    if start >= 2
        && chars.get(start - 2).copied().is_some_and(is_han)
        && chars.get(start - 1) == Some(&' ')
    {
        return true;
    }
    let after = char_after(chars, end, 0);
    if after.is_some_and(is_han) {
        return true;
    }
    after == Some(' ') && char_after(chars, end, 1).is_some_and(is_han)
}

pub fn bare_sentence_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let (start, end) = (input.span.start(), input.span.end());
    if char_before(chars, start, 0) == Some('“') || char_after(chars, end, 0) == Some('”') {
        // langspec:allow 守卫判据机制常量
        return false;
    }
    if char_before(chars, start, 0).is_some_and(is_han) {
        return true;
    }
    if start >= 2
        && chars.get(start - 2).copied().is_some_and(is_han)
        && chars.get(start - 1) == Some(&' ')
    {
        return true;
    }
    let after = char_after(chars, end, 0);
    if after.is_some_and(is_han) {
        return true;
    }
    after == Some(' ') && char_after(chars, end, 1).is_some_and(is_han)
}

const PARALLEL_LEAD: [char; 20] = [
    '。', '、', '，', '；', '：', '？', // langspec:allow 守卫判据机制常量
    '！', '…', '—', '―', '·', // langspec:allow 守卫判据机制常量
    '”', '’', '》', '〉', '」', '』', '】', '〕', // langspec:allow 守卫判据机制常量
    '）',
];

pub fn parallel_comma_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let start = input.span.start();
    let lead = |offset: usize| char_before(chars, start, offset);
    let gap = |offset: usize| {
        matches!(
            char_before(chars, start, offset),
            Some(' ') | Some('\t') | Some('\n')
        )
    };
    let han = |ch: char| is_han(ch) || PARALLEL_LEAD.contains(&ch) || ch == '\n';
    if lead(0).is_some_and(han) {
        return true;
    }
    if lead(1).is_some_and(han) && gap(0) {
        return true;
    }
    lead(2).is_some_and(han) && gap(0) && gap(1)
}

const BRACE_SET: [char; 22] = [
    '—', '―', '…', '·', '“', '”', // langspec:allow 守卫判据机制常量
    '‘', '’', '〈', '〉', '《', '》', '「', '」', '『', '』', '【', '】',
    '〔', // langspec:allow 守卫判据机制常量
    '〕', '（', '）',
];

pub fn cn_punct_space_side(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let (start, end) = (input.span.start(), input.span.end());
    let before = char_before(chars, start, 0);
    let after = char_after(chars, end, 0);
    let branch1 = before.is_some_and(|ch| ch.is_ascii_alphabetic())
        && after.is_some_and(|ch| BRACE_SET.contains(&ch))
        && !resumes_with_word(chars, end)
        && !resumes_with_curly(chars, end);
    let sandwich = sandwiched_brace_run(chars, start);
    let branch2 = before
        .is_some_and(|ch| BRACE_SET.contains(&ch) && !matches!(ch, '“' | '”' | '‘' | '’'))
    // langspec:allow 守卫判据机制常量
        && after.is_some_and(|ch| ch.is_ascii_alphabetic())
        && !sandwich;
    branch1 || branch2
}

fn sandwiched_brace_run(chars: &[char], start: usize) -> bool {
    let brace_at = |mut cursor: usize, count: usize| -> bool {
        for _ in 0..count {
            match cursor.checked_sub(1).and_then(|index| chars.get(index)) {
                Some(ch) if BRACE_SET.contains(ch) => cursor -= 1,
                _ => return false,
            }
        }
        true
    };
    let space_at = |mut cursor: usize, count: usize| -> bool {
        for _ in 0..count {
            match cursor.checked_sub(1).and_then(|index| chars.get(index)) {
                Some(' ') | Some('\t') => cursor -= 1,
                _ => return false,
            }
        }
        true
    };
    (1..=3).any(|braces| {
        (1..=2).any(|spaces| {
            let head = start.saturating_sub(braces + spaces);
            brace_at(start, braces)
                && space_at(start - braces, spaces)
                && head > 0
                && chars
                    .get(head - 1)
                    .is_some_and(|ch| ch.is_ascii_alphabetic())
        })
    })
}

fn resumes_with_word(chars: &[char], from: usize) -> bool {
    let mut at = from;
    while matches!(chars.get(at), Some(' ') | Some('\t')) {
        at += 1;
    }
    let mut braces = 0usize;
    while chars.get(at).is_some_and(|ch| BRACE_SET.contains(ch)) {
        at += 1;
        braces += 1;
    }
    if braces == 0 {
        return false;
    }
    while matches!(chars.get(at), Some(' ') | Some('\t')) {
        at += 1;
    }
    chars.get(at).is_some_and(|ch| ch.is_ascii_alphabetic())
}

fn resumes_with_curly(chars: &[char], from: usize) -> bool {
    let mut at = from;
    while matches!(chars.get(at), Some(' ') | Some('\t')) {
        at += 1;
    }
    matches!(
        chars.get(at).copied(),
        Some('“') | Some('”') | Some('‘') | Some('’') // langspec:allow 守卫判据机制常量
    )
}

const SENTENCE_STOPS: [char; 6] = ['。', '！', '？', '；', '…', '—']; // langspec:allow 守卫判据机制常量

pub fn sentence_start_capital_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let start = input.span.start();
    if start == 0 {
        return true;
    }
    char_before(chars, start, 0).is_some_and(|ch| SENTENCE_STOPS.contains(&ch))
}

pub fn en_question_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let span = chars
        .get(input.span.start()..input.span.end())
        .unwrap_or(&[]);
    if !span.iter().any(|ch| *ch == ' ' || *ch == '\t') {
        return false;
    }
    WORDS_COMMON.iter().any(|word| contains_word(span, word))
}

pub fn en_book_title_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let slice = chars
        .get(input.span.start()..input.span.end())
        .unwrap_or(&[]);
    for window in slice.windows(3) {
        if let [head, middle, tail] = window
            && head.is_ascii_digit()
            && matches!(*middle, '—' | '–' | '-') // langspec:allow 守卫判据机制常量
            && tail.is_ascii_digit()
        {
            return false;
        }
    }
    true
}

const SUBTITLE_LEAD: [char; 17] = [
    '，', '。', '、', '；', '：', // langspec:allow 守卫判据机制常量
    '？', '！', '…', '—', '（', '）', '《', '》', '〈', '〉', '【', '】',
];

pub fn subtitle_dash_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let start = input.span.start();
    if start == 0 {
        return true;
    }
    let lead = |offset: usize| {
        char_before(chars, start, offset)
            .is_some_and(|ch| is_han(ch) || SUBTITLE_LEAD.contains(&ch))
    };
    if lead(0) {
        return true;
    }
    lead(1)
        && matches!(
            char_before(chars, start, 0),
            Some(' ') | Some('\t') | Some('\u{3000}')
        )
}

pub fn article_subtitle_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let slice = chars
        .get(input.span.start()..input.span.end())
        .unwrap_or(&[]);
    let Some(colon) = slice.iter().position(|ch| matches!(ch, '：' | ':')) else {
        // langspec:allow 守卫判据机制常量
        return false;
    };
    let head = slice.get(..colon).unwrap_or(&[]);
    let mut word_count = 0usize;
    let mut in_word = false;
    for ch in head {
        let is_letter = ch.is_ascii_alphabetic();
        if is_letter && !in_word {
            word_count += 1;
        }
        in_word = is_letter;
    }
    let has_pair = head.windows(2).any(|pair| {
        pair.first().is_some_and(|ch| ch.is_ascii_alphabetic()) && pair.get(1) == Some(&' ')
    }) && head
        .last()
        .copied()
        .is_some_and(|last| last.is_ascii_alphabetic());
    if word_count < 2 || !has_pair {
        return false;
    }
    !WORDS_COLON.iter().any(|word| contains_word(head, word))
}

pub fn shell_colon_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let slice = chars
        .get(input.span.start()..input.span.end())
        .unwrap_or(&[]);
    WORDS_COLON.iter().any(|word| contains_word(slice, word))
}

pub fn shell_period_gate(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let slice = chars
        .get(input.span.start()..input.span.end())
        .unwrap_or(&[]);
    if !slice.iter().any(|ch| *ch == ' ' || *ch == '\t') {
        return false;
    }
    WORDS_COMMON.iter().any(|word| contains_word(slice, word))
}

#[allow(
    clippy::expect_used,
    clippy::too_many_lines,
    reason = "名册是一张纯表：条目一个名字一个函数，行数随守卫数线性增长，拆表只会伤可读"
)]
pub fn entries() -> Vec<(GuardId, GuardFn)> {
    let mut entries = vec![
        (
            GuardId::parse("article-subtitle-gate").expect("built-in id must parse"),
            article_subtitle_gate as GuardFn,
        ),
        (
            GuardId::parse("bare-sentence-gate").expect("built-in id must parse"),
            bare_sentence_gate as GuardFn,
        ),
        (
            GuardId::parse("cn-punct-space-side").expect("built-in id must parse"),
            cn_punct_space_side as GuardFn,
        ),
        (
            GuardId::parse("en-book-title-gate").expect("built-in id must parse"),
            en_book_title_gate as GuardFn,
        ),
        (
            GuardId::parse("en-question-gate").expect("built-in id must parse"),
            en_question_gate as GuardFn,
        ),
        (
            GuardId::parse("parallel-comma-gate").expect("built-in id must parse"),
            parallel_comma_gate as GuardFn,
        ),
        (
            GuardId::parse("quoted-proper-noun-yield-gate").expect("built-in id must parse"),
            quoted_proper_noun_yield_gate as GuardFn,
        ),
        (
            GuardId::parse("quoted-word-gate").expect("built-in id must parse"),
            quoted_word_gate as GuardFn,
        ),
        (
            GuardId::parse("sentence-start-capital-gate").expect("built-in id must parse"),
            sentence_start_capital_gate as GuardFn,
        ),
        (
            GuardId::parse("shell-colon-gate").expect("built-in id must parse"),
            shell_colon_gate as GuardFn,
        ),
        (
            GuardId::parse("shell-period-gate").expect("built-in id must parse"),
            shell_period_gate as GuardFn,
        ),
        (
            GuardId::parse("subtitle-dash-gate").expect("built-in id must parse"),
            subtitle_dash_gate as GuardFn,
        ),
    ];
    entries.extend(super::annotate_guards::entries());
    entries
}

#[cfg(test)]
mod tests {
    use super::super::guard_test_kit::judge;
    use super::*;

    #[test]
    fn proper_noun_forms_match_the_degraded_rule_pattern_face() {
        let source =
            include_str!("../../pack/rules/c5-mixed-text/C5-015.mixed.proper-noun-degraded.toml");
        let line = source
            .lines()
            .find_map(|line| line.strip_prefix("pattern = \"(?:"))
            .expect("the degraded rule carries its alternation face on one line");
        let face = line
            .strip_suffix(r#")""#)
            .expect("the alternation face closes on the same line");
        let mut from_rule: Vec<&str> = face.split('|').collect();
        from_rule.sort_unstable();
        let mut from_guard = PROPER_NOUN_FORMS.to_vec();
        from_guard.sort_unstable();
        assert_eq!(
            from_guard, from_rule,
            "the guard constant and the rule pattern are one list"
        );
    }

    #[test]
    fn quoted_proper_noun_yield_gate_vetoes_candidates_containing_registered_forms() {
        let guard = quoted_proper_noun_yield_gate as GuardFn;
        assert!(
            !judge("他说“iPhone changed everything.”之后走了。", 1, 31, guard),
            "a candidate carrying a registered brand vetoes the whole-sentence repair"
        );
        assert!(
            !judge("他说“IPHONE changed everything.”之后走了。", 1, 31, guard),
            "the scan is case-insensitive like the provider face"
        );
        assert!(
            judge("他说“money talks.”然后走了。", 1, 13, guard),
            "a lowercase sentence without brands keeps its repair path"
        );
        assert!(
            judge("他说“the ipados review.”然后走了。", 1, 22, guard),
            "longer words over a registered form are not the registered form"
        );
    }

    #[test]
    fn quoted_word_gate_reads_the_three_lead_windows() {
        let guard = quoted_word_gate as GuardFn;
        assert!(
            judge("本\u{201c}as\u{201d}文", 1, 4, guard),
            "han before the quote passes"
        );
        assert!(
            !judge("x \"as\" y", 2, 5, guard),
            "latin context stays silent"
        );
    }

    #[test]
    fn book_title_gate_vetoes_the_number_dash_form() {
        let guard = en_book_title_gate as GuardFn;
        assert!(
            judge("《Self Regained》", 1, 14, guard),
            "plain title passes"
        );
        assert!(
            judge("《The Waste Land》", 1, 15, guard),
            "multi-word title passes"
        );
        assert!(!judge("《1-2》", 1, 4, guard), "number-dash form vetoes");
    }

    #[test]
    fn paren_strip_gate_vetoes_the_function_word_head() {
        let guard = crate::r#match::annotate_guards::paren_strip_gate as GuardFn;
        assert!(
            !judge("团队选了（Python）解释器", 0, 12, guard),
            "aux-ending head vetoes"
        );
        assert!(
            judge("深度学习（deep learning）发展", 0, 19, guard),
            "plain head passes"
        );
    }

    #[test]
    fn paren_dup_gate_detects_the_repeated_han_tail() {
        let guard = crate::r#match::annotate_guards::paren_dup_gate as GuardFn;
        assert!(
            judge("深度学习（deep learning 深度学习）发展", 4, 24, guard),
            "repeated tail passes"
        );
        assert!(
            !judge("深度学习（deep learning）发展", 4, 19, guard),
            "plain annotation stays silent"
        );
    }

    #[test]
    fn term_annotate_gate_vetoes_paren_inner_and_word_fragments() {
        let guard = crate::r#match::annotate_guards::term_annotate_gate as GuardFn;
        assert!(
            !judge("混排（transformer 架构）样例", 3, 14, guard),
            "paren-inner veto fires without a han lead"
        );
        assert!(!judge("前缀aAPI后缀", 3, 6, guard), "alnum boundary vetoes");
        assert!(
            judge("采用 transformer 的架构", 3, 14, guard),
            "han lead still passes"
        );
        assert!(
            judge("Transformer 是基石", 0, 11, guard),
            "sentence start with han after passes"
        );
    }

    #[test]
    fn en_question_gate_requires_a_space_and_a_function_word() {
        let guard = en_question_gate as GuardFn;
        assert!(
            judge("“Does it work？”", 1, 14, guard),
            "question body passes"
        );
        assert!(
            !judge("“Fine。”", 1, 6, guard),
            "no function word stays silent"
        );
    }

    #[test]
    fn subtitle_and_colon_gates_read_their_lead_windows() {
        let subtitle = subtitle_dash_gate as GuardFn;
        assert!(judge("书名 Self—A 序", 3, 8, subtitle), "han lead passes");
        let colon = article_subtitle_gate as GuardFn;
        assert!(
            judge("“The Waste Land：A Suite”", 0, 24, colon),
            "two-word head passes"
        );
        assert!(
            !judge("“It is：fine”", 0, 12, colon),
            "function-word head vetoes"
        );
    }
}
