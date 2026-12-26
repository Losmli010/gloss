//! 事实表批次的持续集成测试（第一层，进程内）：入库事实表经嵌入装载链加载，
//! 装载成功即映射无环与形状合法（装载校验整链判罚）；数据面按迁移源对版——
//! 数量钉迁移批的核对值，字符面钉重算后的允许表与判定面。判据读公共入口
//! （嵌入包）与包原文，不摸内部状态；表体全文以原始文本解析对版，线格式
//! 合法性由装载链再判一次。

use std::collections::BTreeMap;

use gloss_plumb::pack::{RawPack, load};

fn facts() -> BTreeMap<&'static str, &'static str> {
    BTreeMap::from([
        ("bare_terms", include_str!("../pack/facts/bare_terms.toml")),
        (
            "bracket_pairs",
            include_str!("../pack/facts/bracket_pairs.toml"),
        ),
        (
            "char_variants",
            include_str!("../pack/facts/char_variants.toml"),
        ),
        (
            "compat_chars",
            include_str!("../pack/facts/compat_chars.toml"),
        ),
        ("curly_pair", include_str!("../pack/facts/curly_pair.toml")),
        (
            "digit_attached",
            include_str!("../pack/facts/digit_attached.toml"),
        ),
        ("en_chars", include_str!("../pack/facts/en_chars.toml")),
        (
            "gloss_anchor",
            include_str!("../pack/facts/gloss_anchor.toml"),
        ),
        ("han_ranges", include_str!("../pack/facts/han_ranges.toml")),
        ("heteronyms", include_str!("../pack/facts/heteronyms.toml")),
        (
            "phonetic_charset",
            include_str!("../pack/facts/phonetic_charset.toml"),
        ),
        (
            "shared_math",
            include_str!("../pack/facts/shared_math.toml"),
        ),
        (
            "simplified_pairs",
            include_str!("../pack/facts/simplified_pairs.toml"),
        ),
        ("units", include_str!("../pack/facts/units.toml")),
        ("zh_chars", include_str!("../pack/facts/zh_chars.toml")),
    ])
}

#[allow(
    clippy::indexing_slicing,
    clippy::panic,
    reason = "表名是本文件常量字典的键，缺键即测试自身的装配缺陷，panic 即 fail fast"
)]
fn mappings(table: &str) -> BTreeMap<String, String> {
    #[derive(serde::Deserialize)]
    struct Fact {
        mappings: Option<BTreeMap<String, String>>,
    }
    let fact: Fact =
        toml::from_str(facts()[table]).unwrap_or_else(|error| panic!("{table}: {error}"));
    fact.mappings.unwrap_or_default()
}

#[derive(serde::Deserialize)]
struct Faces {
    faces: BTreeMap<String, String>,
}

#[allow(
    clippy::indexing_slicing,
    clippy::panic,
    reason = "表名是本文件常量字典的键，缺键即测试自身的装配缺陷，panic 即 fail fast"
)]
fn faces(table: &str) -> BTreeMap<String, String> {
    let fact: Faces =
        toml::from_str(facts()[table]).unwrap_or_else(|error| panic!("{table}: {error}"));
    fact.faces
}

#[test]
fn shipped_fact_tables_load_with_the_expected_counts() {
    let pack =
        gloss_plumb::pack::embedded().unwrap_or_else(|error| panic!("嵌入包必须装载：{error}"));
    assert_eq!(pack.sheets().brackets().len(), 2, "括号对底座随事实表就绪");
    let counted: [(&str, usize); 4] = [
        ("compat_chars", 664),
        ("char_variants", 14),
        ("heteronyms", 335),
        ("simplified_pairs", 3156),
    ];
    for (table, expected) in counted {
        assert_eq!(
            mappings(table).len(),
            expected,
            "{table} 条数与迁移核对值一致"
        );
    }
}

#[test]
fn shipped_term_tables_walk_without_hitting_a_cycle() {
    for table in [
        "bare_terms",
        "char_variants",
        "compat_chars",
        "heteronyms",
        "simplified_pairs",
    ] {
        let map = mappings(table);
        for start in map.keys() {
            let mut seen = std::collections::BTreeSet::new();
            let mut at = Some(start.clone());
            while let Some(current) = at {
                assert!(
                    seen.insert(current.clone()),
                    "{table} 的映射链在 {current:?} 成环"
                );
                at = map.get(&current).cloned();
            }
        }
    }
}

#[test]
fn units_symbols_ascend_without_repeats_and_keep_the_case_pairs() {
    #[derive(serde::Deserialize)]
    struct Units {
        symbols: Vec<String>,
    }
    let units: Units =
        toml::from_str(facts()["units"]).unwrap_or_else(|error| panic!("units: {error}"));
    let symbols = &units.symbols;
    assert_eq!(
        symbols.len(),
        57,
        "符号面 57 符：41 单位加 20 词头减 4 同形"
    );
    let mut sorted = symbols.clone();
    sorted.sort();
    assert_eq!(symbols, &sorted, "符号面按码点升序");
    sorted.dedup();
    assert_eq!(symbols.len(), sorted.len(), "符号面无重");
    for case in ["M", "m", "P", "p", "Y", "y", "Z", "z"] {
        assert!(
            symbols.contains(&case.to_owned()),
            "大小写词头对 {case:?} 必须都在场"
        );
    }
    for unit in ["kg", "min", "dB", "Ω", "℃", "′", "″", "µ"] {
        assert!(
            symbols.contains(&unit.to_owned()),
            "单位或词头符号 {unit:?} 在场"
        );
    }
}

#[test]
fn zh_char_face_carries_the_recalculated_forms_and_composes_the_allow_table() {
    let zh = faces("zh_chars");
    let math = faces("shared_math");
    let en = faces("en_chars");
    let zh_punct = &zh["punct"];
    for recalculated in ["～", "∶", "〈", "〉", "〔", "〕"] {
        assert!(
            zh_punct.contains(recalculated),
            "重算形态 {recalculated:?} 在中文标点面"
        );
    }
    for legacy in [
        "，", "。", "、", "；", "：", "？", "！", "“", "”", "‘", "’", "《", "》", "（", "）", "·",
        "／",
    ] {
        assert!(
            zh_punct.contains(legacy),
            "现行成员 {legacy:?} 留在中文标点面"
        );
    }
    assert_eq!(zh.len(), 1, "中文字符面只有标点集一面");
    let math_chars: Vec<char> = math["math"].chars().collect();
    assert_eq!(math_chars.len(), 13, "中性面 13 符");
    for symbol in &math_chars {
        assert!(
            !zh_punct.contains(*symbol),
            "中性面 {symbol:?} 与中文标点面不相交"
        );
        assert!(
            !en["punct"].contains(*symbol),
            "中性面 {symbol:?} 与西文标点面不相交"
        );
    }
    assert_eq!(
        zh_punct.chars().count() + math_chars.len(),
        36,
        "中文允许表为标点 23 符加中性面 13 符"
    );
}

#[test]
fn attached_faces_split_by_position_and_scene() {
    let attached = faces("digit_attached");
    let golden: [(&str, &str); 5] = [
        ("after_shared", "%‰°′″"),
        ("after_zh", "℃℉‱"),
        ("before_shared", "€£¥₩"),
        ("before_zh", "￥"),
        ("between", ".,-:"),
    ];
    for (name, expected) in golden {
        assert_eq!(
            attached.get(name).map(String::as_str),
            Some(expected),
            "附随面 {name:?} 与迁移源逐符号一致"
        );
    }
    assert_eq!(attached.len(), 5, "附随面五面齐");
}

#[test]
fn anchor_and_phonetic_faces_match_the_migrated_judgment_tables() {
    #[derive(serde::Deserialize)]
    struct CharSets {
        faces: BTreeMap<String, String>,
        runs: Option<Vec<String>>,
    }
    let anchor: CharSets = toml::from_str(facts()["gloss_anchor"])
        .unwrap_or_else(|error| panic!("gloss_anchor: {error}"));
    assert_eq!(anchor.faces["function_words"], "的是个", "虚词面逐字迁移");
    assert_eq!(
        anchor.runs,
        Some(vec!["目的".to_owned(), "标的".to_owned()]),
        "例外词表逐字迁移"
    );
    let phonetic: CharSets = toml::from_str(facts()["phonetic_charset"])
        .unwrap_or_else(|error| panic!("phonetic_charset: {error}"));
    let charset = &phonetic.faces["charset"];
    let ranges = [
        (0x41u32, 0x5A),
        (0x61, 0x7A),
        (0xC0, 0xFF),
        (0x100, 0x24F),
        (0x250, 0x2AF),
        (0x2B0, 0x2FF),
        (0x300, 0x36F),
    ];
    let rebuilt: String = ranges
        .iter()
        .flat_map(|&(start, end)| (start..=end).filter_map(char::from_u32))
        .chain("/[](). ,".chars())
        .collect();
    assert_eq!(charset, &rebuilt, "音标字符面与判定常量逐位展开一致");
}

#[test]
fn bare_terms_registry_keeps_the_word_with_its_reason() {
    assert_eq!(
        mappings("bare_terms"),
        BTreeMap::from([
            (
                "JSON".to_owned(),
                "JS 对象表示法译名不通行，通行写法即英文原词；2026-11 登记".to_owned()
            ),
            (
                "Wayland".to_owned(),
                "显示服务协议与其合成器家族名，无通行中文译名；2026-12-25 登记（Linux 移植批次）".to_owned()
            ),
            (
                "X11".to_owned(),
                "X 窗口系统第 11 版协议的通行写法即原词，无通行中文译名；2026-12-25 登记（Linux 移植批次）".to_owned()
            ),
            (
                "XWayland".to_owned(),
                "Wayland 会话承载 X11 客户端的兼容层名，无通行中文译名；2026-12-25 登记（Linux 移植批次）".to_owned()
            ),
        ])
    );
}

#[allow(
    clippy::panic,
    reason = "夹具装配失败即测试自身缺陷，panic 即 fail fast"
)]
fn char_set_pack(
    body: &str,
) -> Result<gloss_plumb::pack::CompiledPack, gloss_plumb::pack::PackError> {
    let sheets: [(&str, &str); 8] = [
        (
            "facts/han_ranges.toml",
            include_str!("../pack/facts/han_ranges.toml"),
        ),
        (
            "facts/curly_pair.toml",
            include_str!("../pack/facts/curly_pair.toml"),
        ),
        (
            "facts/bracket_pairs.toml",
            include_str!("../pack/facts/bracket_pairs.toml"),
        ),
        ("facts/units.toml", include_str!("../pack/facts/units.toml")),
        (
            "facts/bare_terms.toml",
            include_str!("../pack/facts/bare_terms.toml"),
        ),
        (
            "facts/sentence_finals.toml",
            include_str!("../pack/facts/sentence_finals.toml"),
        ),
        (
            "facts/dash_ellipsis.toml",
            include_str!("../pack/facts/dash_ellipsis.toml"),
        ),
        (
            "agents/repo-prose.md",
            include_str!("../pack/agents/repo-prose.md"),
        ),
    ];
    let mut files: Vec<(String, String)> = sheets
        .iter()
        .map(|(path, text)| ((*path).to_owned(), (*text).to_owned()))
        .collect();
    files.push(("facts/sample_sets.toml".to_owned(), body.to_owned()));
    let raw = RawPack::try_new(files).unwrap_or_else(|error| panic!("fixture: {error}"));
    load(raw)
}

#[test]
fn char_set_fact_tables_reject_empty_duplicate_and_stray_faces() {
    let legal =
        "kind = \"char_sets\"\n\n[meta]\nname = \"sample_sets\"\n\n[faces]\nmarks = \"′″\"\n";
    assert!(
        char_set_pack(legal).is_ok(),
        "合法的命名字符面随五张运行底座装载成功"
    );
    let missing = legal.replace("[faces]\nmarks = \"′″\"\n", "");
    let error = char_set_pack(&missing)
        .err()
        .unwrap_or_else(|| panic!("缺面与缺串的字符面表必须被拒绝"));
    assert_eq!(error.file, "facts/sample_sets.toml");
    assert_eq!(error.field, "faces");
    let duplicate = legal.replace("marks = \"′″\"", "marks = \"′″′\"");
    let error = char_set_pack(&duplicate)
        .err()
        .unwrap_or_else(|| panic!("重复符号的字符面必须被拒绝"));
    assert_eq!(error.file, "facts/sample_sets.toml");
    let stray = format!("{legal}[mappings]\n\"甲\" = \"乙\"\n");
    let error = char_set_pack(&stray)
        .err()
        .unwrap_or_else(|| panic!("带映射的字符面表必须被拒绝"));
    assert_eq!(error.field, "mappings");
    let empty_run = "kind = \"char_sets\"\n\n[meta]\nname = \"sample_sets\"\n\nruns = [\"  \"]\n";
    let error = char_set_pack(empty_run)
        .err()
        .unwrap_or_else(|| panic!("空白的串表必须被拒绝"));
    assert_eq!(error.field, "runs");
}
