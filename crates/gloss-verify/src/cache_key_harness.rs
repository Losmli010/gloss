//! 缓存键派生（cache_key）的选择性证明：被证对象就是生产函数本体。缓存命中
//! 正确性的根基是键的确定性——同一输入与选项在同一进程内必得同键，键派生对
//! 任意有界输入全函数（不 panic）；恒定缺省选项下序列化（serde）成功，调试
//! 格式兜底分支在该具体选项值下不可达，摘要路径不漂移到非序列化形态。选项
//! 与模型标识取常量：摘要与调试格式对串内容按字节处理，确定性不依赖具体串
//! 值，域界与理由见本文件对应的记录与书面结论（kani_selective_proofs）。

use std::sync::Arc;

use gloss_app::runtime::cache::cache_key;
use gloss_core::task::{TaskInput, TaskOptions};

const TEXT_BYTES: usize = 1;
const PNG_BYTES: usize = 1;

#[kani::proof]
#[kani::unwind(20)]
fn cache_key_is_total_and_agrees_for_identical_inputs() {
    let text_bytes: [u8; TEXT_BYTES] = kani::any();
    let text = std::str::from_utf8(&text_bytes);
    kani::assume(text.is_ok());
    let png: [u8; PNG_BYTES] = kani::any();
    let is_image = kani::any::<bool>();
    let input = if is_image {
        TaskInput::Image {
            png: Arc::from(png),
        }
    } else {
        TaskInput::Text {
            text: text.unwrap_or("").to_owned(),
        }
    };

    let model = "m";
    let options = TaskOptions {
        target_lang: None,
        model: Arc::from(model),
        prompt_locale: None,
    };

    kani::assert(
        serde_json::to_vec(&options).is_ok(),
        "options serialization succeeds for the constant defaults, so the debug fallback is unreachable in this domain",
    );

    let first = cache_key(&input, &options);
    let second = cache_key(&input, &options);
    kani::assert(
        first == second,
        "identical input and options must derive the same key",
    );
}
