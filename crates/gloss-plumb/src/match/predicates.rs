//! 要素序列谓词核：六种序列内谓词的纯函数，输入键值序列、输出越界要素的序
//! 位，区间折算归要素序列匹配器（sequence）。判据逐元素钉死，是性质“序列
//! 谓词”与证明骨架（predicate）的共同口径：重复——序位的编号向量与任一更
//! 早序位相同，首现不报；断档——序位的编号向量以尾段计，后文存在尾段加二的
//! 同父向量、而尾段加一与自身都不再出现（缺号集合判据，工作包 7.3 按规则注
//! 册语义从相邻比较改为顺序集合判，判型互斥：缺号在后文出现即让位回退，锚号
//! 在后文重复即让位重号；尾段枚举上限八）；回退——序位之后存在同父同长的更
//! 小尾段向量（工作包 7.3 同批改为顺序集合判）；越级——序位（非首）的层级
//! 比前一条深过一级；悬空——序位的键值与前后相邻两条都不同（孤立值，序列两
//! 端不判）；计数——键值相等的最长连续段段长不等于声明项数，段内全体放报。
//! 全函数、零输入输出、零浮点，末段与层级的加一都走防溢出的校验加法。

pub(crate) const TAIL_CEILING: u32 = 8;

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
    let mut out = Vec::new();
    for (index, vector) in vectors.iter().enumerate() {
        if gap_at(vectors, index, vector) {
            out.push(index);
        }
    }
    out
}

fn gap_at(vectors: &[&[u32]], index: usize, vector: &[u32]) -> bool {
    let Some((tail, parent)) = vector.split_last() else {
        return false;
    };
    let tail = *tail;
    if tail == 0 || tail > TAIL_CEILING {
        return false;
    }
    let mut missing = false;
    let mut evidence = false;
    for later in vectors.iter().skip(index + 1) {
        if *later == vector {
            return false;
        }
        match successor_of(parent, tail, later) {
            Successor::Next => missing = true,
            Successor::OverNext => evidence = true,
            Successor::Neither => {}
        }
    }
    evidence && !missing
}

enum Successor {
    Next,
    OverNext,
    Neither,
}

fn successor_of(parent: &[u32], tail: u32, later: &[u32]) -> Successor {
    let Some((later_tail, later_parent)) = later.split_last() else {
        return Successor::Neither;
    };
    if later_parent != parent {
        return Successor::Neither;
    }
    let later_tail = *later_tail;
    if tail.checked_add(1).is_some_and(|next| later_tail == next) {
        return Successor::Next;
    }
    if tail.checked_add(2).is_some_and(|next| later_tail == next) {
        return Successor::OverNext;
    }
    Successor::Neither
}

pub fn regress_positions(vectors: &[&[u32]]) -> Vec<usize> {
    let mut out = Vec::new();
    for (index, vector) in vectors.iter().enumerate() {
        let Some((tail, parent)) = vector.split_last() else {
            continue;
        };
        let tail = *tail;
        if tail == 0 || tail > TAIL_CEILING {
            continue;
        }
        let smaller = vectors.iter().skip(index + 1).any(|later| {
            later.len() == vector.len()
                && later.starts_with(parent)
                && later.last().is_some_and(|&later_tail| later_tail < tail)
        });
        if smaller {
            out.push(index);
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
        assert_eq!(
            gap_positions(&chain),
            vec![5],
            "the set semantics report at the anchor row, not the following one"
        );
        let same_depth = vectors(&[&[2, 3], &[2, 5]]);
        assert_eq!(
            gap_positions(&same_depth),
            vec![0],
            "the anchor carries the report under the set semantics"
        );
        let mixed = vectors(&[&[2, 1], &[2, 3], &[2, 2]]);
        assert!(
            gap_positions(&mixed).is_empty(),
            "the missing number reappears later, the gap defers to the regress face"
        );
        let repeated = vectors(&[&[2, 1], &[2, 1], &[2, 3]]);
        assert_eq!(
            gap_positions(&repeated),
            vec![1],
            "the anchor with a later twin defers to the repeat face; the twin still carries the gap"
        );
        assert!(
            gap_positions(&vectors(&[&[2, 9], &[2, 11]])).is_empty(),
            "tails beyond the enumeration ceiling stay unjudged"
        );
    }

    #[test]
    fn regress_reports_anchors_with_a_smaller_same_parent_tail_later() {
        let rows = vectors(&[&[2, 3], &[2, 1], &[2]]);
        assert_eq!(regress_positions(&rows), vec![0]);
        let deeper = vectors(&[&[2, 3], &[2, 3, 1]]);
        assert!(
            regress_positions(&deeper).is_empty(),
            "deepening is not a regress"
        );
        let equal = vectors(&[&[2, 3], &[2, 3]]);
        assert!(
            regress_positions(&equal).is_empty(),
            "equals do not regress"
        );
        let shifted_parent = vectors(&[&[2, 3], &[1, 9]]);
        assert!(
            regress_positions(&shifted_parent).is_empty(),
            "a different parent is another series, not a regress"
        );
        let tail = vectors(&[&[2, 9], &[2, 1]]);
        assert!(
            regress_positions(&tail).is_empty(),
            "anchors beyond the enumeration ceiling stay unjudged"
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
        assert_eq!(
            gap_positions(&top),
            Vec::<usize>::new(),
            "tails beyond the enumeration ceiling stay unjudged"
        );
        let over = vectors(&[&[u32::MAX - 1], &[u32::MAX]]);
        assert_eq!(
            gap_positions(&over),
            Vec::<usize>::new(),
            "the tail increment still reads"
        );
        let wide = vectors(&[&[u32::MAX, 1], &[u32::MAX, 3]]);
        assert_eq!(
            gap_positions(&wide),
            vec![0],
            "multi-segment parents judge inside the vector domain, no component overflow"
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

        pub(super) fn gap(vectors: &[Vec<u32>]) -> Vec<usize> {
            (0..vectors.len())
                .filter(|index| gap_at(vectors, *index))
                .collect()
        }

        fn gap_at(vectors: &[Vec<u32>], index: usize) -> bool {
            let vector = &vectors[index];
            let (tail, parent) = match vector.split_last() {
                Some(split) => split,
                None => return false,
            };
            let tail = *tail;
            if tail == 0 || tail > 8 {
                return false;
            }
            let mut missing = false;
            let mut evidence = false;
            for later in &vectors[index + 1..] {
                if later == vector {
                    return false;
                }
                let Some((later_tail, later_parent)) = later.split_last() else {
                    continue;
                };
                if later_parent != parent {
                    continue;
                }
                if *later_tail == tail.saturating_add(1) {
                    missing = true;
                }
                if *later_tail == tail.saturating_add(2) {
                    evidence = true;
                }
            }
            evidence && !missing
        }

        pub(super) fn regress(vectors: &[Vec<u32>]) -> Vec<usize> {
            (0..vectors.len())
                .filter(|index| regress_at(vectors, *index))
                .collect()
        }

        fn regress_at(vectors: &[Vec<u32>], index: usize) -> bool {
            let vector = &vectors[index];
            let (tail, parent) = match vector.split_last() {
                Some(split) => split,
                None => return false,
            };
            let tail = *tail;
            if tail == 0 || tail > 8 {
                return false;
            }
            vectors[index + 1..].iter().any(|later| {
                later.len() == vector.len()
                    && later.starts_with(parent)
                    && later.last().is_some_and(|&later_tail| later_tail < tail)
            })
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
