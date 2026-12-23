//! 行内公式的统一码（Unicode）转写：排版公式（LaTeX）抽象语法树到单行数学
//! 文本的保守映射。
//!
//! 转写目标是“随正文排版的普通文本”——上标下标映射到统一码（Unicode）上下标
//! 字符，命名符号取符号表的字形，分式与根式降为线性记法。
//! 映射是保守的：任何无法保真转写的节点（矩阵、花括号上下限之外的重载结构、
//! 上下标里混入分式等）都让整段公式返回不可转写，由上层降级为行内码原文——
//! 宁可原文也不产出错误或残缺的记号。

use latex_rust::MathNode;

pub(crate) fn to_unicode(latex: &str) -> Option<String> {
    let ast = latex_rust::parse(latex).ok()?;
    render(&ast)
}

fn render(node: &MathNode) -> Option<String> {
    match node {
        MathNode::Atom(ch, _) => Some(ch.to_string()),
        MathNode::Text(text, _) => Some(text.clone()),
        MathNode::Row(items) => items
            .iter()
            .map(render)
            .collect::<Option<Vec<_>>>()
            .map(|parts| parts.concat()),
        MathNode::Symbol(name) => latex_rust::glyph_char(&format!("\\{name}")).map(String::from),
        MathNode::Operator(name, _) => {
            latex_rust::glyph_char(&format!("\\{name}")).map(String::from)
        }
        MathNode::Space(_) => Some(" ".to_owned()),
        MathNode::Color(_, inner) | MathNode::TextColor(_, inner) => render(inner),
        other => render_composed(other),
    }
}

fn render_composed(node: &MathNode) -> Option<String> {
    match node {
        MathNode::Fraction(num, den) => {
            let (num, den) = (render(num)?, render(den)?);
            Some(format!("({num})/({den})"))
        }
        MathNode::Radical(index, radicand) => radical(index.as_deref(), radicand),
        MathNode::Superscript(base, exponent) => {
            let (base, exponent) = (render(base)?, render(exponent)?);
            let exponent = superscript(&exponent)?;
            Some(format!("{base}{exponent}"))
        }
        MathNode::Subscript(base, subscript) => {
            let (base, subscript) = (render(base)?, render(subscript)?);
            let subscript = subscripted(&subscript)?;
            Some(format!("{base}{subscript}"))
        }
        MathNode::SubSup(base, sub, sup) => {
            let (base, sub, sup) = (render(base)?, render(sub)?, render(sup)?);
            Some(format!(
                "{base}{}{}",
                subscripted(&sub)?,
                superscript(&sup)?
            ))
        }
        MathNode::Delimited(left, body, right) => {
            let body = render(body)?;
            let (left, right) = (delim(left)?, delim(right)?);
            Some(format!("{left}{body}{right}"))
        }
        MathNode::SizedDelim(delimiter, _, _) => delim(delimiter),
        MathNode::Sum(lower, upper) => big_operator("∑", lower.as_deref(), upper.as_deref()), // i18n:allow 数学字形，非界面文案
        MathNode::Product(lower, upper) => big_operator("∏", lower.as_deref(), upper.as_deref()), // i18n:allow 数学字形，非界面文案
        MathNode::Limit(sub) => {
            let sub = sub.as_deref().and_then(render);
            match sub {
                Some(sub) => {
                    let sub = subscripted(&sub)?;
                    Some(format!("lim{sub}"))
                }
                None => Some("lim".to_owned()),
            }
        }
        MathNode::Integral(kind, lower, upper) => {
            let glyph = integral_glyph(kind);
            big_operator(glyph, lower.as_deref(), upper.as_deref())
        }
        _ => None,
    }
}

fn radical(index: Option<&MathNode>, radicand: &MathNode) -> Option<String> {
    let body = render(radicand)?;
    let body = if atomic(radicand) {
        body
    } else {
        format!("({body})")
    };
    let radical = format!("√{body}"); // i18n:allow 数学字形，非界面文案
    match index {
        Some(index) => {
            let index = render(index)?;
            superscript(&index).map(|index| format!("{index}{radical}"))
        }
        None => Some(radical),
    }
}

fn big_operator(glyph: &str, lower: Option<&MathNode>, upper: Option<&MathNode>) -> Option<String> {
    let mut out = glyph.to_owned();
    if let Some(lower) = lower {
        let lower = render(lower)?;
        out.push_str(&subscripted(&lower)?);
    }
    if let Some(upper) = upper {
        let upper = render(upper)?;
        out.push_str(&superscript(&upper)?);
    }
    Some(out)
}

fn delim(delimiter: &latex_rust::Delimiter) -> Option<String> {
    match delimiter {
        latex_rust::Delimiter::Empty => Some(String::new()),
        latex_rust::Delimiter::Char(ch) => Some(ch.to_string()),
        latex_rust::Delimiter::Named(name) => {
            latex_rust::glyph_char(&format!("\\{name}")).map(String::from)
        }
    }
}

fn integral_glyph(kind: &latex_rust::IntegralKind) -> &'static str {
    match kind {
        latex_rust::IntegralKind::Int => "∫", // i18n:allow 数学字形，非界面文案
        latex_rust::IntegralKind::Iint => "∬", // i18n:allow 数学字形，非界面文案
        latex_rust::IntegralKind::Iiint => "∭", // i18n:allow 数学字形，非界面文案
        latex_rust::IntegralKind::Oint => "∮", // i18n:allow 数学字形，非界面文案
        latex_rust::IntegralKind::Oiint => "∯", // i18n:allow 数学字形，非界面文案
    }
}

fn atomic(node: &MathNode) -> bool {
    match node {
        MathNode::Atom(..) | MathNode::Symbol(_) | MathNode::Text(..) => true,
        MathNode::Row(items) => items.len() == 1 && items.first().is_some_and(atomic),
        MathNode::Delimited(..) => true,
        _ => false,
    }
}

const SUPERSCRIPT_FROM: &str = "0123456789+-\u{2212}=()abcdefghijklmnopqrstuvwxyz";
const SUPERSCRIPT_TO: &str = "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁻⁼⁽⁾ᵃᵇᶜᵈᵉᶠᵍʰⁱʲᵏˡᵐⁿᵒᵖʳˢᵗᵘᵛʷˣʸᶻ"; // i18n:allow 上标字形表，非界面文案

const SUBSCRIPT_FROM: &str = "0123456789+-\u{2212}=()aehijklmnoprstuvx";
const SUBSCRIPT_TO: &str = "₀₁₂₃₄₅₆₇₈₉₊₋₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓ"; // i18n:allow 下标字形表，非界面文案

fn script_map(text: &str, from: &str, to: &str) -> Option<String> {
    text.chars()
        .map(|ch| {
            from.chars()
                .zip(to.chars())
                .find(|(source, _)| *source == ch)
                .map(|(_, target)| target.to_string())
        })
        .collect::<Option<Vec<_>>>()
        .map(|parts| parts.concat())
}

fn superscript(text: &str) -> Option<String> {
    script_map(text, SUPERSCRIPT_FROM, SUPERSCRIPT_TO)
}

fn subscripted(text: &str) -> Option<String> {
    script_map(text, SUBSCRIPT_FROM, SUBSCRIPT_TO)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transcribe(latex: &str) -> Option<String> {
        to_unicode(latex)
    }

    #[test]
    fn atoms_and_symbols_transcribe() {
        assert_eq!(transcribe("E=mc^2").as_deref(), Some("E=mc²"));
        assert_eq!(transcribe("\\alpha \\le \\beta").as_deref(), Some("α≤β"));
        assert_eq!(transcribe("x \\times y").as_deref(), Some("x×y"));
    }

    #[test]
    fn greek_and_operators_resolve_from_the_symbol_table() {
        assert_eq!(transcribe("\\sum").as_deref(), Some("∑"));
        assert_eq!(transcribe("\\sqrt{x}").as_deref(), Some("√x"));
        assert_eq!(transcribe("\\sqrt{x+1}").as_deref(), Some("√(x+1)"));
        assert_eq!(transcribe("\\frac{1}{2}").as_deref(), Some("(1)/(2)"));
    }

    #[test]
    fn big_operators_take_scripts_when_mappable() {
        assert_eq!(
            transcribe("\\sum_{i=0}^{n} a_i").as_deref(),
            Some("∑ᵢ₌₀ⁿaᵢ")
        );
        assert_eq!(
            transcribe("\\int_0^1 f(x) \\, dx").as_deref(),
            Some("∫₀¹f(x) dx")
        );
    }

    #[test]
    fn big_operators_resolve_from_the_symbol_table() {
        assert_eq!(
            transcribe("\\bigcup_{i=1}^{n} A_i").as_deref(),
            Some("⋃ᵢ₌₁ⁿAᵢ")
        );
        assert_eq!(transcribe("\\bigcap S").as_deref(), Some("⋂S"));
    }

    #[test]
    fn delimiters_pass_through_the_body() {
        assert_eq!(transcribe("\\left(x+y\\right)").as_deref(), Some("(x+y)"));
    }

    #[test]
    fn complex_exponents_make_the_whole_formula_untranscribable() {
        assert!(transcribe("x^{\\frac{1}{2}}").is_none());
    }

    #[test]
    fn matrices_and_environments_are_not_inline_transcribable() {
        assert!(transcribe("\\begin{matrix}1&2\\\\3&4\\end{matrix}").is_none());
    }

    #[test]
    fn malformed_latex_is_rejected() {
        assert!(transcribe("\\frac{1}{").is_none());
    }

    #[test]
    fn subscripts_map_when_the_table_covers_them() {
        assert_eq!(transcribe("a_{n+1}").as_deref(), Some("aₙ₊₁"));
        assert!(transcribe("x_{w}").is_none(), "下标表没有 w，必须整段放弃");
    }
}
