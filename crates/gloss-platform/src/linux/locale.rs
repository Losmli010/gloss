//! 系统语言读取（Linux）：配置选“跟随系统”时的唯一输入，提示词模板
//! 与界面文案共用这一份结果。
//!
//! 只读环境变量的消息语言两路：更具体的消息语言标记（LC_MESSAGES）优先，
//! 缺席回落基础语言标记（LANG），整体覆盖标记（LC_ALL）按进程环境约定
//! 压过两者——与语言环境变量的系统级优先序一致。取值剥掉编码后缀与修饰
//! 后缀再进档位映射，只留语言标识；两路都缺席或取到空语言档位（C）与
//! 可移植档位（POSIX）这类非语言标识即回落英文档位。进程内启动期读一次，
//! 系统语言变了需重启应用。语言名到档位的映射住平台中立共享层（common），
//! 本模块只提供首选语言的原语读取面。

use std::env;

use gloss_core::model::Locale;

use crate::common::locale::locale_for;

const LC_ALL_ENV: &str = "LC_ALL";
const LC_MESSAGES_ENV: &str = "LC_MESSAGES";
const LANG_ENV: &str = "LANG";

pub fn system_locale() -> Locale {
    let read = |name: &str| env::var(name).ok();
    let preferred = preferred_language(
        read(LC_ALL_ENV).as_deref(),
        read(LC_MESSAGES_ENV).as_deref(),
        read(LANG_ENV).as_deref(),
    );
    locale_for(preferred.as_deref())
}

fn preferred_language(
    lc_all: Option<&str>,
    lc_messages: Option<&str>,
    lang: Option<&str>,
) -> Option<String> {
    let raw = non_empty(lc_all)
        .or_else(|| non_empty(lc_messages))
        .or_else(|| non_empty(lang))?;
    Some(raw.split(['.', '@']).next().unwrap_or(raw).to_owned())
}

fn non_empty(value: Option<&str>) -> Option<&str> {
    value.filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::preferred_language;
    use crate::common::locale::locale_for;
    use gloss_core::model::Locale;

    #[test]
    fn lc_messages_overrides_lang() {
        let preferred = preferred_language(None, Some("zh_CN.UTF-8"), Some("en_US.UTF-8"))
            .expect("a set language must resolve");

        assert_eq!(preferred, "zh_CN");
        assert_eq!(locale_for(Some(&preferred)), Locale::Zh);
    }

    #[test]
    fn lang_applies_when_lc_messages_is_missing() {
        assert_eq!(
            preferred_language(None, None, Some("zh_CN.UTF-8")).as_deref(),
            Some("zh_CN")
        );
    }

    #[test]
    fn lc_all_overrides_both_other_sources() {
        assert_eq!(
            preferred_language(Some("ja_JP.UTF-8"), Some("zh_CN"), Some("en_US")).as_deref(),
            Some("ja_JP")
        );
    }

    #[test]
    fn empty_values_are_treated_as_unset() {
        assert_eq!(
            preferred_language(Some(""), None, Some("en_US.UTF-8")).as_deref(),
            Some("en_US")
        );
        assert_eq!(
            preferred_language(Some(""), Some(""), Some("")).as_deref(),
            None
        );
    }

    #[test]
    fn encoding_and_modifier_suffixes_are_stripped() {
        assert_eq!(
            preferred_language(None, Some("zh_CN.UTF-8"), None).as_deref(),
            Some("zh_CN")
        );
        assert_eq!(
            preferred_language(None, Some("zh_CN@pinyin"), None).as_deref(),
            Some("zh_CN")
        );
    }

    #[test]
    fn bare_language_codes_pass_through_unmapped() {
        assert_eq!(
            preferred_language(None, None, Some("zh")).as_deref(),
            Some("zh")
        );
        assert_eq!(preferred_language(None, None, None), None);
    }

    #[test]
    fn missing_or_non_language_names_fall_to_the_english_locale() {
        assert_eq!(
            locale_for(preferred_language(None, Some("C"), None).as_deref()),
            Locale::En
        );
        assert_eq!(
            locale_for(preferred_language(None, Some("POSIX"), None).as_deref()),
            Locale::En
        );
        assert_eq!(
            locale_for(preferred_language(None, None, None).as_deref()),
            Locale::En
        );
    }
}
