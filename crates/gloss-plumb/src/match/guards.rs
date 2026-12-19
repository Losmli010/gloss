//! 内置命名守卫名册：从冗长正则改写成纯函数的启发式判据，一个名字对一个
//! 纯函数，有名字、有单元测试、可进有界证明。守卫收候选前后的字符、跨度
//! 与事实表，返回放行与否，不做输入输出、不读时钟、不取随机数。名册是
//! 构造期校验的封闭名册，规则文件的匹配守卫名按名字引用；名册内容随
//! 规则迁入批次逐条登记，本件立名册的装配面与首批守卫。
//!
//! 首批守卫随字段族迁入落地，每具的判据与被替代的原式分支一一对应（对照
//! 关系登记在各规则的迁移记录里）；字符表一律以常量收口，不在判定里散落。
//! 各字符集与原式逐字对应，改判据先改原式口径，差分批次复核。

use super::named::{GuardFn, GuardId, GuardRegistry, GuardRegistryError};

fn is_han(ch: char) -> bool {
    ('\u{4E00}'..='\u{9FFF}').contains(&ch)
}

fn is_digit(ch: char) -> bool {
    ch.is_ascii_digit()
}

const NUMERALS: [char; 10] = ['一', '二', '三', '四', '五', '六', '七', '八', '九', '十'];

fn is_numeral(ch: char) -> bool {
    NUMERALS.contains(&ch)
}

const AUX_DASH_FULL: [char; 73] = [
    '的', // langspec:allow 守卫判据机制常量
    '是', '了', '着', '过', '吗', '呢', '吧', '嘛', '啊', '呀', '哦', '哟', '喽', '啦', '哩', '呗',
    '之', '乎', '者', '矣', '焉', '哉', '么', '你', '我', '他', '她', '它', '您', '咱', '俩', '谁',
    '哪', '这', '此', '该', '每', '各', '某', '另', '并', '而', '且', '或', '及', '与', '但', '况',
    '虽', '则', '故', '不', '没', '未', '非', '很', '太', '挺', '更', '才', '就', '便', '再', '还',
    '总', '共', '均', '只', '仅', '要', '然', '所',
];

const AUX_DASH_RIGHT: [char; 71] = [
    '是', // langspec:allow 守卫判据机制常量
    '了', '着', '过', '吗', '呢', '吧', '嘛', '啊', '呀', '哦', '哟', '喽', '啦', '哩', '呗', '乎',
    '者', '矣', '焉', '哉', '么', '你', '我', '他', '她', '它', '您', '咱', '俩', '谁', '哪', '这',
    '此', '该', '每', '各', '某', '另', '并', '而', '且', '或', '及', '与', '但', '况', '虽', '则',
    '故', '不', '没', '未', '非', '很', '太', '挺', '更', '才', '就', '便', '再', '还', '总', '共',
    '均', '只', '仅', '要', '然', '所',
];

const AUX_PERIOD_BEFORE: [char; 14] = [
    '了', '的', // langspec:allow 守卫判据机制常量
    '是', '着', '们', '吧', '吗', '呢', '啊', '呀', '哦', '说', '问', '答',
];

const AUX_PERIOD_AFTER: [char; 44] = [
    '的', // langspec:allow 守卫判据机制常量
    '是', '在', '就', '也', '都', '还', '才', '便', '很', '下', '上', '后', '前', '再', '另', '其',
    '此', '该', '各', '每', '某', '最', '更', '并', '而', '且', '或', '及', '与', '和', '向', '从',
    '将', '把', '被', '以', '为', '之', '了', '呢', '吧', '吗', '啊',
];

fn in_set(set: &[char], ch: char) -> bool {
    set.contains(&ch)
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

fn all_han(slice: &[char]) -> bool {
    slice.iter().copied().all(is_han)
}

pub fn period_cn_context(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let (start, end) = (input.span.start(), input.span.end());
    let han_pair_before = start >= 2 && chars.get(start - 2..start).is_some_and(all_han);
    let aux_before = char_before(chars, start, 0).is_some_and(|ch| in_set(&AUX_PERIOD_BEFORE, ch));
    let han_pair_after = chars.get(end..end + 2).map(all_han).unwrap_or(false);
    let aux_after = char_after(chars, end, 0).is_some_and(|ch| in_set(&AUX_PERIOD_AFTER, ch));
    let contextual = !han_pair_before || aux_before || !han_pair_after || aux_after;
    if !contextual {
        return false;
    }
    !ordinal_list_before(chars, start)
}

pub fn ordinal_list_before(chars: &[char], start: usize) -> bool {
    if chars.get(start).copied() != Some('.') {
        return false;
    }
    let dot = start;
    let mut numeral_head = dot;
    let mut count = 0usize;
    while count < 3
        && numeral_head > 0
        && chars.get(numeral_head - 1).copied().is_some_and(is_numeral)
    {
        numeral_head -= 1;
        count += 1;
    }
    let _ = dot;
    if count == 0 {
        return false;
    }
    let mut cursor = numeral_head;
    while cursor > 0
        && chars
            .get(cursor - 1)
            .copied()
            .is_some_and(|ch| ch == ' ' || ch == '\t' || ch == '\u{3000}')
    {
        cursor -= 1;
    }
    cursor == 0
        || chars
            .get(cursor - 1)
            .copied()
            .is_some_and(|ch| matches!(ch, '\n' | '：' | '，' | '。' | '；' | '、' | '！' | '？'))
    // langspec:allow 守卫判据机制常量
}

const COMPOUND_AFTER_HE: [char; 33] = [
    '睦', '平', '谐', '风', '声', '气', '善', '煦', '约', '谈', '服', '面', '尚', '亲', '缓', '解',
    '好', '局', '数', '弦', '衣', '悦', '颜', '顺', '议', '棋', '美', '鸣', '洽', '衷', '暖', '乐',
    '诗',
];

const COMPOUND_AFTER_JI: [char; 9] = ['时', '格', '早', '第', '龄', '物', '至', '冠', '笄'];

const SEPARATOR_SLASH: [char; 2] = ['/', '／']; // langspec:allow 守卫判据机制常量

pub fn dunhao_conjunction_word(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let end = input.span.end();
    let Some(conj) = chars.get(end - 1).copied() else {
        return true;
    };
    if char_after(chars, end, 0).is_some_and(|ch| in_set(&SEPARATOR_SLASH, ch)) {
        return false;
    }
    let compound = match conj {
        '和' => char_after(chars, end, 0).is_some_and(|ch| in_set(&COMPOUND_AFTER_HE, ch)),
        '及' => char_after(chars, end, 0).is_some_and(|ch| in_set(&COMPOUND_AFTER_JI, ch)),
        _ => false,
    };
    if !compound {
        return true;
    }
    let conj_at = end - 1;
    conj_at >= 2
        && chars.get(conj_at - 2..conj_at).is_some_and(|pair| {
            matches!(pair.first(), Some('和' | '及' | '或' | '与' | '并'))
                && pair.get(1) == Some(&'、') // langspec:allow 守卫判据机制常量
        })
}

const GEO_CITY_PAIRS: [&str; 32] = [
    "北京", "上海", "天津", "重庆", "广州", "深圳", "南京", "杭州", "武汉", "成都", "西安", "郑州",
    "长沙", "苏州", "青岛", "大连", "厦门", "宁波", "无锡", "合肥", "福州", "济南", "沈阳", "昆明",
    "南昌", "贵阳", "南宁", "兰州", "太原", "香港", "澳门", "台北",
];

const GEO_CITY_SHORT: [char; 9] = ['京', '沪', '津', '渝', '穗', '蓉', '甬', '厦', '杭'];

fn starts_with_any(text: &[char], prefixes: &[&str]) -> bool {
    prefixes.iter().any(|prefix| {
        let units: Vec<char> = prefix.chars().collect();
        text.len() >= units.len() && text.get(..units.len()) == Some(units.as_slice())
    })
}

fn ends_with_any(text: &[char], suffixes: &[&str]) -> bool {
    suffixes.iter().any(|suffix| {
        let units: Vec<char> = suffix.chars().collect();
        text.len() >= units.len() && text.get(text.len() - units.len()..) == Some(units.as_slice())
    })
}

pub fn dash_length_guard(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let (start, end) = (input.span.start(), input.span.end());
    let before = char_before(chars, start, 0);
    let after = char_after(chars, end, 0);
    if before.is_some_and(|ch| is_digit(ch) || ch == '—' || matches!(ch, '年' | '月' | '日'))
    // langspec:allow 守卫判据机制常量
        || after.is_some_and(|ch| is_digit(ch) || ch == '—' || matches!(ch, '年' | '月' | '日'))
    {
        return false;
    }
    if before.is_some_and(|ch| ch.is_ascii_alphanumeric())
        && after.is_some_and(|ch| ch.is_ascii_alphanumeric())
    {
        return false;
    }
    if em_dash_han_run_before(chars, start) {
        return false;
    }
    if aux_han_run_before(chars, start) {
        return false;
    }
    if geo_pair_around(chars, start, end) {
        return false;
    }
    if han_chain_after(chars, end) {
        return false;
    }
    dash_prefix_or_right_aux(chars, start, end)
}

fn em_dash_han_run_before(chars: &[char], start: usize) -> bool {
    for run in 1..=12usize {
        let Some(head) = start.checked_sub(run + 1) else {
            break;
        };
        if chars.get(head) == Some(&'—') && chars.get(head + 1..start).is_some_and(all_han) {
            // langspec:allow 守卫判据机制常量
            return true;
        }
    }
    false
}

fn aux_han_run_before(chars: &[char], start: usize) -> bool {
    for aux in ['的', '是', '了', '着', '过'] {
        // langspec:allow 守卫判据机制常量
        for run in 2..=5usize {
            let Some(head) = start.checked_sub(1 + run) else {
                break;
            };
            if chars.get(head) == Some(&aux)
                && chars.get(head + 1..start).is_some_and(|slice| {
                    slice
                        .iter()
                        .copied()
                        .all(|ch| is_han(ch) && !in_set(&AUX_DASH_FULL, ch))
                })
            {
                return true;
            }
        }
    }
    false
}

fn geo_pair_around(chars: &[char], start: usize, end: usize) -> bool {
    let left_tail = chars.get(start.saturating_sub(2)..start).unwrap_or(&[]);
    let right_head = chars.get(end..(end + 2).min(chars.len())).unwrap_or(&[]);
    let full_pair =
        starts_with_any(right_head, &GEO_CITY_PAIRS) && ends_with_any(left_tail, &GEO_CITY_PAIRS);
    let short_pair = char_before(chars, start, 0).is_some_and(|ch| in_set(&GEO_CITY_SHORT, ch))
        && char_after(chars, end, 0).is_some_and(|ch| in_set(&GEO_CITY_SHORT, ch));
    full_pair || short_pair
}

fn han_chain_after(chars: &[char], end: usize) -> bool {
    let mut count = 0usize;
    let mut at = end;
    while count < 12 && chars.get(at).copied().is_some_and(is_han) {
        at += 1;
        count += 1;
    }
    if count == 0 {
        return false;
    }
    chars.get(at).copied() == Some('—') && chars.get(at + 1).copied() != Some('—')
    // langspec:allow 守卫判据机制常量
}

fn dash_prefix_or_right_aux(chars: &[char], start: usize, end: usize) -> bool {
    let prefix = (0..=11).any(|distance| {
        let head = start.checked_sub(distance + 1);
        head.is_some_and(|head| {
            chars
                .get(head)
                .is_some_and(|ch| in_set(&AUX_DASH_FULL, *ch))
                && chars.get(head + 1..start).is_some_and(all_han)
        })
    });
    if prefix {
        return true;
    }
    (1..=3).any(|run| {
        chars.get(end..end + run + 1).is_some_and(|slice| {
            all_han(slice.get(..run).unwrap_or(&[]))
                && slice
                    .get(run)
                    .is_some_and(|ch| in_set(&AUX_DASH_RIGHT, *ch))
        })
    })
}

pub fn dash_year_pair_guard(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let (start, end) = (input.span.start(), input.span.end());
    let mut left = 0usize;
    while left < 5 && start > left && chars.get(start - left - 1).copied().is_some_and(is_digit) {
        left += 1;
    }
    if left != 4 {
        return true;
    }
    let right = chars.get(end..end + 4);
    if right.map(|four| four.iter().copied().all(is_digit)) != Some(true) {
        return true;
    }
    let clean_tail = char_after(chars, end, 4).is_none_or(|ch| !is_digit(ch));
    !(clean_tail)
}

pub fn cn_en_dash_boundary_guard(input: &super::named::GuardInput<'_>) -> bool {
    let chars = input.chars;
    let (start, end) = (input.span.start(), input.span.end());
    let before = char_before(chars, start, 0);
    let after = char_after(chars, end, 0);
    match (before, after) {
        (Some(ch), Some(a)) if ch.is_ascii_alphabetic() && is_han(a) => !(1..=3).any(|run| {
            chars.get(end..end + run + 1).is_some_and(|slice| {
                all_han(slice.get(..run).unwrap_or(&[]))
                    && slice
                        .get(run)
                        .is_some_and(|ch| in_set(&AUX_DASH_RIGHT, *ch))
            })
        }),
        (Some(ch), Some(a)) if is_han(ch) && a.is_ascii_alphabetic() => {
            let mut count = 0usize;
            let mut at = start;
            while count < 11 && at > 0 && chars.get(at - 1).copied().is_some_and(is_han) {
                if chars
                    .get(at - 1)
                    .is_some_and(|ch| in_set(&AUX_DASH_FULL, *ch))
                {
                    return false;
                }
                at -= 1;
                count += 1;
            }
            true
        }
        _ => false,
    }
}

#[allow(
    clippy::expect_used,
    reason = "名册条目的守卫号是本文件常量字面量，解析不可能失败"
)]
pub fn builtin() -> Result<GuardRegistry, GuardRegistryError> {
    let mut entries: Vec<(GuardId, GuardFn)> = vec![
        (
            GuardId::parse("cn-en-dash-boundary").expect("built-in id must parse"),
            cn_en_dash_boundary_guard as GuardFn,
        ),
        (
            GuardId::parse("dash-length").expect("built-in id must parse"),
            dash_length_guard as GuardFn,
        ),
        (
            GuardId::parse("dash-year-pair").expect("built-in id must parse"),
            dash_year_pair_guard as GuardFn,
        ),
        (
            GuardId::parse("dunhao-conjunction-word").expect("built-in id must parse"),
            dunhao_conjunction_word as GuardFn,
        ),
        (
            GuardId::parse("period-cn-context").expect("built-in id must parse"),
            period_cn_context as GuardFn,
        ),
    ];
    entries.extend(super::text_guards::entries());
    entries.extend(super::prose_guards::entries());
    entries.extend(super::custom_guards::entries());
    entries.extend(super::container_gates::entries());
    GuardRegistry::try_new(entries)
}

#[cfg(test)]
mod tests {
    use super::super::guard_test_kit::judge;
    use super::*;

    #[test]
    fn builtin_registry_resolves_every_named_guard() {
        let registry = builtin().unwrap_or_else(|error| panic!("built-in registry: {error}"));
        for name in [
            "amount-scale-gate",
            "latin-stray-gate",
            "paren-dup-gate",
            "paren-strip-gate",
            "term-annotate-gate",
            "approx-amb-gate",
            "approx-suffix-gate",
            "article-subtitle-gate",
            "bare-sentence-gate",
            "bracket-space-side",
            "cn-en-dash-boundary",
            "cn-punct-space-side",
            "dash-length",
            "dash-year-pair",
            "dunhao-conjunction-word",
            "ellipsis-lone-gate",
            "en-book-title-gate",
            "en-question-gate",
            "foreign-name-period-gate",
            "geo-range-suffix",
            "hanzi-name-dot-gate",
            "mixed-run-context",
            "month-day-name-gate",
            "parallel-comma-gate",
            "paren-dup-gate",
            "paren-strip-gate",
            "period-cn-context",
            "prefix-case-gate",
            "bare-sentence-gate",
            "quoted-word-gate",
            "en-question-gate",
            "range-symbol-mix-gate",
            "sentence-start-capital-gate",
            "shell-colon-gate",
            "shell-period-gate",
            "statement-question-gate",
            "subtitle-dash-gate",
            "time-dot-context",
            "time-form-gate",
            "unit-a-gate",
            "unit-symbol-tail-gate",
        ] {
            let id = GuardId::parse(name).unwrap_or_else(|error| panic!("fixture: {error}"));
            assert!(registry.resolve(&id).is_some(), "{name} must be registered");
        }
    }

    #[test]
    fn approx_amb_gate_reads_the_branch_by_the_span_shape() {
        let guard = crate::r#match::text_guards::approx_amb_gate as GuardFn;
        assert!(
            judge("会议分三、四个阶段。", 3, 6, guard),
            "classifier after the three-char span passes"
        );
        assert!(
            !judge("会议分三、四。", 3, 6, guard),
            "no classifier after the three-char span vetoes"
        );
        assert!(
            judge("工期三、四天就到。", 2, 6, guard),
            "an ordinary ambiguity bit passes"
        );
        assert!(
            !judge("分三、四产业模块。", 1, 5, guard),
            "the banned compound after the ambiguity bit vetoes"
        );
        assert!(
            !judge("三、四五个参加。", 2, 7, guard),
            "wrong shape vetoes"
        );
    }

    #[test]
    fn foreign_name_period_gate_vetoes_the_virtual_word_pivot() {
        let guard = crate::r#match::text_guards::foreign_name_period_gate as GuardFn;
        assert!(
            judge("诺姆.乔姆斯基发表了演讲。", 0, 7, guard),
            "a name-like dot passes"
        );
        assert!(
            !judge("他离开了.然后再没回来。", 0, 9, guard),
            "a pivot preceded by the stop word vetoes"
        );
    }

    #[test]
    fn time_form_gate_vetoes_the_clock_shape_only() {
        let guard = crate::r#match::text_guards::time_form_gate as GuardFn;
        assert!(!judge("会议15:30开始。", 2, 7, guard), "clock shape vetoes");
        assert!(
            !judge("会议9:30开始。", 2, 6, guard),
            "one-digit hour vetoes"
        );
        assert!(judge("比分为3:2。", 3, 6, guard), "a score ratio passes");
        assert!(
            judge(" workforce 25:30 秒", 11, 16, guard),
            "out-of-range hour passes"
        );
    }

    #[test]
    fn foreign_name_period_gate_vetoes_the_aux_after_the_dot() {
        let guard = crate::r#match::text_guards::foreign_name_period_gate as GuardFn;
        assert!(
            !judge("马克.了恩格斯合了《宣言》。", 0, 7, guard),
            "an aux right after the dot vetoes"
        );
        assert!(
            judge("马克思.恩格斯合写了《宣言》。", 0, 8, guard),
            "a plain name dot passes"
        );
        assert!(
            !judge("他离开了.然后再没回来。", 0, 9, guard),
            "an aux before the dot vetoes"
        );
    }

    #[test]
    fn geo_range_suffix_scans_every_position_of_the_far_side() {
        let guard = crate::r#match::text_guards::geo_range_suffix as GuardFn;
        assert!(
            !judge("吐鲁番-哈盆地的风力资源丰富。", 0, 7, guard),
            "a terrain suffix inside the far side vetoes"
        );
        assert!(
            judge("杭州-厦门的航班开通了。", 0, 5, guard),
            "a plain city pair passes"
        );
        assert!(
            !judge("航线是杭州-厦门盆地一线。", 4, 9, guard),
            "a terrain suffix right after the span vetoes"
        );
    }

    #[test]
    fn mixed_run_context_vetoes_the_run_shapes_both_sides() {
        let guard = crate::r#match::text_guards::mixed_run_context as GuardFn;
        assert!(
            !judge("怎么办：？、你先说。", 4, 5, guard),
            "a dunhao behind a punct-plus-exclamation run vetoes"
        );
        assert!(
            judge("会议推迟了，。他说不定就成。", 5, 6, guard),
            "a comma before a stray period passes"
        );
        assert!(
            judge("会议如下：。现在开始。", 4, 5, guard),
            "a colon before a stray period passes"
        );
        assert!(
            judge("真灵！。怎么这么慢。", 3, 4, guard),
            "a period after an exclamation run passes"
        );
    }

    #[test]
    fn unit_a_gate_vetoes_grade_shapes_after_the_bare_letter() {
        let guard = crate::r#match::text_guards::unit_a_gate as GuardFn;
        assert!(judge("版号4A、合格。", 2, 4, guard), "a plain A passes");
        assert!(
            !judge("晋升5A级景区。", 2, 4, guard),
            "a grade suffix right after A vetoes"
        );
        assert!(
            !judge("对标4A、5A级两家标杆。", 2, 4, guard),
            "the enumeration-then-grade shape vetoes"
        );
        assert!(judge("电流3A输入。", 2, 4, guard), "an A before han passes");
        assert!(
            judge("对标4A、A级两家标杆。", 2, 4, guard),
            "a slash enumeration without digits before A passes"
        );
    }

    #[test]
    fn month_day_name_gate_vetoes_the_live_word_names() {
        let guard = crate::r#match::text_guards::month_day_name_gate as GuardFn;
        assert!(
            !judge("工时按12.5工日折算。", 4, 8, guard),
            "a workday name vetoes"
        );
        assert!(
            !judge("他的12.5生日过得开心。", 4, 8, guard),
            "a birthday name vetoes"
        );
        assert!(
            judge("每年3.8妇女节都有活动。", 2, 6, guard),
            "a festival name passes"
        );
        assert!(
            judge("工期12天。", 0, 2, guard),
            "a non-digit structure passes"
        );
    }

    #[test]
    fn approx_suffix_gate_requires_a_classifier_on_the_short_span() {
        let guard = crate::r#match::text_guards::approx_suffix_gate as GuardFn;
        assert!(
            judge("获奖专利20多余项。", 4, 8, guard),
            "quantifier right after the pair passes"
        );
        assert!(
            !judge("剩余20多余。", 2, 6, guard),
            "no quantifier after the pair vetoes"
        );
        assert!(
            judge("方案2多余，予以删除。", 2, 11, guard),
            "the ambiguity-bit span passes"
        );
    }

    #[test]
    fn range_symbol_mix_gate_requires_two_distinct_separators() {
        let guard = crate::r#match::text_guards::range_symbol_mix_gate as GuardFn;
        assert!(judge("工期3-5~8个月。", 2, 8, guard), "mixed pair passes");
        assert!(!judge("工期3-5-8个月。", 2, 8, guard), "same pair vetoes");
        assert!(
            judge("工期3~5—8个月。", 2, 8, guard),
            "wavy to em dash passes"
        );
        assert!(!judge("工期3~5个月。", 2, 6, guard), "one separator vetoes");
    }

    #[test]
    fn period_guard_passes_sentence_end_and_vetoes_decimals_and_lists() {
        let guard = period_cn_context as GuardFn;
        assert!(
            judge("会议到此结束.", 6, 7, guard),
            "sentence-end dot passes"
        );
        assert!(!judge("一.第一项", 1, 2, guard), "ordinal list dot vetoes");
        assert!(
            judge("他离开了.然后就没有回来。", 4, 5, guard),
            "aux before passes"
        );
        assert!(
            judge("甲乙.cd", 2, 3, guard),
            "non-han right side passes; digits are the edge predicates' territory"
        );
        assert!(
            !judge("马克思.恩格斯合写了《宣言》。", 3, 4, guard),
            "han pair both sides vetoes"
        );
    }

    #[test]
    fn conjunction_guard_vetoes_compounds_and_escapes_the_patched_form() {
        let guard = dunhao_conjunction_word as GuardFn;
        assert!(!judge("尊重、和睦", 2, 4, guard), "和睦 vetoes");
        assert!(!judge("发现、及时", 2, 4, guard), "及时 vetoes");
        assert!(
            judge("防控和、及时", 2, 5, guard),
            "connective escape passes"
        );
        assert!(judge("香蕉、和梨", 2, 4, guard), "plain conjunction passes");
        assert!(
            !judge("读/写、和/或", 3, 5, guard),
            "a conjunction before a slash separator vetoes"
        );
        assert!(
            !judge("开/关、或/待机", 3, 5, guard),
            "或 before a slash separator vetoes"
        );
        assert!(
            !judge("商户谐龄、和诗条例公布。", 4, 6, guard),
            "the full compound table (和诗) vetoes"
        );
    }

    #[test]
    fn dash_length_guard_mirrors_the_original_verdicts() {
        let guard = dash_length_guard as GuardFn;
        assert!(
            judge("这一切都怪他—不过，也怪我。", 6, 7, guard),
            "true dash passes"
        );
        assert!(
            judge("他有一个愿望—走遍全国。", 6, 7, guard),
            "pronoun prefix passes"
        );
        assert!(
            !judge("样本长10—20米。", 4, 5, guard),
            "numeric range vetoes"
        );
        assert!(!judge("航线是北京—上海。", 5, 6, guard), "geo pair vetoes");
        assert!(
            !judge("航线是哈尔滨—大连。", 7, 8, guard),
            "aux-prefixed city run vetoes"
        );
        assert!(
            !judge("哈尔滨—大连航线开通了以后票价降了三成。", 3, 4, guard),
            "bare city pair without the prefix qualification vetoes"
        );
        assert!(
            !judge("开通了哈尔滨—大连航线。", 3, 4, guard),
            "aux + han run before vetoes"
        );
        assert!(
            !judge("评估—反馈—优化", 2, 3, guard),
            "chain without qualification vetoes"
        );
        assert!(
            !judge("商鞅（前390年—前338年）时期变法。", 9, 10, guard),
            "year adjacency vetoes"
        );
        assert!(
            judge("他的回答只有—headhunter。", 6, 7, guard),
            "han-to-latin single side passes; only lettered both sides veto"
        );
        assert!(
            !judge("代号 network—gateway 沿用。", 8, 9, guard),
            "lettered both sides veto"
        );
    }

    #[test]
    fn year_pair_guard_vetoes_the_four_digit_form_only() {
        let guard = dash_year_pair_guard as GuardFn;
        assert!(
            !judge("项目周期为2010——2020年。", 9, 11, guard),
            "year pair vetoes"
        );
        assert!(judge("见第400——429页。", 6, 8, guard), "page range passes");
    }

    #[test]
    fn cn_en_boundary_guard_vetoes_aux_windows_and_passes_plain_borders() {
        let guard = cn_en_dash_boundary_guard as GuardFn;
        assert!(
            !judge("有人叫他 nuisance—讨厌鬼呀。", 13, 14, guard),
            "aux window after the border vetoes"
        );
        assert!(
            !judge("讨厌的—nuisance 这个说法。", 3, 4, guard),
            "aux run before the border vetoes"
        );
        assert!(
            judge("版本迭代—refactor 的做法反复出现。", 4, 5, guard),
            "plain han-to-latin border passes"
        );
        assert!(
            !judge("架构调整——重构——再迭代。", 4, 5, guard),
            "a dash inside a pair or between han runs stays silent"
        );
        assert!(
            !judge("范围是10—20米。", 4, 5, guard),
            "a numeric range dash stays silent"
        );
    }
}
