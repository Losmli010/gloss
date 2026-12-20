//! 容器判定守卫：括注与引语两类容器之上的自有规范判据——容器混语（容器里
//! 目标语言文字段与外文段并见）、汉字容器豁免（容器里的汉字原文不判残
//! 留，豁免形态沿现行判定器的容器模型，设计 5.9：英文正文里合法的汉字只在
//! 引语容器与括注容器两处）与引语繁体让开（装汉字的引语里繁体字形是体例
//! 正确，繁体字形一条让开，内容其余判定照常，设计 5.11）。文字段机器按汉
//! 字与非汉字两类归类，判据沿生产判定器的文字段检查，两字符阈值同口径。
//! 容器跨度复用结构层配对栈的既定判据（方向、交替、英文邻接关）——豁免用
//! 途下英文邻接关断开，紧贴字母的引语照常成对。一个名字对一个纯函数，有
//! 名字、有单元测试；守卫收候选前后的字符、跨度与事实表，返回放行与否，
//! 不做输入输出、不读时钟、不取随机数、不写日志。

use super::named::{GuardFn, GuardId};
use crate::core::span::Span;
use crate::scan::pairing::{self, Family};

fn is_han(ch: char) -> bool {
    let code = ch as u32;
    (0x3400..=0x4DBF).contains(&code)
        || (0x4E00..=0x9FFF).contains(&code)
        || (0xF900..=0xFAFF).contains(&code)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScriptClass {
    Han,
    Other,
}

pub(crate) fn body_script_runs(body: &[char]) -> Vec<(ScriptClass, usize)> {
    let class_of = |ch: char| {
        if is_han(ch) {
            ScriptClass::Han
        } else {
            ScriptClass::Other
        }
    };
    let mut runs = Vec::new();
    let mut index = 0usize;
    while index < body.len() {
        let Some(&ch) = body.get(index) else {
            break;
        };
        if !ch.is_alphabetic() {
            index += 1;
            continue;
        }
        let class = class_of(ch);
        let head = index;
        while index < body.len()
            && body
                .get(index)
                .copied()
                .is_some_and(|ch| ch.is_alphabetic() && class_of(ch) == class)
        {
            index += 1;
        }
        runs.push((class, index - head));
    }
    runs
}

pub(crate) fn body_of(chars: &[char], span: (usize, usize)) -> &[char] {
    chars.get(span.0 + 1..span.1 - 1).unwrap_or(&[])
}

pub fn container_mixing_gate(input: &super::named::GuardInput<'_>) -> bool {
    let (start, end) = (input.span.start(), input.span.end());
    if end - start < 2 {
        return false;
    }
    let mut has_target = false;
    let mut has_foreign = false;
    for (class, length) in body_script_runs(body_of(input.chars, (start, end))) {
        if length < 2 {
            continue;
        }
        if class == ScriptClass::Han {
            has_target = true;
        } else {
            has_foreign = true;
        }
    }
    has_target && has_foreign
}

pub fn han_outside_container_gate(input: &super::named::GuardInput<'_>) -> bool {
    let (start, end) = (input.span.start(), input.span.end());
    if end <= start {
        return false;
    }
    let hit = match Span::new(start, end) {
        Ok(hit) => hit,
        Err(_) => return false,
    };
    let chars = input.chars;
    let curly = Family::double_quotes(input.sheets.curly());
    let straight = Family {
        open: None,
        close: None,
        neutral: vec!['"'],
    };
    let full = Family::bracket('（', '）'); // langspec:allow 全角括号对的守卫机制常量
    let half = Family::bracket('(', ')');
    for family in [&curly, &straight, &full, &half] {
        let convention = pairing::Convention {
            family,
            skip_english: false,
            skip: &[],
            sheets: input.sheets,
        };
        if let Ok(resolved) = pairing::resolve(chars, &convention)
            && resolved.pairs().iter().any(|pair| pair.contains_span(&hit))
        {
            return false;
        }
    }
    true
}

pub fn han_quote_yield_gate(input: &super::named::GuardInput<'_>) -> bool {
    let (start, end) = (input.span.start(), input.span.end());
    if end <= start {
        return false;
    }
    let hit = match Span::new(start, end) {
        Ok(hit) => hit,
        Err(_) => return false,
    };
    let chars = input.chars;
    let curly = Family::double_quotes(input.sheets.curly());
    let straight = Family {
        open: None,
        close: None,
        neutral: vec!['"'],
    };
    for family in [&curly, &straight] {
        let convention = pairing::Convention {
            family,
            skip_english: false,
            skip: &[],
            sheets: input.sheets,
        };
        let Ok(resolved) = pairing::resolve(chars, &convention) else {
            continue;
        };
        for pair in resolved.pairs() {
            if pair.contains_span(&hit) {
                let body = body_of(chars, (pair.start(), pair.end()));
                if body.iter().copied().any(is_han) {
                    return false;
                }
            }
        }
    }
    true
}

#[allow(
    clippy::expect_used,
    reason = "名册条目的守卫号是本文件常量字面量，解析不可能失败"
)]
pub fn entries() -> Vec<(GuardId, GuardFn)> {
    vec![
        (
            GuardId::parse("container-mixing-gate").expect("built-in id must parse"),
            container_mixing_gate as GuardFn,
        ),
        (
            GuardId::parse("han-outside-container-gate").expect("built-in id must parse"),
            han_outside_container_gate as GuardFn,
        ),
        (
            GuardId::parse("han-quote-yield-gate").expect("built-in id must parse"),
            han_quote_yield_gate as GuardFn,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::super::guard_test_kit::judge;
    use super::*;

    #[test]
    fn container_mixing_gate_flags_mixed_bodies_and_passes_pure_ones() {
        assert!(judge(
            "（Neural 一种模拟模型）用途广泛。",
            0,
            15,
            container_mixing_gate
        ));
        assert!(!judge(
            "本系统采用变换器（transformer）架构。",
            8,
            21,
            container_mixing_gate
        ));
        assert!(!judge(
            "变换器（一种模拟模型）用途广泛。",
            3,
            11,
            container_mixing_gate
        ));
        assert!(
            !judge("网络（N 神经）结构稳定。", 2, 8, container_mixing_gate),
            "single-character runs stay below the two-char threshold"
        );
    }

    #[test]
    fn container_mixing_gate_reads_the_registered_han_face() {
        assert!(
            judge("（㐀㐁 foreign）形", 0, 12, container_mixing_gate),
            "extension block glyphs count as han for the mixing gate"
        );
    }

    #[test]
    fn han_outside_container_gate_exempts_han_inside_each_container_shape() {
        assert!(
            !judge("他说“再见再见”之后走了。", 3, 7, han_outside_container_gate),
            "han inside a curly quote pair is exempt"
        );
        assert!(
            !judge(
                "the Dao（道德） way home.",
                8,
                10,
                han_outside_container_gate
            ),
            "han inside a fullwidth paren pair is exempt"
        );
        assert!(
            !judge(
                "the Dao (道德) way home.",
                8,
                10,
                han_outside_container_gate
            ),
            "han inside a halfwidth paren pair is exempt"
        );
        assert!(
            !judge("say \"再见\" now, ok.", 5, 7, han_outside_container_gate),
            "han inside a straight quote pair is exempt"
        );
        assert!(
            judge(
                "the result is 结果 correct.",
                13,
                15,
                han_outside_container_gate
            ),
            "han outside every container is reported"
        );
    }

    #[test]
    fn han_outside_container_gate_keeps_unpaired_and_partial_shapes_judged() {
        assert!(
            judge(
                "他说“再见再见 further on.",
                3,
                7,
                han_outside_container_gate
            ),
            "an unclosed quote exempts nothing"
        );
        assert!(
            judge(
                "the （结果 stays unclosed, ok.",
                5,
                7,
                han_outside_container_gate
            ),
            "an unclosed paren exempts nothing"
        );
    }

    #[test]
    fn han_quote_yield_gate_yields_only_inside_han_quote_bodies() {
        assert!(
            !judge("疏证引“這是古籍原文”为据。", 4, 5, han_quote_yield_gate),
            "a traditional glyph inside a han quote yields"
        );
        assert!(
            !judge("他引了“楚辞”一句。", 4, 5, han_quote_yield_gate),
            "any glyph inside a han quote yields, not only traditional ones"
        );
        assert!(
            !judge("直引号引“古籍原文”同理。", 6, 7, han_quote_yield_gate),
            "a straight quote pair with han body yields too"
        );
        assert!(
            judge("這是繁體字。", 0, 1, han_quote_yield_gate),
            "a traditional glyph outside quotes stays judged"
        );
        assert!(
            judge("引语“serendipity”不装汉字。", 3, 4, han_quote_yield_gate),
            "a quote without han body never yields"
        );
        assert!(
            judge("他说“再见再见 further on.", 3, 4, han_quote_yield_gate),
            "an unclosed quote exempts nothing"
        );
    }
}
