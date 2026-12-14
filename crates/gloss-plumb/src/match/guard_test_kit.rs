//! 守卫测试的共用夹具：字符窗助手与守卫判定助手（仅供各守卫文件的测试
//! 模块引用，不进生产面）。

#[cfg(test)]
use crate::core::span::Span;
#[cfg(test)]
use crate::r#match::named::{GuardFn, GuardInput};
#[cfg(test)]
use crate::scan::class::Sheets;

#[cfg(test)]
pub(crate) fn span(start: usize, end: usize) -> Span {
    Span::new(start, end).unwrap_or_else(|error| panic!("fixture span: {error}"))
}

#[cfg(test)]
pub(crate) fn judge(raw: &str, start: usize, end: usize, guard: GuardFn) -> bool {
    let chars: Vec<char> = raw.chars().collect();
    let sheets = Sheets::minimal();
    guard(&GuardInput {
        chars: &chars,
        span: span(start, end),
        sheets: &sheets,
    })
}
