//! 流式事件（SSE）解码器的模糊测试目标：任意字节流覆盖率制导入口，不变的
//! 不崩溃与终结语义判据的覆盖率制导形态——任意输入不崩溃、终结条目必为
//! 末项（诊断有界性归常规性质测试与单元测试，不在本目标断言）。解码器住
//! 库内私有实现，目标以路径属性并入生产源文件（与基准、测试桩同源机制），
//! 线上跑的与本目标喂的是同一份源码；最小化后的崩溃沉淀为常规单元测试，
//! 语料与配方随仓维护。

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
