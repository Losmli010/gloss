//! 调度加权最优的选择性证明（Kani）：被证对象就是裁决层的调度选择函数本
//! 体（公开导出的调度面——区间加整数权重的选择函数），函数零输入输出、
//! 零外部函数接口、零锁、零浮点、零异步。性质：任意不超过四条的非空区间
//! 与任意整数权重下，被选区间自身互不相交，且所选总权重不低于任一互不相
//! 交的子集——子集由非确定布尔逐条挑出，相交的组合由假设剪去；权重以六
//! 十四位整数累计，与生产路径同口径。区间坐标设界以压解界代价，界内取值
//! 任意；域界与取舍见本文件对应的记录。

use gloss_plumb::core::span::Span;
use gloss_plumb::solve::schedule::{Entry, max_weight_disjoint};

const MAX_INTERVALS: usize = 4;
const COORDINATE_CAP: usize = 64;

#[kani::proof]
#[kani::unwind(10)]
fn scheduled_selection_total_weight_is_never_below_any_disjoint_subset() {
    let count: usize = kani::any();
    kani::assume((1..=MAX_INTERVALS).contains(&count));

    let mut entries: Vec<Entry> = Vec::new();
    let mut spans: Vec<Span> = Vec::new();
    for _ in 0..count {
        let start: usize = kani::any();
        let len: usize = kani::any();
        kani::assume(len >= 1 && len <= COORDINATE_CAP && start <= COORDINATE_CAP);
        if let Ok(span) = Span::new(start, start + len) {
            let weight: u32 = kani::any();
            entries.push(Entry { span, weight });
            spans.push(span);
        }
    }

    let mut taken = [false; MAX_INTERVALS];
    for slot in 0..count {
        taken[slot] = kani::any();
    }
    for first in 0..count {
        for second in 0..count {
            if first != second && taken[first] && taken[second] {
                kani::assume(!spans[first].intersects(&spans[second]));
            }
        }
    }

    let chosen = max_weight_disjoint(&entries);

    let chosen_weight: u64 = chosen
        .iter()
        .map(|index| u64::from(entries[*index].weight))
        .sum();
    let taken_weight: u64 = (0..count)
        .filter(|slot| taken[*slot])
        .map(|slot| u64::from(entries[slot].weight))
        .sum();

    for first in 0..chosen.len() {
        for second in first + 1..chosen.len() {
            kani::assert(
                !entries[chosen[first]]
                    .span
                    .intersects(&entries[chosen[second]].span),
                "the selected intervals must be pairwise disjoint",
            );
        }
    }
    kani::assert(
        chosen_weight >= taken_weight,
        "the selected total weight is never below any disjoint subset",
    );
}
