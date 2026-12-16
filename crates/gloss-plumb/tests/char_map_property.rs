//! 逐字符归一性质的持续集成测试（第一层，进程内）：嵌入包内产出面为字符表
//! 且不带句末补空格的每条规则（现库三件——兼容汉字、异体字、繁体字形）单
//! 规则闭环跑任意偏置文本，断言终稿与原文等长且逐位保持原字或按表换字——
//! 规则声明避让的区（如码片区）内保留原字是避让语义的既定行为，归入保持原
//! 字一支；表外字符位不动，表内位换到链上不动点。句末补空格会改变长度，携
//! 带该细则的规则（现库一件）不进本性质，其行为由规则自带用例锁定。性质按
//! 设计 8.3 登记；落位在测试目标而非所属文件的性质模块，缘由是层次约束——
//! 闭环层不得引用装载边界，引擎行允许面不含装载边界一层，嵌入包须从测试目
//! 标进，与规则自带用例的目标同址。

use std::collections::BTreeMap;

use gloss_plumb::engine::rule::{Budget, CompiledEmit};
use gloss_plumb::engine::{DEFAULT_MAX_ROUNDS, Engine, Field, Selection, TargetLang};
use gloss_plumb::pack;
use proptest::prelude::*;

fn char_map_face(map: &CompiledEmit) -> Option<&BTreeMap<char, char>> {
    match map {
        CompiledEmit::CharMap {
            map,
            pad_after: pads,
        } if pads.is_empty() => Some(map),
        _ => None,
    }
}

fn chain_fixed_point(map: &BTreeMap<char, char>, start: char) -> char {
    let mut current = start;
    for _ in 0..8 {
        let Some(next) = map.get(&current) else {
            break;
        };
        if *next == current {
            break;
        }
        current = *next;
    }
    current
}

fn arbitrary_text() -> impl Strategy<Value = String> {
    prop::collection::vec(
        prop_oneof![
            6 => prop::char::range('一', '九'),
            3 => Just('頭'),
            3 => Just('長'),
            3 => Just('這'),
            3 => Just('裏'),
            3 => Just('畫'),
            1 => prop::char::any(),
            4 => prop::char::range('a', 'z'),
            2 => prop::char::range('0', '9'),
            2 => Just('，'),
            1 => Just(' '),
        ],
        0..48,
    )
    .prop_map(|chars| chars.into_iter().collect())
}

proptest! {
    #[test]
    fn char_map_rules_change_only_mapped_positions(text in arbitrary_text()) {
        let pack = pack::embedded().unwrap_or_else(|error| panic!("嵌入包必须装载：{error}"));
        let engine = Engine::new(pack.rules(), pack.profiles(), pack.sheets());
        let budget = Budget {
            max_rounds: DEFAULT_MAX_ROUNDS,
            max_chars: None,
        };
        let char_rules: Vec<_> = pack
            .rules()
            .iter()
            .filter(|rule| char_map_face(&rule.emit).is_some())
            .collect();
        assert!(
            char_rules.len() >= 3,
            "字符表规则应至少三件（兼容汉字、异体字、繁体字形），实得 {}",
            char_rules.len()
        );
        for compiled in char_rules {
            let enabled = [compiled.rule.id().clone()];
            let lang = *compiled.rule.targets().first().unwrap_or(&TargetLang::Zh);
            let sel = Selection::field(lang, &enabled, &[], None);
            let outcome = engine
                .normalize(&Field::plain(&text), &sel, budget)
                .unwrap_or_else(|error| panic!("逐字符归一运行失败：{error}"));
            let before: Vec<char> = text.chars().collect();
            let after = outcome.text();
            prop_assert_eq!(
                before.len(),
                after.len(),
                "{} 的逐字符归一不得改变长度",
                compiled.rule.id().as_str()
            );
            let map = char_map_face(&compiled.emit)
                .unwrap_or_else(|| panic!("筛选面保证此处必为字符表：{}", compiled.rule.id().as_str()));
            for (position, (old, new)) in before.iter().zip(after.iter()).enumerate() {
                let converted = chain_fixed_point(map, *old);
                prop_assert!(
                    *new == *old || *new == converted,
                    "{} 在第 {} 位只许保持原字或按表换字（避让区内保留是规则声明的行为）：\
                     原字 {:?} 终稿 {:?} 表终 {:?}",
                    compiled.rule.id().as_str(),
                    position,
                    *old,
                    *new,
                    converted
                );
            }
        }
    }
}
