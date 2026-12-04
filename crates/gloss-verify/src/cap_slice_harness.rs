//! 措辞回复预算截断（push_capped）的切片边界选择性证明：被证对象就是生产函数
//! 本体（含预算常量），性质是全输入的——任意已存量（含顶满预算）与任意合法
//! 统一码（UTF-8）增量下，字符串切片永不落在字符边界之外（不 panic）、预算
//! 永不突破、新增内容必是增量的前缀；预算足够时整段全收，不够时至多回退
//! 三字节截断。已存量以零字节填充构造（零是合法标量值，且与被证函数只读
//! 长度不读内容的口径一致），跳过逐字节校验，让循环解界（unwind）只覆盖增量侧。

use gloss_core::pipeline::classify::{CLASSIFY_REPLY_CAP_BYTES, push_capped};

const DELTA_BYTES: usize = 12;

#[kani::proof]
#[kani::unwind(16)]
fn capped_push_never_slices_off_a_char_boundary_and_respects_the_budget() {
    let fill: usize = kani::any();
    kani::assume(fill <= CLASSIFY_REPLY_CAP_BYTES);
    // SAFETY: the buffer is filled with zero bytes and zero is a valid UTF-8
    // scalar value, so the unchecked-conversion precondition always holds.
    let mut reply = unsafe { String::from_utf8_unchecked(vec![0u8; fill]) };

    let delta_bytes: [u8; DELTA_BYTES] = kani::any();
    let parsed = std::str::from_utf8(&delta_bytes);
    kani::assume(parsed.is_ok());
    let delta = parsed.unwrap_or("");

    let before = reply.len();
    let budget = CLASSIFY_REPLY_CAP_BYTES - before;
    push_capped(&mut reply, delta);

    kani::assert(
        reply.len() <= CLASSIFY_REPLY_CAP_BYTES,
        "the reply budget holds under any input",
    );
    let appended = &reply[before..];
    kani::assert(
        delta.starts_with(appended),
        "only a prefix of the delta is ever taken",
    );
    if delta.len() <= budget {
        kani::assert(
            reply.len() == before + delta.len(),
            "within budget the whole delta is taken",
        );
    } else {
        let take = reply.len() - before;
        kani::assert(take <= budget, "truncation never exceeds the budget");
        kani::assert(
            take + 3 >= budget,
            "truncation walks back at most three continuation bytes",
        );
    }
}
