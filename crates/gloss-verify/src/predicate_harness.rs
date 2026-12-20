//! 要素序列“重复”谓词的选择性证明（Kani）：被证对象就是匹配层谓词核的重
//! 复判定函数本体，函数经匹配层重导出公开（repeat_positions），零输入输出、
//! 零外部函数接口、零锁、零浮点、零异步。性质：不超过六条编号向量的序列
//! 上，凡被判为重复的序位，序列更早处确有同值向量——报出的每一对都指向真
//! 实重复；反向的完备性（同值必报）由性质测试的判定口径对拍锁定。向量个数
//! 与分量取值设界以压解界代价，界内取值任意；域界与取舍见本文件对应的记
//! 录。

use gloss_plumb::r#match::repeat_positions;

const MAX_ELEMENTS: usize = 6;
const COMPONENTS: usize = 2;
const COMPONENT_CAP: u32 = 3;

#[kani::proof]
#[kani::unwind(12)]
fn every_element_reported_as_repeat_carries_an_earlier_identical_number_vector() {
    let count: usize = kani::any();
    kani::assume((1..=MAX_ELEMENTS).contains(&count));
    let mut vectors = [[0u32; COMPONENTS]; MAX_ELEMENTS];
    for row in vectors.iter_mut().take(count) {
        for slot in 0..COMPONENTS {
            let value: u32 = kani::any();
            kani::assume(value <= COMPONENT_CAP);
            row[slot] = value;
        }
    }
    let slices: Vec<&[u32]> = vectors
        .iter()
        .take(count)
        .map(|row| row.as_slice())
        .collect();
    let reported = repeat_positions(&slices);
    for index in reported {
        let twin = slices
            .iter()
            .take(index)
            .any(|previous| previous == &slices[index]);
        kani::assert(
            twin,
            "a position reported as repeat has an earlier identical number vector",
        );
    }
}
