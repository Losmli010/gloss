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
                spans.push((start, end, index));
            }
        }
        let mut bounds: Vec<u32> = spans
            .iter()
            .flat_map(|&(start, end, _)| [start, end.saturating_add(1)])
            .collect();
        bounds.sort_unstable();
        bounds.dedup();
        let mut intervals: Vec<(u32, u32, Vec<usize>)> = Vec::new();
        for window in bounds.windows(2) {
            if let [low, high] = window {
                let probe = *low;
                let mut members: Vec<usize> = spans
                    .iter()
                    .filter(|&&(start, end, _)| start <= probe && probe <= end)
                    .map(|&(_, _, index)| index)
                    .collect();
                members.sort_unstable();
                members.dedup();
                if !members.is_empty() {
                    intervals.push((*low, high.saturating_sub(1), members));
                }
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
