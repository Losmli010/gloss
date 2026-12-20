//! 要素序列谓词核：六种序列内谓词的纯函数，输入键值序列、输出越界要素的序
//! 位，区间折算归要素序列匹配器（sequence）。判据逐元素钉死，是性质“序列
//! 谓词”与证明骨架（predicate）的共同口径：重复——序位的编号向量与任一更
//! 早序位相同，首现不报；断档——序位（非首）的编号向量不是前一编号向量的紧
//! 后继，紧后继只有同长末段加一、加深且新增段全一、升层且所升段加一三形；
//! 回退——序位（非首）的编号向量按字典序小于前一条；越级——序位（非首）的
//! 层级比前一条深过一级；悬空——序位的键值与前后相邻两条都不同（孤立值，
//! 序列两端不判）；计数——键值相等的最长连续段段长不等于声明项数，段内全体
//! 放报。全函数、零输入输出、零浮点，末段与层级的加一都走防溢出的校验加法。

pub fn repeat_positions(vectors: &[&[u32]]) -> Vec<usize> {
    let mut out = Vec::new();
    for (index, vector) in vectors.iter().enumerate() {
        let twin = vectors
            .iter()
            .take(index)
            .any(|previous| previous == vector);
        if twin {
            out.push(index);
        }
    }
    out
}

pub fn gap_positions(vectors: &[&[u32]]) -> Vec<usize> {
    pair_positions(vectors, |previous, next| !is_successor(previous, next))
}

pub fn regress_positions(vectors: &[&[u32]]) -> Vec<usize> {
    pair_positions(vectors, |previous, next| next < previous)
}

fn pair_positions(vectors: &[&[u32]], breaks: fn(&[u32], &[u32]) -> bool) -> Vec<usize> {
    let mut out = Vec::new();
    for (index, pair) in vectors.windows(2).enumerate() {
        if let [previous, next] = pair
            && breaks(previous, next)
        {
            out.push(index + 1);
        }
    }
    out
}

pub fn skip_positions(levels: &[u32]) -> Vec<usize> {
    let mut out = Vec::new();
    for (index, pair) in levels.windows(2).enumerate() {
        if let [previous, next] = pair
            && previous
                .checked_add(1)
                .is_some_and(|ceiling| *next > ceiling)
        {
            out.push(index + 1);
        }
    }
    out
}

pub fn dangling_positions(values: &[u32]) -> Vec<usize> {
    let mut out = Vec::new();
    for (index, value) in values.iter().enumerate() {
        let behind = index
            .checked_sub(1)
            .and_then(|previous| values.get(previous))
            .is_some_and(|previous| previous != value);
        let ahead = values.get(index + 1).is_some_and(|next| next != value);
        if behind && ahead {
            out.push(index);
        }
    }
    out
}

pub fn count_positions(values: &[u32], expected: u32) -> Vec<usize> {
    let want = usize::try_from(expected);
    let mut out = Vec::new();
    let mut run_start = 0usize;
    let mut run_value = values.first().copied();
    for (index, &value) in values.iter().enumerate().skip(1) {
        if Some(value) != run_value {
            if want.is_ok_and(|size| index - run_start != size) {
                out.extend(run_start..index);
            }
            run_start = index;
            run_value = Some(value);
        }
    }
    if want.is_ok_and(|size| values.len() - run_start != size) {
        out.extend(run_start..values.len());
    }
    out
}

fn is_successor(previous: &[u32], next: &[u32]) -> bool {
    if next.len() == previous.len() {
        return increment_tail(previous, next);
    }
    if next.len() > previous.len() {
        return next.starts_with(previous)
            && next.iter().skip(previous.len()).all(|&value| value == 1);
    }
    previous
        .get(..next.len())
        .is_some_and(|raised_prefix| increment_tail(raised_prefix, next))
}

fn increment_tail(previous: &[u32], next: &[u32]) -> bool {
    match (previous.split_last(), next.split_last()) {
        (Some((last, head)), Some((next_last, next_head))) => {
            head == next_head
                && last
                    .checked_add(1)
                    .is_some_and(|incremented| *next_last == incremented)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vectors<'a>(rows: &[&'a [u32]]) -> Vec<&'a [u32]> {
        rows.to_vec()
    }

    #[test]
    fn repeat_reports_every_later_twin_and_spares_first_occurrences() {
        let rows = vectors(&[&[1, 2], &[2, 1], &[1, 2], &[1, 2]]);
        assert_eq!(repeat_positions(&rows), vec![2, 3]);
        assert!(repeat_positions(&vectors(&[&[1]])).is_empty());
        assert!(repeat_positions(&[]).is_empty());
    }

    #[test]
    fn gap_accepts_the_three_successor_forms_and_reports_the_rest() {
        let chain = vectors(&[&[2], &[2, 1], &[2, 1, 1], &[2, 1, 2], &[2, 2], &[3], &[5]]);
        assert_eq!(gap_positions(&chain), vec![6]);
        let same_depth = vectors(&[&[2, 3], &[2, 5]]);
        assert_eq!(gap_positions(&same_depth), vec![1]);
        assert_eq!(gap_positions(&vectors(&[&[9], &[1, 1]])), vec![1]);
    }

    #[test]
    fn regress_follows_lexicographic_order_across_depths() {
        let rows = vectors(&[&[2, 3], &[2], &[1, 9], &[2, 3]]);
        assert_eq!(regress_positions(&rows), vec![1, 2]);
        let prefix = vectors(&[&[2, 3], &[2, 3, 1]]);
        assert!(regress_positions(&prefix).is_empty());
        let equal = vectors(&[&[2, 3], &[2, 3]]);
        assert!(
            regress_positions(&equal).is_empty(),
            "equals do not regress"
        );
    }

    #[test]
    fn skip_reports_only_deeper_than_one_level() {
        let levels = [1, 2, 4, 3, 5];
        assert_eq!(skip_positions(&levels), vec![2, 4]);
        assert!(skip_positions(&[1]).is_empty());
        assert!(skip_positions(&[]).is_empty());
    }

    #[test]
    fn dangling_reports_isolated_values_but_never_at_the_ends() {
        let values = [1, 2, 1, 1, 3, 3];
        assert_eq!(dangling_positions(&values), vec![1]);
        assert!(
            dangling_positions(&[1, 2]).is_empty(),
            "both ends stay unjudged"
        );
        assert!(dangling_positions(&[5]).is_empty());
    }

    #[test]
    fn count_reports_whole_runs_whose_length_misses_the_declared_count() {
        let values = [1, 1, 1, 2, 2, 3, 3, 3];
        assert_eq!(count_positions(&values, 3), vec![3, 4]);
        assert_eq!(
            count_positions(&values, 2),
            vec![0, 1, 2, 5, 6, 7],
            "both runs miss the declared length two"
        );
        assert_eq!(
            count_positions(&values, 1),
            vec![0, 1, 2, 3, 4, 5, 6, 7],
            "every run misses the declared length one"
        );
        assert!(count_positions(&[], 3).is_empty());
    }

    #[test]
    fn successor_edges_stay_total_at_component_and_level_bounds() {
        let ceiling = [u32::MAX, 1];
        assert_eq!(
            skip_positions(&ceiling),
            Vec::<usize>::new(),
            "no level goes past the ceiling"
        );
        let top = vectors(&[&[u32::MAX], &[u32::MAX]]);
        assert_eq!(gap_positions(&top), vec![1]);
        let over = vectors(&[&[u32::MAX - 1], &[u32::MAX]]);
        assert_eq!(
            gap_positions(&over),
            Vec::<usize>::new(),
            "the tail increment still reads"
        );
    }
}

#[cfg(test)]
mod prop {
    #![allow(
        clippy::indexing_slicing,
        reason = "oracle 按序位切片是判据的直接转写，序位由枚举器给出恒在界内"
    )]

    use super::{
        count_positions, dangling_positions, gap_positions, regress_positions, repeat_positions,
        skip_positions,
    };
    use proptest::prelude::*;

    fn number_sequences() -> impl Strategy<Value = Vec<Vec<u32>>> {
        prop::collection::vec(prop::collection::vec(0u32..9, 1..4), 0..8)
    }

    fn level_runs() -> impl Strategy<Value = Vec<u32>> {
        prop::collection::vec(0u32..6, 0..16)
    }

    fn value_runs() -> impl Strategy<Value = Vec<u32>> {
        prop::collection::vec(0u32..4, 0..16)
    }

    mod oracle {
        pub(super) fn repeat(vectors: &[Vec<u32>]) -> Vec<usize> {
            let mut out = Vec::new();
            for index in 1..vectors.len() {
                if vectors[..index]
                    .iter()
                    .any(|previous| previous == &vectors[index])
                {
                    out.push(index);
                }
            }
            out
        }

        pub(super) fn successor(previous: &[u32], next: &[u32]) -> bool {
            if next.len() == previous.len() {
                let head_same = previous[..previous.len() - 1] == next[..next.len() - 1];
                return head_same && Some(previous[previous.len() - 1] + 1) == next.last().copied();
            }
            if next.len() > previous.len() {
                return next[..previous.len()] == *previous
                    && next[previous.len()..].iter().all(|&v| v == 1);
            }
            let head = &previous[..next.len()];
            let raised = previous[next.len() - 1] + 1;
            head[..next.len() - 1] == next[..next.len() - 1] && next[next.len() - 1] == raised
        }

        pub(super) fn gap(vectors: &[Vec<u32>]) -> Vec<usize> {
            (1..vectors.len())
                .filter(|&index| !successor(&vectors[index - 1], &vectors[index]))
                .collect()
        }

        pub(super) fn regress(vectors: &[Vec<u32>]) -> Vec<usize> {
            (1..vectors.len())
                .filter(|&index| vectors[index] < vectors[index - 1])
                .collect()
        }

        pub(super) fn skip(levels: &[u32]) -> Vec<usize> {
            (1..levels.len())
                .filter(|&index| levels[index] > levels[index - 1] + 1)
                .collect()
        }

        pub(super) fn dangling(values: &[u32]) -> Vec<usize> {
            (0..values.len())
                .filter(|&index| {
                    index > 0
                        && values[index - 1] != values[index]
                        && index + 1 < values.len()
                        && values[index + 1] != values[index]
                })
                .collect()
        }

        pub(super) fn count(values: &[u32], expected: u32) -> Vec<usize> {
            let mut out = Vec::new();
            let mut start = 0usize;
            for stop in 1..=values.len() {
                if stop == values.len() || values[stop] != values[start] {
                    if (stop - start) as u32 != expected {
                        out.extend(start..stop);
                    }
                    start = stop;
                }
            }
            out
        }
    }

    proptest! {
        #[test]
        fn repeat_positions_match_the_definition_on_random_number_vectors(
            rows in number_sequences(),
        ) {
            let slices: Vec<&[u32]> = rows.iter().map(|vector| vector.as_slice()).collect();
            prop_assert_eq!(repeat_positions(&slices), oracle::repeat(&rows));
        }

        #[test]
        fn gap_positions_match_the_definition_on_random_number_vectors(
            rows in number_sequences(),
        ) {
            let slices: Vec<&[u32]> = rows.iter().map(|vector| vector.as_slice()).collect();
            prop_assert_eq!(gap_positions(&slices), oracle::gap(&rows));
        }

        #[test]
        fn regress_positions_match_the_definition_on_random_number_vectors(
            rows in number_sequences(),
        ) {
            let slices: Vec<&[u32]> = rows.iter().map(|vector| vector.as_slice()).collect();
            prop_assert_eq!(regress_positions(&slices), oracle::regress(&rows));
        }

        #[test]
        fn skip_positions_match_the_definition_on_random_level_runs(levels in level_runs()) {
            prop_assert_eq!(skip_positions(&levels), oracle::skip(&levels));
        }

        #[test]
        fn dangling_positions_match_the_definition_on_random_value_runs(values in value_runs()) {
            prop_assert_eq!(dangling_positions(&values), oracle::dangling(&values));
        }

        #[test]
        fn count_positions_match_the_definition_on_random_value_runs(
            values in value_runs(),
            expected in 1u32..6,
        ) {
            prop_assert_eq!(count_positions(&values, expected), oracle::count(&values, expected));
        }
    }
}
