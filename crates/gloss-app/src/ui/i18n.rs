//! 界面文案表：语言环境 → 类型化文案，编译期嵌入的文件资源。
//!
//! 与核心层的提示词模板同构（同为编译期嵌入的文件资源），分工不同：
//! 提示词面向模型、是长篇标记文档（Markdown），这里面向用户、是短标签键值表。
//!
//! 键完整性由类型与序列化库（serde）共同保证：字段与两份文件一一对应，
//! 未知键拒绝解析、字段无缺省拦少键——“拼错键静默回退”在
//! 类型层不存在。解析在首次取用时做一次并常驻，失败回落空表并记错误日志：
//! 文件是编译期常量，解析测试保证那条分支不可达。
//!
//! 语言由调用方给（配置的语言档位落定结果），本模块不做探测。

use std::borrow::Cow;
use std::sync::OnceLock;

use gloss_core::log::error;
use gloss_core::model::{GlossError, Locale};
use serde::Deserialize;

const ZH: &str = include_str!("../../i18n/zh.toml");
const EN: &str = include_str!("../../i18n/en.toml");

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Text {
    pub(crate) gloss_app_settings_title: String,

    pub(crate) gloss_langs_zh: String,
    pub(crate) gloss_langs_en: String,

    pub(crate) gloss_popup_retry: String,
    pub(crate) gloss_popup_annotating: String,
    pub(crate) gloss_popup_reannotating: String,
    pub(crate) gloss_popup_correcting: String,
    pub(crate) gloss_popup_confirm_send: String,
    pub(crate) gloss_popup_confirm_cancel: String,
    pub(crate) gloss_popup_copy: String,
    pub(crate) gloss_popup_copied: String,
    pub(crate) gloss_popup_seal_jing: String,
    pub(crate) gloss_popup_seal_zhu: String,
    pub(crate) gloss_popup_seal_shu: String,
    pub(crate) gloss_popup_open_settings: String,
    pub(crate) gloss_popup_close_label: String,
    pub(crate) gloss_popup_settings_label: String,
    pub(crate) gloss_popup_drag_label: String,
    pub(crate) gloss_popup_resize_label: String,
    pub(crate) gloss_popup_image_unavailable: String,
    pub(crate) gloss_popup_output_abnormal: String,
    pub(crate) gloss_popup_output_unverified: String,
    pub(crate) gloss_popup_output_unverified_label: String,
    pub(crate) gloss_popup_output_annotations_title: String,
    pub(crate) gloss_popup_violation_field_note: String,
    pub(crate) gloss_popup_violation_field_phonetic: String,
    pub(crate) gloss_popup_violation_field_example: String,

    pub(crate) gloss_errors_selection_unavailable: String,
    pub(crate) gloss_errors_selection_empty: String,
    pub(crate) gloss_errors_accessibility_denied: String,
    pub(crate) gloss_errors_platform_unsupported: String,
    pub(crate) gloss_errors_image_unavailable: String,
    pub(crate) gloss_errors_image_too_large: String,
    pub(crate) gloss_errors_unsupported_modality: String,
    pub(crate) gloss_errors_json_mode_unsupported: String,
    pub(crate) gloss_errors_engine_network: String,
    pub(crate) gloss_errors_engine_auth: String,
    pub(crate) gloss_errors_engine_rate_limited: String,
    pub(crate) gloss_errors_empty_completion: String,
    pub(crate) gloss_errors_engine_response: String,
    pub(crate) gloss_errors_config: String,
    pub(crate) gloss_errors_inference_channel: String,

    pub(crate) gloss_settings_section_model: String,
    pub(crate) gloss_settings_section_general: String,

    pub(crate) gloss_settings_save: String,
    pub(crate) gloss_settings_cancel: String,
    pub(crate) gloss_settings_invalid_summary: String,
    pub(crate) gloss_settings_base_url: String,
    pub(crate) gloss_settings_base_url_hint: String,
    pub(crate) gloss_settings_api_key: String,
    pub(crate) gloss_settings_model: String,
    pub(crate) gloss_settings_model_hint: String,
    pub(crate) gloss_settings_key_keep_hint: String,
    pub(crate) gloss_settings_key_clear_hint: String,
    pub(crate) gloss_settings_clear_key: String,
    pub(crate) gloss_settings_undo_clear_key: String,
    pub(crate) gloss_settings_target_lang: String,
    pub(crate) gloss_settings_ui_language: String,
    pub(crate) gloss_settings_ui_theme: String,
    pub(crate) gloss_settings_cache_ttl: String,
    pub(crate) gloss_settings_cache_ttl_suffix: String,
    pub(crate) gloss_settings_cache_ttl_hint: String,
    pub(crate) gloss_settings_watch_clipboard_images: String,
    pub(crate) gloss_settings_watch_clipboard_images_hint_macos: String,
    pub(crate) gloss_settings_watch_clipboard_images_hint_windows: String,
    pub(crate) gloss_settings_watch_clipboard_images_hint_linux: String,
    pub(crate) gloss_settings_notice_key_update_failed: String,
    pub(crate) gloss_settings_notice_save_failed: String,
    pub(crate) gloss_settings_notice_key_updated_save_failed: String,

    pub(crate) gloss_settings_section_update: String,
    pub(crate) gloss_settings_update_idle: String,
    pub(crate) gloss_settings_update_check: String,
    pub(crate) gloss_settings_update_checking: String,
    pub(crate) gloss_settings_update_up_to_date: String,
    pub(crate) gloss_settings_update_available: String,
    pub(crate) gloss_settings_update_download: String,
    pub(crate) gloss_settings_update_downloading: String,
    pub(crate) gloss_settings_update_cancel: String,
    pub(crate) gloss_settings_update_ready: String,
    pub(crate) gloss_settings_update_restart: String,
    pub(crate) gloss_settings_update_installing: String,
    pub(crate) gloss_settings_update_failed_check: String,
    pub(crate) gloss_settings_update_failed_download: String,
    pub(crate) gloss_settings_update_failed_install: String,
    pub(crate) gloss_settings_update_retry: String,
    pub(crate) gloss_settings_update_install_hint: String,

    pub(crate) gloss_settings_error_newline_in_model: String,
    pub(crate) gloss_settings_error_base_url_empty: String,
    pub(crate) gloss_settings_error_base_url_invalid: String,
    pub(crate) gloss_settings_error_base_url_credentials: String,
    pub(crate) gloss_settings_error_base_url_query: String,

    pub(crate) gloss_ui_language_system: String,
    pub(crate) gloss_ui_language_zh: String,
    pub(crate) gloss_ui_language_en: String,

    pub(crate) gloss_theme_system: String,
    pub(crate) gloss_theme_light: String,
    pub(crate) gloss_theme_dark: String,
}

impl Text {
    pub fn for_error<'a>(&'a self, error: &GlossError) -> Cow<'a, str> {
        match error {
            GlossError::SelectionUnavailable => {
                Cow::Borrowed(&self.gloss_errors_selection_unavailable)
            }
            GlossError::SelectionEmpty => Cow::Borrowed(&self.gloss_errors_selection_empty),
            GlossError::AccessibilityDenied => {
                Cow::Borrowed(&self.gloss_errors_accessibility_denied)
            }
            GlossError::PlatformUnsupported => {
                Cow::Borrowed(&self.gloss_errors_platform_unsupported)
            }
            GlossError::ImageUnavailable => Cow::Borrowed(&self.gloss_errors_image_unavailable),
            GlossError::ImageTooLarge => Cow::Borrowed(&self.gloss_errors_image_too_large),
            GlossError::UnsupportedModality => {
                Cow::Borrowed(&self.gloss_errors_unsupported_modality)
            }
            GlossError::JsonModeUnsupported => {
                Cow::Borrowed(&self.gloss_errors_json_mode_unsupported)
            }
            GlossError::EngineNetwork => Cow::Borrowed(&self.gloss_errors_engine_network),
            GlossError::EngineAuth => Cow::Borrowed(&self.gloss_errors_engine_auth),
            GlossError::EngineRateLimited => Cow::Borrowed(&self.gloss_errors_engine_rate_limited),
            GlossError::EmptyCompletion => Cow::Borrowed(&self.gloss_errors_empty_completion),
            GlossError::EngineResponse(detail) => Cow::Owned(fill(
                &self.gloss_errors_engine_response,
                &[("detail", detail)],
            )),
            GlossError::Config(detail) => {
                Cow::Owned(fill(&self.gloss_errors_config, &[("detail", detail)]))
            }
        }
    }

    pub fn for_error_detail<'a>(&'a self, error: &'a GlossError) -> Cow<'a, str> {
        match error {
            GlossError::EngineResponse(detail) | GlossError::Config(detail) => {
                Cow::Borrowed(detail.as_str())
            }
            other => self.for_error(other),
        }
    }

    pub fn watch_clipboard_images_hint(&self) -> &str {
        if cfg!(target_os = "macos") {
            &self.gloss_settings_watch_clipboard_images_hint_macos
        } else if cfg!(target_os = "linux") {
            &self.gloss_settings_watch_clipboard_images_hint_linux
        } else {
            &self.gloss_settings_watch_clipboard_images_hint_windows
        }
    }

    pub fn get(locale: Locale) -> &'static Self {
        static CATALOGS: OnceLock<[Text; 2]> = OnceLock::new();
        let catalogs = CATALOGS.get_or_init(|| [parse(ZH, "zh"), parse(EN, "en")]);
        match locale {
            Locale::Zh => &catalogs[0],
            Locale::En => &catalogs[1],
        }
    }
}

fn parse(raw: &str, locale: &str) -> Text {
    toml::from_str(raw).unwrap_or_else(|err| {
        error!(
            locale = %locale,
            error = %err,
            "ui text catalog failed to parse, falling back to an empty table"
        );
        Text::default()
    })
}

pub(crate) fn fill(template: &str, args: &[(&str, &str)]) -> String {
    if let [(name, value)] = args {
        let mut out = String::with_capacity(template.len() + value.len());
        let mut rest = template;
        let pattern_len = name.len() + 4;
        while let Some(offset) = rest.find("{{") {
            if rest.len() - offset >= pattern_len
                && rest[offset + 2..].starts_with(name)
                && rest[offset + 2 + name.len()..].starts_with("}}")
            {
                out.push_str(&rest[..offset]);
                out.push_str(value);
                rest = &rest[offset + pattern_len..];
            } else {
                out.push_str(&rest[..offset + 1]);
                rest = &rest[offset + 1..];
            }
        }
        out.push_str(rest);
        return out;
    }
    let mut out = template.to_owned();
    for (name, value) in args {
        let mut pattern = String::with_capacity(name.len() + 4);
        pattern.push_str("{{");
        pattern.push_str(name);
        pattern.push_str("}}");
        out = out.replace(&pattern, value);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_locale_files_declare_the_same_keys() {
        let zh = leaves_of(ZH);
        let en = leaves_of(EN);
        assert_eq!(
            zh.len(),
            97,
            "the entry count is pinned so a walker that stops recursing cannot pass"
        );
        assert_eq!(
            zh.iter().map(|(key, _)| key).collect::<Vec<_>>(),
            en.iter().map(|(key, _)| key).collect::<Vec<_>>(),
            "zh.toml and en.toml must declare the same keys"
        );
    }

    #[test]
    fn entries_are_written_fully_qualified() {
        for (name, raw) in [("zh.toml", ZH), ("en.toml", EN)] {
            for line in raw.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                let Some((key, _)) = line.split_once(" = ") else {
                    panic!("{name}: not a key/value line: {line}");
                };
                assert!(
                    key.starts_with("gloss_") && !key.contains('.'),
                    "{name}: a key must be gloss_<module>_<entry>, underscore-joined: {key}"
                );
            }
        }
    }

    #[test]
    fn every_entry_is_translated_in_the_english_catalog() {
        let zh = leaves_of(ZH);
        let en = leaves_of(EN);
        assert_eq!(zh.len(), en.len());
        for ((key, zh_value), (_, en_value)) in zh.iter().zip(&en) {
            assert_ne!(
                zh_value, en_value,
                "{key} is copied from zh.toml instead of translated"
            );
        }
    }

    #[test]
    fn placeholders_match_across_locales() {
        let zh = leaves_of(ZH);
        let en = leaves_of(EN);
        assert_eq!(zh.len(), en.len());
        let mut templated = Vec::new();
        for ((key, zh_value), (_, en_value)) in zh.iter().zip(&en) {
            assert_eq!(
                placeholders(zh_value),
                placeholders(en_value),
                "{key} declares different placeholders per locale"
            );
            if !placeholders(zh_value).is_empty() {
                templated.push(key.as_str());
            }
        }
        assert_eq!(
            templated,
            [
                "gloss_errors_config",
                "gloss_errors_engine_response",
                "gloss_popup_violation_field_example",
                "gloss_settings_invalid_summary",
                "gloss_settings_notice_key_update_failed",
                "gloss_settings_notice_key_updated_save_failed",
                "gloss_settings_notice_save_failed",
                "gloss_settings_update_available",
                "gloss_settings_update_ready",
            ],
            "every templated entry must be walked"
        );
    }

    #[test]
    fn catalogs_parse_into_typed_fields() {
        assert_eq!(Text::get(Locale::Zh).gloss_settings_save, "保存");
        assert_eq!(Text::get(Locale::En).gloss_settings_save, "Save");
        assert_ne!(
            Text::get(Locale::Zh).gloss_popup_annotating,
            Text::get(Locale::En).gloss_popup_annotating
        );
        assert_eq!(Text::get(Locale::Zh).gloss_popup_reannotating, "重新注疏");
        assert_eq!(
            Text::get(Locale::En).gloss_popup_reannotating,
            "Re-annotating"
        );
        assert_eq!(Text::get(Locale::Zh).gloss_popup_correcting, "修正中");
        assert_eq!(Text::get(Locale::En).gloss_popup_correcting, "Correcting");
    }

    #[test]
    fn the_clipboard_image_hint_names_the_platform_shot_keys_per_platform() {
        for locale in [Locale::Zh, Locale::En] {
            let text = Text::get(locale);
            assert!(
                text.gloss_settings_watch_clipboard_images_hint_macos
                    .contains("⌘⌃⇧4"),
                "{locale:?}: the macos hint must name the macos clipboard shot keys"
            );
            assert!(
                text.gloss_settings_watch_clipboard_images_hint_windows
                    .contains("Win+Shift+S"),
                "{locale:?}: the windows hint must name the windows snip keys"
            );
            assert!(
                text.gloss_settings_watch_clipboard_images_hint_linux
                    .contains("Print Screen"),
                "{locale:?}: the linux hint must name the linux shot key"
            );
        }
        let picked = Text::get(Locale::Zh).watch_clipboard_images_hint();
        let expected = if cfg!(target_os = "macos") {
            &Text::get(Locale::Zh).gloss_settings_watch_clipboard_images_hint_macos
        } else if cfg!(target_os = "linux") {
            &Text::get(Locale::Zh).gloss_settings_watch_clipboard_images_hint_linux
        } else {
            &Text::get(Locale::Zh).gloss_settings_watch_clipboard_images_hint_windows
        };
        assert_eq!(picked, expected, "the accessor picks by the build target");
    }

    #[test]
    fn violation_position_words_align_with_the_seal_names() {
        for locale in [Locale::Zh, Locale::En] {
            let text = Text::get(locale);
            assert_eq!(
                text.gloss_popup_violation_field_note, text.gloss_popup_seal_zhu,
                "{locale:?}: the note position word must stay the same glyph as the note \
                 seal so users can locate the flagged field by the seal"
            );
            assert!(
                text.gloss_popup_violation_field_example
                    .starts_with(text.gloss_popup_seal_shu.as_str()),
                "{locale:?}: the example position word must open with the shu seal: {:?} vs \
                 {:?}",
                text.gloss_popup_violation_field_example,
                text.gloss_popup_seal_shu
            );
        }
    }

    #[test]
    fn error_text_maps_every_variant_per_locale() {
        let zh = Text::get(Locale::Zh);
        let en = Text::get(Locale::En);
        for error in [
            GlossError::SelectionUnavailable,
            GlossError::AccessibilityDenied,
            GlossError::PlatformUnsupported,
            GlossError::ImageUnavailable,
            GlossError::ImageTooLarge,
            GlossError::UnsupportedModality,
            GlossError::JsonModeUnsupported,
            GlossError::EngineNetwork,
            GlossError::EngineAuth,
            GlossError::EngineRateLimited,
            GlossError::EmptyCompletion,
        ] {
            let (zh_text, en_text) = (zh.for_error(&error), en.for_error(&error));
            assert!(!zh_text.is_empty() && !en_text.is_empty(), "{error:?}");
            assert_ne!(zh_text, en_text, "{error:?} must be translated, not copied");
        }
        assert_eq!(
            zh.for_error(&GlossError::EngineResponse("HTTP 400".into())),
            "服务返回异常：HTTP 400"
        );
        assert_eq!(
            en.for_error(&GlossError::Config("bad port".into())),
            "Invalid configuration: bad port"
        );
    }

    #[test]
    fn each_error_variant_maps_to_its_own_entry() {
        let errors = Text::get(Locale::Zh);
        assert_static_variants_use_their_own_entries(errors);
        assert_templated_variants_fill_the_detail(errors);
    }

    fn assert_static_variants_use_their_own_entries(errors: &Text) {
        let acquire = [
            (
                GlossError::SelectionUnavailable,
                &errors.gloss_errors_selection_unavailable,
            ),
            (
                GlossError::AccessibilityDenied,
                &errors.gloss_errors_accessibility_denied,
            ),
            (
                GlossError::PlatformUnsupported,
                &errors.gloss_errors_platform_unsupported,
            ),
            (
                GlossError::ImageUnavailable,
                &errors.gloss_errors_image_unavailable,
            ),
            (
                GlossError::ImageTooLarge,
                &errors.gloss_errors_image_too_large,
            ),
        ];
        let engine = [
            (
                GlossError::UnsupportedModality,
                &errors.gloss_errors_unsupported_modality,
            ),
            (
                GlossError::JsonModeUnsupported,
                &errors.gloss_errors_json_mode_unsupported,
            ),
            (
                GlossError::EngineNetwork,
                &errors.gloss_errors_engine_network,
            ),
            (GlossError::EngineAuth, &errors.gloss_errors_engine_auth),
            (
                GlossError::EngineRateLimited,
                &errors.gloss_errors_engine_rate_limited,
            ),
            (
                GlossError::EmptyCompletion,
                &errors.gloss_errors_empty_completion,
            ),
        ];
        assert_static_entries(errors, &acquire);
        assert_static_entries(errors, &engine);
    }

    fn assert_static_entries(errors: &Text, entries: &[(GlossError, &String)]) {
        for (error, expected) in entries {
            assert_eq!(
                &errors.for_error(error),
                *expected,
                "{error:?} must use its own entry"
            );
            assert_eq!(
                &errors.for_error_detail(error),
                *expected,
                "{error:?} has no diagnostic of its own"
            );
        }
    }

    fn assert_templated_variants_fill_the_detail(errors: &Text) {
        let response = GlossError::EngineResponse("HTTP 400".into());
        assert_eq!(
            errors.for_error(&response),
            fill(
                &errors.gloss_errors_engine_response,
                &[("detail", "HTTP 400")]
            )
        );
        let config = GlossError::Config("bad port".into());
        assert_eq!(
            errors.for_error(&config),
            fill(&errors.gloss_errors_config, &[("detail", "bad port")])
        );
    }

    #[test]
    fn error_detail_prefers_the_variant_diagnostic() {
        let zh = Text::get(Locale::Zh);
        assert_eq!(
            zh.for_error_detail(&GlossError::Config("disk on fire".into())),
            "disk on fire",
            "a compound notice must not restate the standalone sentence"
        );
        assert_eq!(
            zh.for_error_detail(&GlossError::EngineNetwork),
            zh.for_error(&GlossError::EngineNetwork),
            "a variant without its own detail falls back to the sentence"
        );
    }

    #[test]
    fn fill_replaces_every_named_placeholder() {
        assert_eq!(
            fill("有 {{count}} 处，共 {{count}} 次", &[("count", "2")]),
            "有 2 处，共 2 次"
        );
        assert_eq!(fill("没有占位符", &[("count", "2")]), "没有占位符");
        assert_eq!(
            fill("未知 {{other}}", &[("count", "2")]),
            "未知 {{other}}",
            "a placeholder without an argument stays verbatim"
        );
    }

    #[test]
    fn fill_replaces_multiple_distinct_placeholders() {
        assert_eq!(
            fill("{{a}} 和 {{b}}", &[("a", "甲"), ("b", "乙")]),
            "甲 和 乙"
        );
    }

    #[test]
    fn fill_multi_arg_values_take_part_in_later_scans() {
        assert_eq!(
            fill("{{a}}", &[("a", "{{b}}"), ("b", "乙")]),
            "乙",
            "the multi-argument pass keeps the old sequential-replace semantics: \
             later arguments rescan earlier insertions"
        );
    }

    fn leaves_of(raw: &str) -> Vec<(String, String)> {
        let value: toml::Value = toml::from_str(raw).expect("catalog must parse");
        let mut leaves = Vec::new();
        collect_leaves(&value, "", &mut leaves);
        leaves.sort_by(|a, b| a.0.cmp(&b.0));
        leaves
    }

    fn collect_leaves(value: &toml::Value, prefix: &str, out: &mut Vec<(String, String)>) {
        let toml::Value::Table(table) = value else {
            out.push((
                prefix.to_owned(),
                value.as_str().expect("every entry is a string").to_owned(),
            ));
            return;
        };
        for (key, child) in table {
            let path = if prefix.is_empty() {
                key.clone()
            } else {
                format!("{prefix}.{key}")
            };
            collect_leaves(child, &path, out);
        }
    }

    fn placeholders(template: &str) -> Vec<String> {
        let mut names = Vec::new();
        let mut rest = template;
        while let Some(start) = rest.find("{{") {
            let Some(end) = rest[start..].find("}}") else {
                break;
            };
            names.push(rest[start + 2..start + end].to_owned());
            rest = &rest[start + end + 2..];
        }
        names.sort();
        names.dedup();
        names
    }
}
