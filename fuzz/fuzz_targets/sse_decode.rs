//! 流式事件（SSE）解码器的模糊测试目标：任意字节流覆盖率制导入口，不变的
//! 有界性与不崩溃判据的覆盖率制导形态——任意输入不崩溃、失败即终结、诊断
//! 有界。解码器住库内私有实现，目标以路径属性并入生产源文件（与基准、测试
//! 桩同源机制），线上跑的与本目标喂的是同一份源码；最小化后的崩溃沉淀为常
//! 规单元测试，语料与配方随仓维护。

#![no_main]

#[allow(dead_code)]
#[path = "../../crates/gloss-llm/src/openai/sse.rs"]
mod sse;

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut decoder = sse::SseDecoder::new();
    let mut items = decoder.push(data);
    items.extend(decoder.finish());
    let terminal = items
        .iter()
        .position(|item| matches!(item, sse::SseItem::Done { .. } | sse::SseItem::Failed(_)));
    if let Some(at) = terminal {
        assert_eq!(items.len() - 1, at, "a terminal item must be the last one");
    }
});
