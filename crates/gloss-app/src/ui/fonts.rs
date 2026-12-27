//! 系统字体发现与注入：给界面库（egui）补上中日韩（CJK）后备字形、经注疏的宋楷字族与
//! 音标的等宽字族，并给全族补数学字体（STIX Two Math）后备——字形字节内嵌于
//! 公式渲染库分发，渲染与后备字形同源同版。
//!
//! 界面库内置字体只覆盖拉丁与常见符号，中文会渲染成豆腐块；这里用按目标分派的
//! 系统发现器——系统（macOS）走系统文本栈（CoreText），系统（Windows）走
//! 字体栈（DirectWrite）枚举加字体目录固定候选探测，系统（Linux）走字体
//! 数据库（fontdb）扫描加族名查询——从系统里定位一个中日韩
//! 字体，以“最低优先级后备”追加进界面库的字体族——拉丁字形仍走内置字体，缺的字形才落到系统字体上。家族候选名单跨目标共用、
//! 按序探测，各目标只命中自己系统里的家族名。经注疏的宋楷两族与
//! 等宽族
//! 按“命名字体族”注册，不进后备链：只有显式点名的文字（经注疏分区正文、
//! 词卡音标）才用它们，其余文本的字形解析完全不受影响。楷体在系统里缺席时
//! 按设计定稿的回退链落到宋体（Songti）——设计稿该栈
//! 以此收尾；等宽族按设计稿的等宽字体栈依序探测系统等宽，
//! 族绑定是“系统等宽与中日韩后备字节”（代码内中文注释仍可读），候选全缺席
//! 时兜底到内置字形。字体字节进程内只向系统读一次文件（内存映射文件背页，
//! 映射失败回退整包拷贝），浮层与设置窗两个
//! 界面库上下文引用同一份；字体集合文件（ttc）整体登记、由界面库按序号取面，不做单面
//! 解包。查找失败只降级不阻塞启动：中日韩后备缺席出警告痕，比例与等宽族不接
//! 系统字形（中文不可读）；命名字体族仍恒注册、兜底到内置字形——
//! 排版引擎（epaint）对未绑定的字体族直接崩溃，族必须永远存在。
//!
//! 数学字体不进系统发现：字形字节来自公式渲染库内嵌的数学字体（STIX Two Math）
//! 静态切片，确定性可用，也因此自检与快照测试同样覆盖。挂载策略是五条族链尾的
//! 最低优先级后备（比例与等宽两条内置族、宋楷与命名等宽三条命名族），只接住
//! 前序字面都缺的数学符号（∑∫√≤∈、上下标），不改变任何既有字形的解析。宋楷等命名族同时补齐两条既有缺口：中日韩
//! 后备与内置拉丁尾后备——此前命名族是单面零后备，族内缺字形直接渲染替换问号。
//!
//! 不做字形微调（FontTweak）校准：界面库（epaint）0.36 的行高恒取族链主字面（混排
//! 行高因此统一），回退字形按“两侧行高差居中”落到公共基线——实测系统字体
//! （PingFang）行高约 1.40 倍字号、内置字体（Ubuntu-Light）约 1.12 倍字号，混排的
//! 基线偏差在 0.2px 量级，视觉无感；错位的实体来源是缺字形与命名族零后备，本文件
//! 的链补齐即修复。

use std::borrow::Cow;
use std::sync::{Arc, OnceLock};

use egui::{FontData, FontDefinitions, FontFamily, FontTweak};
use gloss_core::log::{thread, warn};

use self::backing::FamilyFont;

pub(super) const FONT_NAME: &str = "gloss-cjk";
pub(super) const FONT_SERIF_NAME: &str = "gloss-songti";
pub(super) const FONT_KAITI_NAME: &str = "gloss-kaiti";
pub(super) const FONT_MONO_NAME: &str = "gloss-mono";
pub(super) const FONT_MATH_NAME: &str = "gloss-math";

pub(super) fn zhu_family() -> FontFamily {
    FontFamily::Name(FONT_KAITI_NAME.into())
}

pub(super) fn serif_family() -> FontFamily {
    FontFamily::Name(FONT_SERIF_NAME.into())
}

pub(super) fn mono_family() -> FontFamily {
    FontFamily::Name(FONT_MONO_NAME.into())
}

fn insert_face(font: &'static FamilyFont, definitions: &mut FontDefinitions, name: &str) {
    definitions.font_data.insert(
        name.to_owned(),
        Arc::new(FontData {
            font: Cow::Borrowed(font.bytes.as_slice()),
            index: font.index,
            tweak: FontTweak::default(),
        }),
    );
}

fn insert_math_face(definitions: &mut FontDefinitions) {
    definitions.font_data.insert(
        FONT_MATH_NAME.to_owned(),
        Arc::new(FontData {
            font: Cow::Borrowed(latex_rust::STIX_TWO_MATH_OTF),
            index: 0,
            tweak: FontTweak::default(),
        }),
    );
}

fn append_math_fallback(definitions: &mut FontDefinitions) {
    for family in [
        FontFamily::Proportional,
        FontFamily::Monospace,
        FontFamily::Name(FONT_SERIF_NAME.into()),
        FontFamily::Name(FONT_KAITI_NAME.into()),
        FontFamily::Name(FONT_MONO_NAME.into()),
    ] {
        definitions
            .families
            .entry(family)
            .or_default()
            .push(FONT_MATH_NAME.to_owned());
    }
}

static CJK_FONT: OnceLock<Option<FamilyFont>> = OnceLock::new();

static SERIF_FONT: OnceLock<Option<FamilyFont>> = OnceLock::new();
static KAITI_FONT: OnceLock<Option<FamilyFont>> = OnceLock::new();
static MONO_FONT: OnceLock<Option<FamilyFont>> = OnceLock::new();

const CJK_FAMILIES: &[&str] = &[
    "PingFang SC",
    "Hiragino Sans GB",
    "STHeiti",
    "Microsoft YaHei",
    "Microsoft YaHei UI",
    "SimSun",
    "Noto Sans CJK SC",
    "WenQuanYi Zen Hei",
    "WenQuanYi Micro Hei",
];

const SERIF_FAMILIES: &[&str] = &[
    "Songti SC",
    "STSong",
    "Noto Serif SC",
    "SimSun",
    "Noto Serif CJK SC",
];

const KAITI_FAMILIES: &[&str] = &[
    "Kaiti SC",
    "STKaiti",
    "Kaiti TC",
    "KaiTi",
    "AR PL UKai CN",
    "AR PL KaitiM GB",
];

const MONO_FAMILIES: &[&str] = &[
    "SF Mono",
    "Menlo",
    "Monaco",
    "DejaVu Sans Mono",
    "Consolas",
    "Noto Sans Mono CJK SC",
];

pub(super) const BUILTIN_FALLBACK_FONT: &str = "Ubuntu-Light";

pub(in crate::ui) fn definitions() -> (FontDefinitions, bool) {
    let mut definitions = FontDefinitions::default();
    let cjk = cjk_font();
    if let Some(cjk) = cjk {
        insert_face(cjk, &mut definitions, FONT_NAME);
        append_fallback(&mut definitions);
    } else {
        warn!(
            thread = thread::FONTS,
            "no system CJK font found, CJK text renders without fallback glyphs"
        );
    }

    let serif = SERIF_FONT.get_or_init(|| imp::load_family(SERIF_FAMILIES));
    let kaiti = KAITI_FONT.get_or_init(|| imp::load_family(KAITI_FAMILIES));
    let serif_font = serif.as_ref().or(cjk);
    let kaiti_font = kaiti.as_ref().or(serif_font);
    register_named_or_builtin(&mut definitions, FONT_SERIF_NAME, serif_font);
    register_named_or_builtin(&mut definitions, FONT_KAITI_NAME, kaiti_font);
    register_mono_family(&mut definitions, mono_font(), cjk);
    if cjk.is_some() {
        append_cjk_to_named(&mut definitions);
    }
    insert_math_face(&mut definitions);
    append_math_fallback(&mut definitions);
    append_builtin_tail_to_named(&mut definitions);
    (definitions, cjk.is_some())
}

pub(in crate::ui) fn builtin_definitions() -> FontDefinitions {
    let mut definitions = FontDefinitions::default();
    for name in [FONT_SERIF_NAME, FONT_KAITI_NAME, FONT_MONO_NAME] {
        definitions.families.insert(
            FontFamily::Name(name.into()),
            vec![BUILTIN_FALLBACK_FONT.to_owned()],
        );
    }
    insert_math_face(&mut definitions);
    append_math_fallback(&mut definitions);
    definitions
}

pub(in crate::ui) fn system_fonts_ready() -> bool {
    CJK_FONT.get().is_some()
        && SERIF_FONT.get().is_some()
        && KAITI_FONT.get().is_some()
        && MONO_FONT.get().is_some()
}

#[cfg(test)]
pub(crate) fn system_font_discovery_present() -> bool {
    imp::DISCOVERY_PRESENT
}

fn cjk_font() -> Option<&'static FamilyFont> {
    CJK_FONT
        .get_or_init(|| imp::load_cjk(CJK_FAMILIES))
        .as_ref()
}

fn mono_font() -> Option<&'static FamilyFont> {
    MONO_FONT
        .get_or_init(|| imp::load_family(MONO_FAMILIES))
        .as_ref()
}

fn append_fallback(definitions: &mut FontDefinitions) {
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        definitions
            .families
            .entry(family)
            .or_default()
            .push(FONT_NAME.to_owned());
    }
}

fn append_cjk_to_named(definitions: &mut FontDefinitions) {
    for family in [
        FontFamily::Name(FONT_SERIF_NAME.into()),
        FontFamily::Name(FONT_KAITI_NAME.into()),
    ] {
        definitions
            .families
            .entry(family)
            .or_default()
            .push(FONT_NAME.to_owned());
    }
}

fn append_builtin_tail_to_named(definitions: &mut FontDefinitions) {
    for family in [
        FontFamily::Name(FONT_SERIF_NAME.into()),
        FontFamily::Name(FONT_KAITI_NAME.into()),
        FontFamily::Name(FONT_MONO_NAME.into()),
    ] {
        definitions
            .families
            .entry(family)
            .or_default()
            .push(BUILTIN_FALLBACK_FONT.to_owned());
    }
}

fn register_named_or_builtin(
    definitions: &mut FontDefinitions,
    name: &'static str,
    font: Option<&'static FamilyFont>,
) {
    match font {
        Some(font) => {
            insert_face(font, definitions, name);
            definitions
                .families
                .insert(FontFamily::Name(name.into()), vec![name.to_owned()]);
        }
        None => {
            definitions.families.insert(
                FontFamily::Name(name.into()),
                vec![BUILTIN_FALLBACK_FONT.to_owned()],
            );
        }
    }
}

fn register_mono_family(
    definitions: &mut FontDefinitions,
    mono: Option<&'static FamilyFont>,
    cjk: Option<&'static FamilyFont>,
) {
    let Some(mono) = mono else {
        definitions.families.insert(
            FontFamily::Name(FONT_MONO_NAME.into()),
            vec![BUILTIN_FALLBACK_FONT.to_owned()],
        );
        return;
    };
    insert_face(mono, definitions, FONT_MONO_NAME);
    let mut chain = vec![FONT_MONO_NAME.to_owned()];
    if cjk.is_some() {
        chain.push(FONT_NAME.to_owned());
    }
    definitions
        .families
        .insert(FontFamily::Name(FONT_MONO_NAME.into()), chain);
}

mod backing;

#[cfg(target_os = "macos")]
#[path = "fonts/imp.rs"]
mod imp;
#[cfg(target_os = "windows")]
#[path = "fonts/imp_win.rs"]
mod imp;
#[cfg(target_os = "linux")]
#[path = "fonts/imp_linux.rs"]
mod imp;
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
#[path = "fonts/imp_stub.rs"]
mod imp;

#[cfg(any(target_os = "macos", test))]
mod collection;

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::*;

    const SAMPLE_FONT: &[u8] = b"sample font bytes";

    fn sample_font() -> &'static FamilyFont {
        static FONT: OnceLock<FamilyFont> = OnceLock::new();
        FONT.get_or_init(|| FamilyFont::from_bytes(SAMPLE_FONT.to_vec(), 0))
    }

    fn registered_bytes(definitions: &FontDefinitions, name: &str) -> &'static [u8] {
        match &definitions.font_data[name].font {
            Cow::Borrowed(bytes) => bytes,
            Cow::Owned(_) => panic!("font bytes registered as owned"),
        }
    }

    #[test]
    fn cjk_fallback_appends_after_builtin_fonts() {
        let mut definitions = FontDefinitions::default();
        insert_face(sample_font(), &mut definitions, FONT_NAME);
        let builtin_len = definitions.families[&FontFamily::Proportional].len();
        append_fallback(&mut definitions);

        let proportional = &definitions.families[&FontFamily::Proportional];
        let monospace = &definitions.families[&FontFamily::Monospace];
        assert_eq!(proportional.len(), builtin_len + 1);
        assert_eq!(proportional.last(), Some(&FONT_NAME.to_owned()));
        assert_eq!(monospace.last(), Some(&FONT_NAME.to_owned()));
        assert!(definitions.font_data.contains_key(FONT_NAME));
    }

    #[test]
    fn named_family_without_bytes_binds_the_builtin_glyphs() {
        let mut definitions = FontDefinitions::default();
        register_named_or_builtin(&mut definitions, FONT_SERIF_NAME, None);

        assert!(
            !definitions.font_data.contains_key(FONT_SERIF_NAME),
            "no bytes must not invent font data"
        );
        assert_eq!(
            definitions.families[&FontFamily::Name(FONT_SERIF_NAME.into())],
            vec![BUILTIN_FALLBACK_FONT.to_owned()],
            "the family must still be bound, or epaint panics on first use"
        );
    }

    #[test]
    fn cjk_fallback_shares_bytes_across_contexts() {
        let mut first = FontDefinitions::default();
        let mut second = FontDefinitions::default();
        insert_face(sample_font(), &mut first, FONT_NAME);
        insert_face(sample_font(), &mut second, FONT_NAME);
        append_fallback(&mut first);
        append_fallback(&mut second);

        assert!(std::ptr::eq(
            registered_bytes(&first, FONT_NAME),
            sample_font().bytes.as_slice()
        ));
        assert!(std::ptr::eq(
            registered_bytes(&first, FONT_NAME),
            registered_bytes(&second, FONT_NAME)
        ));
    }

    #[test]
    fn named_family_registers_bytes_verbatim() {
        let mut definitions = FontDefinitions::default();
        register_named_or_builtin(&mut definitions, FONT_SERIF_NAME, Some(sample_font()));

        assert_eq!(
            definitions.families[&FontFamily::Name(FONT_SERIF_NAME.into())],
            vec![FONT_SERIF_NAME.to_owned()]
        );
        assert_eq!(registered_bytes(&definitions, FONT_SERIF_NAME), SAMPLE_FONT);
    }

    #[test]
    fn definitions_always_bind_the_named_typography_families() {
        let (definitions, _cjk_fallback) = definitions();

        for name in [FONT_SERIF_NAME, FONT_KAITI_NAME, FONT_MONO_NAME] {
            assert!(
                definitions.font_data.contains_key(name)
                    || definitions.families[&FontFamily::Name(name.into())]
                        == vec![BUILTIN_FALLBACK_FONT.to_owned()],
                "epaint panics on unbound families: {name} must always be bound"
            );
        }
    }

    #[test]
    fn zhu_family_is_always_named() {
        assert_eq!(zhu_family(), FontFamily::Name(FONT_KAITI_NAME.into()));
    }

    #[test]
    fn mono_family_is_always_named() {
        assert_eq!(mono_family(), FontFamily::Name(FONT_MONO_NAME.into()));
    }

    #[test]
    fn mono_family_chain_appends_the_cjk_fallback() {
        let mut definitions = FontDefinitions::default();
        insert_face(sample_font(), &mut definitions, FONT_NAME);
        append_fallback(&mut definitions);
        register_mono_family(&mut definitions, Some(sample_font()), Some(sample_font()));

        assert_eq!(
            definitions.families[&FontFamily::Name(FONT_MONO_NAME.into())],
            vec![FONT_MONO_NAME.to_owned(), FONT_NAME.to_owned()],
            "CJK glyphs must resolve after the system mono font"
        );
        assert_eq!(registered_bytes(&definitions, FONT_MONO_NAME), SAMPLE_FONT);
    }

    #[test]
    fn mono_family_without_a_system_mono_binds_the_builtin_glyphs() {
        let mut definitions = FontDefinitions::default();
        insert_face(sample_font(), &mut definitions, FONT_NAME);
        register_mono_family(&mut definitions, None, Some(sample_font()));

        assert!(
            !definitions.font_data.contains_key(FONT_MONO_NAME),
            "no system mono must not invent font data"
        );
        assert_eq!(
            definitions.families[&FontFamily::Name(FONT_MONO_NAME.into())],
            vec![BUILTIN_FALLBACK_FONT.to_owned()],
            "the family must still be bound, and must not degrade to the proportional CJK font"
        );
    }

    #[test]
    fn system_cjk_font_is_discoverable() {
        if !system_font_discovery_present() {
            return;
        }
        assert!(cjk_font().is_some());
    }

    #[test]
    fn system_monospace_font_is_discoverable() {
        if !system_font_discovery_present() {
            return;
        }
        assert!(mono_font().is_some());
    }

    #[test]
    fn system_cjk_font_is_loaded_once() {
        if !system_font_discovery_present() {
            return;
        }
        let first = cjk_font().expect("host CJK font");
        let second = cjk_font().expect("host CJK font");
        assert!(!first.bytes.is_empty());
        assert!(std::ptr::eq(first, second));

        let mut one = FontDefinitions::default();
        let mut two = FontDefinitions::default();
        insert_face(first, &mut one, FONT_NAME);
        insert_face(second, &mut two, FONT_NAME);
        assert!(std::ptr::eq(
            registered_bytes(&one, FONT_NAME),
            registered_bytes(&two, FONT_NAME)
        ));
    }

    #[test]
    fn single_face_files_register_face_zero() {
        if !system_font_discovery_present() {
            return;
        }
        let font = mono_font().expect("host monospace font");
        if !collection::is_collection(&font.bytes) {
            assert_eq!(font.index, 0);
        }
    }

    #[test]
    fn face_postscript_name_parses_a_synthetic_collection() {
        let ttc = synthetic_ttc("TestFont");
        assert!(collection::is_collection(&ttc));
        let face = collection::face_offset(&ttc, 0).expect("face offset");
        assert_eq!(
            face, 16,
            "one face table directory follows the 16-byte ttc header"
        );
        assert_eq!(
            collection::face_postscript_name(&ttc, face).as_deref(),
            Some("TestFont")
        );
    }

    #[test]
    fn face_postscript_name_rejects_a_truncated_collection() {
        let ttc = synthetic_ttc("TestFont");
        assert_eq!(collection::face_postscript_name(&ttc[..8], 8), None);
        assert!(collection::face_offset(&ttc[..8], 0).is_err());
    }

    #[test]
    fn face_postscript_name_rejects_an_out_of_range_table_offset() {
        let mut ttc = synthetic_ttc("TestFont");
        let field = 16 + 12 + 8;
        ttc[field..field + 4].copy_from_slice(&u32::MAX.to_be_bytes());
        assert_eq!(collection::face_postscript_name(&ttc, 16), None);
    }

    fn synthetic_ttc(postscript: &str) -> Vec<u8> {
        const FACE_DIR: u32 = 16;
        const NAME_TABLE: u32 = FACE_DIR + 12 + 16;
        let mut ttc = Vec::new();
        ttc.extend_from_slice(b"ttcf");
        ttc.extend_from_slice(&1u32.to_be_bytes());
        ttc.extend_from_slice(&1u32.to_be_bytes());
        ttc.extend_from_slice(&FACE_DIR.to_be_bytes());

        ttc.extend_from_slice(&[0, 1, 0, 0]);
        ttc.extend_from_slice(&1u16.to_be_bytes());
        ttc.extend_from_slice(&[0; 6]);
        ttc.extend_from_slice(b"name");
        ttc.extend_from_slice(&0u32.to_be_bytes());
        ttc.extend_from_slice(&NAME_TABLE.to_be_bytes());
        ttc.extend_from_slice(&34u32.to_be_bytes());

        ttc.extend_from_slice(&0u16.to_be_bytes());
        ttc.extend_from_slice(&1u16.to_be_bytes());
        ttc.extend_from_slice(&18u16.to_be_bytes());
        ttc.extend_from_slice(&3u16.to_be_bytes());
        ttc.extend_from_slice(&1u16.to_be_bytes());
        ttc.extend_from_slice(&0x409u16.to_be_bytes());
        ttc.extend_from_slice(&6u16.to_be_bytes());
        ttc.extend_from_slice(&(postscript.len() as u16 * 2).to_be_bytes());
        ttc.extend_from_slice(&0u16.to_be_bytes());
        for unit in postscript.encode_utf16() {
            ttc.extend_from_slice(&unit.to_be_bytes());
        }
        ttc
    }

    #[test]
    fn builtin_definitions_binds_named_families_without_system_fonts() {
        let definitions = builtin_definitions();
        for name in [FONT_SERIF_NAME, FONT_KAITI_NAME, FONT_MONO_NAME] {
            let bound = definitions
                .families
                .get(&FontFamily::Name(name.into()))
                .expect("named family must stay bound");
            assert_eq!(
                bound,
                &[BUILTIN_FALLBACK_FONT.to_owned(), FONT_MATH_NAME.to_owned()],
                "the family must stay bound with the math tail, or epaint panics on first use"
            );
        }
        assert!(!definitions.font_data.contains_key(FONT_NAME));
    }

    #[test]
    fn math_face_is_registered_in_both_definition_paths() {
        for definitions in [definitions().0, builtin_definitions()] {
            assert_eq!(
                registered_bytes(&definitions, FONT_MATH_NAME),
                latex_rust::STIX_TWO_MATH_OTF,
                "the math face rides the renderer's embedded bytes, one copy per process"
            );
        }
    }

    #[test]
    fn math_fallback_appends_after_cjk_in_proportional() {
        let (definitions, _cjk) = definitions();
        let proportional = &definitions.families[&FontFamily::Proportional];
        let math_pos = proportional
            .iter()
            .position(|name| name == FONT_MATH_NAME)
            .expect("proportional chain must carry the math tail");
        if let Some(cjk_pos) = proportional.iter().position(|name| name == FONT_NAME) {
            assert!(
                cjk_pos < math_pos,
                "math glyphs must resolve after the system CJK face"
            );
        }
    }

    #[test]
    fn named_chains_take_cjk_math_then_the_builtin_tail() {
        let (definitions, cjk) = definitions();
        let chain = &definitions.families[&FontFamily::Name(FONT_KAITI_NAME.into())];
        let tail: Vec<&str> = chain.iter().skip(1).map(String::as_str).collect();
        let expected: Vec<&str> = if cjk {
            vec![FONT_NAME, FONT_MATH_NAME, BUILTIN_FALLBACK_FONT]
        } else {
            vec![FONT_MATH_NAME, BUILTIN_FALLBACK_FONT]
        };
        assert_eq!(tail, expected, "named family fallback order is fixed");
    }

    #[test]
    fn mono_chain_takes_cjk_once_math_then_the_builtin_tail() {
        let (definitions, cjk) = definitions();
        let chain = definitions.families[&FontFamily::Name(FONT_MONO_NAME.into())]
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>();
        let expected: Vec<&str> = match (mono_font().is_some(), cjk) {
            (true, true) => vec![
                FONT_MONO_NAME,
                FONT_NAME,
                FONT_MATH_NAME,
                BUILTIN_FALLBACK_FONT,
            ],
            (true, false) => vec![FONT_MONO_NAME, FONT_MATH_NAME, BUILTIN_FALLBACK_FONT],
            (false, _) => vec![BUILTIN_FALLBACK_FONT, FONT_MATH_NAME, BUILTIN_FALLBACK_FONT],
        };
        assert_eq!(
            chain, expected,
            "mono family chain is fixed and free of duplicate faces"
        );
    }

    #[test]
    fn embedded_math_bytes_match_the_published_digest() {
        assert_eq!(
            latex_rust::MathFont::sha256_hex(latex_rust::STIX_TWO_MATH_OTF),
            latex_rust::STIX_TWO_MATH_SHA256,
            "the embedded font digest must match the renderer's lock"
        );
    }
}
