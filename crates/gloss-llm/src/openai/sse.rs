//! 流式事件（SSE）增量解码，服务端为开放接口（OpenAI）兼容的对话补全流式响应。
//!
//! 纯逻辑、不碰网络：喂字节、吐增量。因此单测可以把同一段响应按任意字节边界
//! 切开，钉住“跨块不丢不重、多字节字符不被切坏”这类只有分块才会暴露的问题。
//!
//! 只实现用得到的流式事件（SSE）子集，不做通用实现：
//! - 数据行一行一个事件；约定的完成哨兵行表示流结束；
//! - 注释与心跳行、事件名、编号等字段一律忽略；
//! - 正文增量字段是文本增量；只带角色信息的首块没有正文，
//!   不产出增量；
//! - 结束原因字段随块捕获，在完成哨兵上随完成事件
//!   交出（服务端没给完成哨兵就关流的，结束原因未知，不产出完成事件）；
//! - 服务端在流中报错时给错误对象，按错误码映射到领域错误。

use gloss_core::model::GlossError;

const MAX_DIAGNOSTIC_CHARS: usize = 200;

const MAX_LINE_BYTES: usize = 1 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SseItem {
    Delta(String),
    Done { finish_reason: Option<String> },
    Failed(GlossError),
}

#[derive(Debug, Default)]
pub(crate) struct SseDecoder {
    pending: Vec<u8>,
    done: bool,
    finish_reason: Option<String>,
}

impl SseDecoder {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn push(&mut self, bytes: &[u8]) -> Vec<SseItem> {
        if self.done {
            return Vec::new();
        }
        self.pending.extend_from_slice(bytes);
        let mut items = Vec::new();
        while let Some(pos) = self.pending.iter().position(|byte| *byte == b'\n') {
            let mut line: Vec<u8> = self.pending.drain(..=pos).collect();
            line.pop();
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            if let Some(item) = self.decode_line(&line) {
                let done = matches!(item, SseItem::Done { .. } | SseItem::Failed(_));
                items.push(item);
                if done {
                    break;
                }
            }
        }
        if !self.done && self.pending.len() > MAX_LINE_BYTES {
            self.pending.clear();
            self.done = true;
            items.push(SseItem::Failed(GlossError::EngineResponse(
                "sse line exceeds limit".into(),
            )));
        }
        items
    }

    pub(crate) fn finish(&mut self) -> Vec<SseItem> {
        let mut items = Vec::new();
        if !self.done && !self.pending.is_empty() {
            let tail = std::mem::take(&mut self.pending);
            if let Some(item @ SseItem::Delta(_)) = self.decode_line(&tail) {
                items.push(item);
            }
        }
        self.pending.clear();
        self.done = true;
        items
    }

    fn decode_line(&mut self, line: &[u8]) -> Option<SseItem> {
        let Ok(text) = std::str::from_utf8(line) else {
            self.done = true;
            return Some(SseItem::Failed(GlossError::EngineResponse(
                "non-utf8 line in stream".into(),
            )));
        };
        let trimmed = text.trim();
        if trimmed.is_empty() || trimmed.starts_with(':') {
            return None;
        }
        let payload = trimmed.strip_prefix("data:")?.trim();
        if payload.is_empty() {
            return None;
        }
        if payload == "[DONE]" {
            self.done = true;
            return Some(SseItem::Done {
                finish_reason: self.finish_reason.take(),
            });
        }
        self.decode_data(payload)
    }

    pub fn decode_data(&mut self, payload: &str) -> Option<SseItem> {
        let Ok(chunk) = serde_json::from_str::<StreamChunk>(payload) else {
            self.done = true;
            return Some(SseItem::Failed(GlossError::EngineResponse(format!(
                "unparsable stream chunk: {}",
                truncate(payload)
            ))));
        };
        if let Some(error) = chunk.error {
            self.done = true;
            return Some(SseItem::Failed(map_api_error(&error)));
        }
        let mut finish_reason = None;
        let delta = chunk
            .choices
            .into_iter()
            .enumerate()
            .find_map(|(index, choice)| {
                if index == 0 {
                    finish_reason = choice.finish_reason;
                }
                choice.delta.and_then(|delta| delta.content)
            })
            .filter(|content| !content.is_empty());
        if finish_reason.is_some() {
            self.finish_reason = finish_reason;
        }
        delta.map(SseItem::Delta)
    }
}

fn map_api_error(error: &ApiError) -> GlossError {
    let codes: Vec<&str> = [error.code.as_deref(), error.kind.as_deref()]
        .into_iter()
        .flatten()
        .filter(|code| !code.is_empty())
        .collect();
    const AUTH: [&str; 3] = [
        "invalid_api_key",
        "authentication_error",
        "permission_denied",
    ];
    const RATE_LIMITED: [&str; 2] = ["rate_limit_exceeded", "rate_limit_error"];
    if codes.iter().any(|code| AUTH.contains(code)) {
        return GlossError::EngineAuth;
    }
    if codes.iter().any(|code| RATE_LIMITED.contains(code)) {
        return GlossError::EngineRateLimited;
    }
    let message = error
        .message
        .as_deref()
        .map_or_else(|| "unspecified".to_owned(), truncate);
    match codes.first() {
        Some(code) => GlossError::EngineResponse(format!("{code}: {message}")),
        None => GlossError::EngineResponse(message),
    }
}

fn truncate(text: &str) -> String {
    if text.chars().count() <= MAX_DIAGNOSTIC_CHARS {
        return text.to_owned();
    }
    let head: String = text.chars().take(MAX_DIAGNOSTIC_CHARS).collect();
    format!("{head}…") // i18n:allow 诊断截断的省略号，非 locale 文案
}

#[derive(serde::Deserialize)]
struct StreamChunk {
    #[serde(default)]
    choices: Vec<StreamChoice>,
    #[serde(default)]
    error: Option<ApiError>,
}

#[derive(serde::Deserialize)]
struct StreamChoice {
    #[serde(default)]
    delta: Option<StreamDelta>,
    #[serde(default)]
    finish_reason: Option<String>,
}

#[derive(serde::Deserialize)]
struct StreamDelta {
    #[serde(default)]
    content: Option<String>,
}

#[derive(serde::Deserialize)]
struct ApiError {
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    code: Option<String>,
    #[serde(default, rename = "type")]
    kind: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_stream() -> &'static str {
        concat!(
            "data: {\"choices\":[{\"delta\":{\"role\":\"assistant\"},\"index\":0}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"光\"},\"index\":0}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"泽\"},\"index\":0}]}\n\n",
            "data: [DONE]\n\n",
        )
    }

    fn decode_data_line(payload: &str) -> Option<SseItem> {
        SseDecoder::new().decode_data(payload)
    }

    #[test]
    fn decodes_a_complete_stream() {
        let mut decoder = SseDecoder::new();
        let items = decoder.push(sample_stream().as_bytes());
        assert_eq!(
            items,
            vec![
                SseItem::Delta("光".into()),
                SseItem::Delta("泽".into()),
                SseItem::Done {
                    finish_reason: None
                },
            ]
        );
    }

    #[test]
    fn done_carries_the_server_finish_reason() {
        let stream = concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"好\"},\"finish_reason\":null}]}\n\n",
            "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n",
            "data: [DONE]\n\n",
        );
        let mut decoder = SseDecoder::new();
        assert_eq!(
            decoder.push(stream.as_bytes()),
            vec![
                SseItem::Delta("好".into()),
                SseItem::Done {
                    finish_reason: Some("stop".into())
                },
            ]
        );

        let truncated = concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"截\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"length\"}]}\n\n",
            "data: [DONE]\n\n",
        );
        let mut decoder = SseDecoder::new();
        assert_eq!(
            decoder.push(truncated.as_bytes()),
            vec![
                SseItem::Delta("截".into()),
                SseItem::Done {
                    finish_reason: Some("length".into())
                },
            ]
        );

        let mut decoder = SseDecoder::new();
        decoder.push("data: {\"choices\":[{\"delta\":{\"content\":\"无\"}}]}\n\n".as_bytes());
        assert_eq!(
            decoder.push(b"data: [DONE]\n\n"),
            vec![SseItem::Done {
                finish_reason: None
            }],
            "a stream that never declares a finish reason ends with None"
        );
    }

    #[test]
    fn decodes_identically_for_every_chunk_split() {
        let payload = sample_stream().as_bytes();
        let expected = vec![
            SseItem::Delta("光".into()),
            SseItem::Delta("泽".into()),
            SseItem::Done {
                finish_reason: None,
            },
        ];
        for chunk_size in 1..=payload.len() {
            let mut decoder = SseDecoder::new();
            let mut items = Vec::new();
            for chunk in payload.chunks(chunk_size) {
                items.extend(decoder.push(chunk));
            }
            assert_eq!(items, expected, "chunk_size = {chunk_size}");
        }
    }

    #[test]
    fn byte_by_byte_input_keeps_multibyte_characters_intact() {
        let mut decoder = SseDecoder::new();
        let mut items = Vec::new();
        for byte in sample_stream().as_bytes() {
            items.extend(decoder.push(std::slice::from_ref(byte)));
        }
        let text: String = items
            .iter()
            .filter_map(|item| match item {
                SseItem::Delta(delta) => Some(delta.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(text, "光泽");
    }

    #[test]
    fn ignores_crlf_heartbeats_and_other_fields() {
        let stream = concat!(
            ": keep-alive\r\n",
            "event: message\r\n",
            "id: 1\r\n",
            "data:{\"choices\":[{\"delta\":{\"content\":\"好\"}}]}\r\n",
            "\r\n",
            "data: [DONE]\r\n",
        );
        let mut decoder = SseDecoder::new();
        assert_eq!(
            decoder.push(stream.as_bytes()),
            vec![
                SseItem::Delta("好".into()),
                SseItem::Done {
                    finish_reason: None
                }
            ]
        );
    }

    #[test]
    fn maps_server_errors_by_code() {
        let rate_limited = decode_data_line(
            r#"{"error":{"message":"Rate limit reached","type":"rate_limit_exceeded"}}"#,
        );
        assert_eq!(
            rate_limited,
            Some(SseItem::Failed(GlossError::EngineRateLimited)),
            "rate limit must be retryable"
        );

        let auth =
            decode_data_line(r#"{"error":{"message":"Invalid key","code":"invalid_api_key"}}"#);
        assert_eq!(auth, Some(SseItem::Failed(GlossError::EngineAuth)));

        let other =
            decode_data_line(r#"{"error":{"message":"model not found","code":"model_not_found"}}"#);
        assert_eq!(
            other,
            Some(SseItem::Failed(GlossError::EngineResponse(
                "model_not_found: model not found".into()
            )))
        );
    }

    #[test]
    fn unparsable_payload_reports_bounded_diagnostic() {
        let Some(SseItem::Failed(error)) = decode_data_line("not json") else {
            panic!("expected failure");
        };
        assert!(
            matches!(error, GlossError::EngineResponse(_)),
            "got {error:?}"
        );

        let long_message = "x".repeat(MAX_DIAGNOSTIC_CHARS * 2);
        let Some(SseItem::Failed(error)) = decode_data_line(&format!(
            "{{\"error\":{{\"message\":\"{long_message}\",\"code\":\"other\"}}}}"
        )) else {
            panic!("expected failure");
        };
        let GlossError::EngineResponse(text) = error else {
            panic!("expected response error");
        };
        assert!(
            text.chars().count() <= MAX_DIAGNOSTIC_CHARS + 8,
            "diagnostic must be bounded, got {} chars",
            text.chars().count()
        );
    }

    #[test]
    fn ignores_a_data_line_without_payload() {
        let mut decoder = SseDecoder::new();
        assert_eq!(
            decoder.push(b"data:\n\ndata: [DONE]\n"),
            vec![SseItem::Done {
                finish_reason: None
            }]
        );
    }

    #[test]
    fn ignores_bytes_after_done() {
        let mut decoder = SseDecoder::new();
        assert_eq!(
            decoder.push(b"data: [DONE]\n"),
            vec![SseItem::Done {
                finish_reason: None
            }]
        );
        assert_eq!(
            decoder.push(b"data: {\"choices\":[{\"delta\":{\"content\":\"late\"}}]}\n"),
            Vec::new()
        );
    }

    #[test]
    fn done_is_the_last_item_even_with_trailing_lines() {
        let mut decoder = SseDecoder::new();
        let stream = concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"末\"}}]}\n\n",
            "data: [DONE]\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"迟\"}}]}\n\n",
        );
        assert_eq!(
            decoder.push(stream.as_bytes()),
            vec![
                SseItem::Delta("末".into()),
                SseItem::Done {
                    finish_reason: None
                },
            ],
            "the done sentinel is the final item of the stream"
        );
        assert_eq!(
            decoder.push(b"data: [DONE]\n"),
            Vec::new(),
            "bytes after the done sentinel yield nothing"
        );
        assert_eq!(
            decoder.finish(),
            Vec::new(),
            "finish after the done sentinel yields nothing"
        );
    }

    #[test]
    fn a_terminal_failure_leaves_no_items_after_it() {
        let mut decoder = SseDecoder::new();
        let flood = vec![b'a'; MAX_LINE_BYTES + 1];
        assert_eq!(
            decoder.push(&flood),
            vec![SseItem::Failed(GlossError::EngineResponse(
                "sse line exceeds limit".into()
            ))],
            "the line-limit breach is a failure item"
        );
        assert_eq!(
            decoder.push("data: {\"choices\":[{\"delta\":{\"content\":\"迟\"}}]}\n\n".as_bytes()),
            Vec::new(),
            "a failure terminates the stream: no items follow it"
        );
        assert_eq!(decoder.finish(), Vec::new());
    }

    #[test]
    fn a_failed_chunk_terminates_the_decoder_too() {
        let mut decoder = SseDecoder::new();
        assert_eq!(
            decoder.push(b"data: {not-json}\n"),
            vec![SseItem::Failed(GlossError::EngineResponse(
                "unparsable stream chunk: {not-json}".into()
            ))],
            "an unparsable chunk is a failure item"
        );
        assert_eq!(
            decoder.push("data: {\"choices\":[{\"delta\":{\"content\":\"迟\"}}]}\n".as_bytes()),
            Vec::new(),
            "a failure terminates the stream: no items follow it"
        );

        let mut decoder = SseDecoder::new();
        let items = decoder.push(b"data: {\"error\":{\"message\":\"boom\"}}\n");
        assert_eq!(items.len(), 1, "a server error object is a failure item");
        assert!(matches!(items[0], SseItem::Failed(_)));
        assert_eq!(
            decoder.push(b"data: [DONE]\n"),
            Vec::new(),
            "a server error object terminates the stream: the done sentinel is dropped"
        );
        assert_eq!(decoder.finish(), Vec::new());
    }

    #[test]
    fn finish_drops_a_truncated_tail() {
        let mut decoder = SseDecoder::new();
        assert_eq!(
            decoder.push(b"data: {\"choices\":[{\"delta\":{\"cont"),
            Vec::new()
        );
        assert_eq!(decoder.finish(), Vec::new());
        assert_eq!(decoder.push(b"ent\":\"x\"}}]}\n"), Vec::new());
    }

    #[test]
    fn finish_keeps_a_complete_unterminated_line() {
        let mut decoder = SseDecoder::new();
        assert_eq!(
            decoder.push("data: {\"choices\":[{\"delta\":{\"content\":\"尾\"}}]}".as_bytes()),
            Vec::new()
        );
        assert_eq!(decoder.finish(), vec![SseItem::Delta("尾".into())]);
    }

    #[test]
    fn rejects_a_line_beyond_the_limit() {
        let mut decoder = SseDecoder::new();
        let flood = vec![b'a'; MAX_LINE_BYTES + 1];
        assert_eq!(
            decoder.push(&flood),
            vec![SseItem::Failed(GlossError::EngineResponse(
                "sse line exceeds limit".into()
            ))]
        );
        assert_eq!(decoder.push(b"data: [DONE]\n"), Vec::new());
    }

    #[test]
    fn error_without_code_reports_the_message_only() {
        assert_eq!(
            decode_data_line(r#"{"error":{"message":"boom"}}"#),
            Some(SseItem::Failed(GlossError::EngineResponse("boom".into())))
        );
    }

    #[test]
    fn error_classification_checks_code_and_type() {
        assert_eq!(
            decode_data_line(
                r#"{"error":{"message":"slow down","code":"server_error","type":"rate_limit_exceeded"}}"#
            ),
            Some(SseItem::Failed(GlossError::EngineRateLimited))
        );
        assert_eq!(
            decode_data_line(
                r#"{"error":{"message":"bad key","code":"invalid_api_key","type":"invalid_request_error"}}"#
            ),
            Some(SseItem::Failed(GlossError::EngineAuth))
        );
    }
}

#[cfg(test)]
mod prop {
    use super::{MAX_LINE_BYTES, SseDecoder, SseItem};
    use gloss_core::model::GlossError;
    use proptest::prelude::*;

    fn delta_line() -> Vec<u8> {
        "data: {\"choices\":[{\"delta\":{\"content\":\"光泽\"},\"index\":0}]}\n"
            .as_bytes()
            .to_vec()
    }

    fn fragments() -> impl Strategy<Value = Vec<Vec<u8>>> {
        let fragment = prop_oneof![
            Just(delta_line()),
            Just(b": keep-alive\r\n".to_vec()),
            Just(b"event: message\r\n".to_vec()),
            Just(b"id: 7\r\n".to_vec()),
            Just(b"data:\n".to_vec()),
            Just(b"\r\n".to_vec()),
            Just(b"data: {broken json\n".to_vec()),
            Just(b"data: [DONE]\n".to_vec()),
            Just(b"data: {\"error\":{\"message\":\"boom\"}}\n".to_vec()),
            Just(b"data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"length\"}]}\n".to_vec(),),
            Just(b"noise\r\n".to_vec()),
            Just(vec![0xff, 0xfe, b'\n']),
            Just(
                "data: {\"choices\":[{\"delta\":{\"content\":\"尾\"}}]}"
                    .as_bytes()
                    .to_vec()
            ),
        ];
        prop::collection::vec(fragment, 0..14)
    }

    fn payloads() -> impl Strategy<Value = Vec<u8>> {
        (
            fragments(),
            prop::collection::vec(any::<u8>(), 0..256),
            any::<String>(),
        )
            .prop_map(|(parts, raw, tail)| {
                let mut bytes: Vec<u8> = parts.into_iter().flatten().collect();
                bytes.extend_from_slice(&raw);
                bytes.extend_from_slice(tail.as_bytes());
                bytes
            })
    }

    fn flood_prefixes() -> impl Strategy<Value = Vec<u8>> {
        let fragment = prop_oneof![
            Just(delta_line()),
            Just(b": keep-alive\r\n".to_vec()),
            Just(b"event: message\r\n".to_vec()),
            Just(b"data:\n".to_vec()),
            Just(b"\r\n".to_vec()),
        ];
        prop::collection::vec(fragment, 0..8)
            .prop_map(|parts| parts.into_iter().flatten().collect::<Vec<u8>>())
    }

    fn split_points() -> impl Strategy<Value = Vec<u32>> {
        prop::collection::vec(0u32..=4096, 1..=12).prop_map(|mut points| {
            points.sort_unstable();
            points.dedup();
            points
        })
    }

    fn flood_points() -> impl Strategy<Value = Vec<u32>> {
        prop::collection::vec(0u32..=4096, 1..=3).prop_map(|mut points| {
            points.sort_unstable();
            points.dedup();
            points
        })
    }

    fn push_whole(payload: &[u8]) -> (Vec<SseItem>, SseDecoder) {
        let mut decoder = SseDecoder::new();
        (decoder.push(payload), decoder)
    }

    fn push_in_chunks(payload: &[u8], points: &[u32]) -> (Vec<SseItem>, SseDecoder) {
        let mut decoder = SseDecoder::new();
        let mut items = Vec::new();
        let mut start = 0;
        for point in points {
            let end = (*point as usize) * payload.len() / 4096;
            items.extend(decoder.push(&payload[start..end]));
            start = end;
        }
        items.extend(decoder.push(&payload[start..]));
        (items, decoder)
    }

    fn with_finish(
        (mut items, mut decoder): (Vec<SseItem>, SseDecoder),
    ) -> (Vec<SseItem>, SseDecoder) {
        items.extend(decoder.finish());
        (items, decoder)
    }

    fn stays_silent_after_failure(decoder: &mut SseDecoder) -> bool {
        decoder.push(b"data: [DONE]\n").is_empty() && decoder.finish().is_empty()
    }

    fn flood_payload(prefix: &[u8], extra: usize) -> Vec<u8> {
        let mut payload = prefix.to_vec();
        payload.resize(payload.len() + MAX_LINE_BYTES + extra, b'a');
        payload
    }

    fn limit_failure_diagnostic(items: &[SseItem]) -> Option<&str> {
        match items.last() {
            Some(SseItem::Failed(GlossError::EngineResponse(text))) => Some(text.as_str()),
            _ => None,
        }
    }

    fn terminal_is_last(items: &[SseItem]) -> bool {
        items
            .iter()
            .position(|item| matches!(item, SseItem::Done { .. } | SseItem::Failed(_)))
            .is_none_or(|at| at == items.len() - 1)
    }

    proptest! {
        #[test]
        fn arbitrary_splits_decode_identically_to_the_whole_feed(
            payload in payloads(),
            points in split_points(),
        ) {
            let (whole, _decoder) = with_finish(push_whole(&payload));
            prop_assert!(
                terminal_is_last(&whole),
                "a terminal item must be the last one"
            );
            let (chunked, _chunk_decoder) = with_finish(push_in_chunks(&payload, &points));
            prop_assert_eq!(whole, chunked);
        }

        #[test]
        fn a_line_beyond_the_limit_fails_under_any_split(
            prefix in flood_prefixes(),
            extra in 1..=48usize,
            points in flood_points(),
        ) {
            let payload = flood_payload(&prefix, extra);
            let (whole, mut whole_decoder) = push_whole(&payload);
            match limit_failure_diagnostic(&whole) {
                Some(text) => prop_assert_eq!(text, "sse line exceeds limit"),
                None => {
                    return Err(TestCaseError::fail(
                        "the overflow must end the stream with the limit failure",
                    ));
                }
            }
            let (chunked, mut chunked_decoder) = push_in_chunks(&payload, &points);
            prop_assert_eq!(whole, chunked);
            prop_assert!(
                stays_silent_after_failure(&mut whole_decoder),
                "the whole-feed decoder must stay silent after the failure"
            );
            prop_assert!(
                stays_silent_after_failure(&mut chunked_decoder),
                "the chunked decoder must stay silent after the failure"
            );
        }
    }
}
