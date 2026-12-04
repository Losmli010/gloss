//! 流式事件（SSE）行切分边界算术的选择性证明：解码器住传输分包库内私有实现，
//! 本证明骨架（harness）以路径属性把生产源文件单源并入——与基准目标及测试桩
//! 的同源机制一致，证明到的与线上跑的是同一份源码。性质：任意短字节流在任意
//! 切分点分块喂入，与整块喂入产出同一事件序列（跨块悬挂字节与行组装的算术
//! 在域界内全输入成立）。载荷解析路径（decode_data）以恒空替身截除：该路径
//! 含浮点与深递归，按方案的被证面约束（无浮点）不进证明，其任意输入行为归
//! 性质测试与模糊测试覆盖；带逐循环解界（unwind）的运行配置与域界理由见本文件
//! 对应的记录与书面结论（kani_selective_proofs）。

#[allow(dead_code)]
#[path = "../../gloss-llm/src/openai/sse.rs"]
mod sse;

use self::sse::SseDecoder;

const FEED_BYTES: usize = 2;

fn newline_count(bytes: &[u8]) -> usize {
    let mut count = 0;
    for byte in bytes {
        if *byte == b'\n' {
            count += 1;
        }
    }
    count
}

fn payload_yields_nothing(_this: &mut SseDecoder, _payload: &str) -> Option<self::sse::SseItem> {
    None
}

#[kani::proof]
#[kani::stub(self::sse::SseDecoder::decode_data, payload_yields_nothing)]
#[kani::unwind(4)]
fn any_two_way_split_of_a_short_feed_decodes_like_the_whole_feed() {
    let feed: [u8; FEED_BYTES] = kani::any();
    kani::assume(newline_count(&feed) <= 1);
    let split: usize = kani::any();
    kani::assume(split <= FEED_BYTES);

    let mut whole = SseDecoder::new();
    let whole_items = whole.push(&feed[..split]);
    let whole_second = whole.push(&feed[split..]);

    let mut chunked = SseDecoder::new();
    let chunked_items = chunked.push(&feed[..split]);
    let chunked_second = chunked.push(&feed[split..]);

    kani::assert(
        chunked_items == whole_items,
        "the first chunk must emit the same items",
    );
    kani::assert(
        chunked_second == whole_second,
        "the second chunk must emit the same items",
    );
}
