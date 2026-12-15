//! 组合预筛：一次扫描定出可能命中的规则，再逐条取跨度。触发表由全部匹配
//! 器的首字符集合并编译——按码位扫线，每段区间携带可能在该位起手的规则清单
//! ——不手写触发条件，手写的触发面一旦写窄就是静默漏判。全域触发的规则随
//! 扫描恒在场；扫描只做成员并集，命中集合是全量运行的可靠上界，等价性由性
//! 质测试对齐：预筛后运行与全量运行的命中逐位相同。

use super::firstset::FirstSet;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TriggerTable {
    intervals: Vec<(u32, u32, Vec<usize>)>,
    everywhere: Vec<usize>,
    rules: usize,
}

impl TriggerTable {
    pub fn build(firsts: &[&FirstSet]) -> Self {
        let rules = firsts.len();
        let mut spans: Vec<(u32, u32, usize)> = Vec::new();
        let mut everywhere: Vec<usize> = Vec::new();
        for (index, first) in firsts.iter().enumerate() {
            if first.is_any() {
                everywhere.push(index);
                continue;
            }
            for &(start, end) in first.ranges() {
                spans.push((start, end.saturating_add(1), index));
            }
        }
        spans.sort_unstable_by_key(|&(start, end, index)| (start, end, index));
        let mut bounds: Vec<u32> = spans
            .iter()
            .flat_map(|&(start, end, _)| [start, end])
            .collect();
        bounds.sort_unstable();
        bounds.dedup();
        let mut intervals: Vec<(u32, u32, Vec<usize>)> = Vec::new();
        let mut active: Vec<(u32, usize)> = Vec::new();
        let mut next = 0usize;
        for window in bounds.windows(2) {
            if let [low, high] = window {
                while let Some(&(start, end, index)) = spans.get(next) {
                    if start > *low {
                        break;
                    }
                    active.push((end, index));
                    next += 1;
                }
                active.retain(|&(end, _)| end > *low);
                if active.is_empty() {
                    continue;
                }
                let mut members: Vec<usize> = active.iter().map(|&(_, index)| index).collect();
                members.sort_unstable();
                members.dedup();
                intervals.push((*low, high.saturating_sub(1), members));
            }
        }
        Self {
            intervals,
            everywhere,
            rules,
        }
    }

    pub fn scan(&self, chars: &[char]) -> Vec<bool> {
        let mut marks = vec![false; self.rules];
        for &index in &self.everywhere {
            if let Some(mark) = marks.get_mut(index) {
                *mark = true;
            }
        }
        for ch in chars {
            let code = *ch as u32;
            let position = self
                .intervals
                .partition_point(|&(start, _, _)| start <= code);
            if position == 0 {
                continue;
            }
            let (start, end, members) = match self.intervals.get(position - 1) {
                Some(interval) => interval,
                None => continue,
            };
            if *start <= code && code <= *end {
                for &index in members {
                    if let Some(mark) = marks.get_mut(index) {
                        *mark = true;
                    }
                }
            }
        }
        marks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(pattern: &str) -> FirstSet {
        let hir = regex_syntax::parse(pattern)
            .unwrap_or_else(|error| panic!("fixture pattern must parse: {error}"));
        FirstSet::of_pattern(&hir)
    }

    fn marked(table: &TriggerTable, raw: &str) -> Vec<usize> {
        let chars: Vec<char> = raw.chars().collect();
        table
            .scan(&chars)
            .iter()
            .enumerate()
            .filter(|(_, mark)| **mark)
            .map(|(index, _)| index)
            .collect()
    }

    fn per_window_reference(firsts: &[&FirstSet]) -> Vec<(u32, u32, Vec<usize>)> {
        let mut spans: Vec<(u32, u32, usize)> = Vec::new();
        for (index, first) in firsts.iter().enumerate() {
            for &(start, end) in first.ranges() {
                spans.push((start, end.saturating_add(1), index));
            }
        }
        let mut bounds: Vec<u32> = spans
            .iter()
            .flat_map(|&(start, end, _)| [start, end])
            .collect();
        bounds.sort_unstable();
        bounds.dedup();
        let mut expected: Vec<(u32, u32, Vec<usize>)> = Vec::new();
        for window in bounds.windows(2) {
            if let [low, high] = window {
                let mut members: Vec<usize> = spans
                    .iter()
                    .filter(|&&(start, end, _)| start <= *low && *low < end)
                    .map(|&(_, _, index)| index)
                    .collect();
                members.sort_unstable();
                members.dedup();
                if !members.is_empty() {
                    expected.push((*low, high.saturating_sub(1), members));
                }
            }
        }
        expected
    }

    #[test]
    fn swept_build_matches_the_per_window_reference_on_wide_scattered_ranges() {
        let wide: Vec<char> = (0..400u32)
            .flat_map(|step| {
                [
                    0x4E00 + step * 5,
                    0x4E00 + step * 5 + 1,
                    0x4E00 + step * 5 + 2,
                ]
            })
            .filter_map(char::from_u32)
            .collect();
        let first_wide = FirstSet::from_chars(wide.iter().copied());
        let wide_ranges = first_wide.ranges().len();
        assert!(
            wide_ranges >= 200,
            "the fixture must be a wide scattered set, got {wide_ranges} ranges"
        );
        let first_sparse = set("[\u{4E00}\u{4E10}\u{9FFF}]");
        let first_latin = set("[a-z]");
        let firsts = vec![&first_wide, &first_sparse, &first_latin];
        let swept = TriggerTable::build(firsts.as_slice());
        assert_eq!(swept.intervals, per_window_reference(firsts.as_slice()));
        assert_eq!(
            marked(&swept, "a\u{4E05}b\u{9FFF}"),
            vec![0, 1, 2],
            "the swept table marks the same rules on probe text"
        );
    }

    #[test]
    fn trigger_table_marks_rules_by_first_char_intervals() {
        let firsts = [set("ab"), set("xy"), set("[0-9]")];
        let table = TriggerTable::build(firsts.iter().collect::<Vec<_>>().as_slice());
        assert_eq!(marked(&table, "xay9b"), vec![0, 1, 2]);
        assert_eq!(marked(&table, "中"), Vec::<usize>::new());
        assert_eq!(marked(&table, ""), Vec::<usize>::new());
    }

    #[test]
    fn anywhere_rules_stay_marked_on_every_text() {
        let firsts = [set("ab"), set("a*"), FirstSet::from_chars(['中'])];
        let table = TriggerTable::build(firsts.iter().collect::<Vec<_>>().as_slice());
        assert_eq!(
            marked(&table, "中"),
            vec![1, 2],
            "the empty-able pattern marks everywhere and the han key reads its own rule"
        );
        assert_eq!(marked(&table, "b"), vec![1]);
        assert_eq!(marked(&table, ""), vec![1]);
    }

    #[test]
    fn overlapping_first_chars_share_one_interval() {
        let firsts = [set("ab"), set("ac|cb"), set("cb")];
        let table = TriggerTable::build(firsts.iter().collect::<Vec<_>>().as_slice());
        assert_eq!(table.intervals.len(), 2);
        assert_eq!(
            table.intervals[0].2,
            vec![0, 1],
            "a is shared by both rules"
        );
        assert_eq!(
            table.intervals[1].2,
            vec![1, 2],
            "c is shared by the alternation and the last rule"
        );
    }
}
