//! 任务契约的结构支撑：容器切分（括号组按事实表括号对可嵌套、引文组按弯
//! 引号定界与直引号交替配对不嵌套的单趟栈式扫描）、句译括注成句的收尾判
//! （括号组直辖段扣除公式定界区后，末个非空白字符落在句末标点面）与原文
//! 重合比对用的正文合成（容器内容、公式定界区与外部区域之外的字符剔除定
//! 界符自身）。字符事实自规范包的已编译包取用：括号对与弯引号定界自字符
//! 归类底座，句末标点面自包的句末面；包缺席按有痕降级——弯引号定界落常
//! 量对（容器定界不落空），括号对与句末面落空（对应判定退空转），警告留
//! 痕不中断运行。违约记法与任务契约标签归审计件，本件只交结构判定。

use std::sync::OnceLock;

use crate::log::{thread, warn};

use super::document::FieldDocument;
use super::tables::TaskPolicy;

const FALLBACK_CURLY_QUOTES: (char, char) = ('“', '”'); // langspec:allow 容器定界降级兜底字符事实，非判罚实现私面——包缺席路径的常量对 // i18n:allow 容器定界字符事实，非界面文案——降级兜底对随包缺席的常量路径

pub(crate) struct Facts {
    pub(crate) curly: (char, char),
    pub(crate) brackets: &'static [(char, char)],
    pub(crate) finals: &'static [char],
    pub(crate) han: &'static [(u32, u32)],
}

pub(crate) fn facts() -> &'static Facts {
    static FACTS: OnceLock<Facts> = OnceLock::new();
    FACTS.get_or_init(|| match gloss_plumb::pack::embedded() {
        Ok(pack) => {
            let sheets = pack.sheets();
            Facts {
                curly: sheets.curly(),
                brackets: sheets.brackets(),
                finals: pack.sentence_finals(),
                han: sheets.han(),
            }
        }
        Err(error) => {
            warn!(
                thread = thread::TOKIO,
                error = %error,
                "embedded pack failed to load, contract character facts degrade to \
                 the fallback curly pair with empty bracket and sentence-final faces"
            );
            Facts {
                curly: FALLBACK_CURLY_QUOTES,
                brackets: &[],
                finals: &[],
                han: &[],
            }
        }
    })
}

pub(crate) struct Container {
    pub(crate) open: usize,
    pub(crate) close: usize,
    pub(crate) parent_open: Option<usize>,
    pub(crate) is_quote: bool,
}

pub(crate) struct Scan {
    pub(crate) containers: Vec<Container>,
}

enum Open {
    Paren(usize),
    Quote,
    Straight,
}

fn paren_pair_of(c: char, pairs: &[(char, char)]) -> Option<usize> {
    pairs.iter().position(|&(open, _)| open == c)
}

fn paren_close_of(c: char, pairs: &[(char, char)]) -> Option<usize> {
    pairs.iter().position(|&(_, close)| close == c)
}

pub(crate) fn scan_containers(
    chars: &[char],
    masked: &[bool],
    facts: &Facts,
    quotes_enabled: bool,
) -> Scan {
    let mut containers = Vec::new();
    let mut stack: Vec<(Open, usize)> = Vec::new();
    let (curly_open, curly_close) = facts.curly;
    for (index, (&c, &is_masked)) in chars.iter().zip(masked.iter()).enumerate() {
        if is_masked {
            continue;
        }
        if let Some(pair) = paren_pair_of(c, facts.brackets) {
            stack.push((Open::Paren(pair), index));
        } else if let Some(pair) = paren_close_of(c, facts.brackets) {
            close_container(
                &mut stack,
                &mut containers,
                index,
                |open| matches!(open, Open::Paren(p) if *p == pair),
            );
        } else if curly_open == c && quotes_enabled {
            stack.push((Open::Quote, index));
        } else if curly_close == c && quotes_enabled {
            close_container(&mut stack, &mut containers, index, |open| {
                matches!(open, Open::Quote)
            });
        } else if c == '"' && quotes_enabled {
            let closed = close_container(&mut stack, &mut containers, index, |open| {
                matches!(open, Open::Straight)
            });
            if !closed {
                stack.push((Open::Straight, index));
            }
        }
    }
    Scan { containers }
}

fn close_container(
    stack: &mut Vec<(Open, usize)>,
    containers: &mut Vec<Container>,
    close: usize,
    matches: impl Fn(&Open) -> bool,
) -> bool {
    let Some((open, open_at)) = stack.pop_if(|(open, _)| matches(open)) else {
        return false;
    };
    let parent_open = stack.last().map(|&(_, index)| index);
    containers.push(Container {
        open: open_at,
        close: close + 1,
        parent_open,
        is_quote: !matches!(open, Open::Paren(_)),
    });
    true
}

pub(crate) fn direct_ranges(
    containers: &[Container],
    container: &Container,
) -> Vec<(usize, usize)> {
    let mut children: Vec<(usize, usize)> = containers
        .iter()
        .filter(|other| other.parent_open == Some(container.open))
        .map(|other| (other.open, other.close))
        .collect();
    children.sort_unstable();
    let mut ranges = Vec::new();
    let mut cursor = container.open + 1;
    for (start, end) in children {
        if start > cursor {
            ranges.push((cursor, start));
        }
        cursor = cursor.max(end);
    }
    if container.close - 1 > cursor {
        ranges.push((cursor, container.close - 1));
    }
    ranges
}

pub(crate) fn subtract_math(
    ranges: &[(usize, usize)],
    math: &[(usize, usize)],
) -> Vec<(usize, usize)> {
    let mut out = Vec::with_capacity(ranges.len());
    for &(start, end) in ranges {
        let mut cursor = start;
        for &(m_start, m_end) in math {
            let (m_start, m_end) = (m_start.max(start), m_end.min(end));
            if m_start >= m_end {
                continue;
            }
            if m_start > cursor {
                out.push((cursor, m_start));
            }
            cursor = cursor.max(m_end);
        }
        if end > cursor {
            out.push((cursor, end));
        }
    }
    out
}

pub(crate) fn ends_with_sentence_final(
    chars: &[char],
    ranges: &[(usize, usize)],
    finals: &[char],
) -> bool {
    let last = ranges
        .iter()
        .rev()
        .flat_map(|&(start, end)| chars.iter().take(end).skip(start).rev())
        .find(|c| !c.is_whitespace())
        .copied();
    last.is_some_and(|c| finals.contains(&c))
}

pub(crate) fn overlap_body(
    task: &TaskPolicy,
    chars: &[char],
    document: &FieldDocument,
    contents: &[(usize, usize)],
) -> String {
    let facts = facts();
    let mut masked: Vec<(usize, usize)> = contents.to_vec();
    masked.extend(document.external.iter().copied());
    let ranges = body_ranges(chars.len(), &document.math, &masked);
    let mut out = String::new();
    for &(start, end) in &ranges {
        for &c in chars.iter().take(end).skip(start) {
            if is_delimiter(facts, task, c) {
                continue;
            }
            out.push(c);
        }
    }
    out
}

fn body_ranges(
    len: usize,
    math: &[(usize, usize)],
    containers: &[(usize, usize)],
) -> Vec<(usize, usize)> {
    let mut masked: Vec<(usize, usize)> = math
        .iter()
        .copied()
        .chain(containers.iter().copied())
        .collect();
    masked.sort_unstable();
    let mut ranges = Vec::new();
    let mut cursor = 0;
    for (start, end) in masked {
        if start > cursor {
            ranges.push((cursor, start));
        }
        cursor = cursor.max(end);
    }
    if len > cursor {
        ranges.push((cursor, len));
    }
    ranges
}

fn is_delimiter(facts: &Facts, task: &TaskPolicy, c: char) -> bool {
    let (curly_open, curly_close) = facts.curly;
    c == '$'
        || facts
            .brackets
            .iter()
            .any(|&(open, close)| c == open || c == close)
        || (task.quote_container && (c == curly_open || c == curly_close || c == '"'))
        || (task.markdown_allowed && c == '`')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Facts {
        Facts {
            curly: ('“', '”'),
            brackets: &[('（', '）'), ('(', ')')],
            finals: &['。', '！', '？', '.', '!', '?'],
            han: &[(0x4E00, 0x9FFF)],
        }
    }

    fn scan_of(raw: &str, quotes: bool) -> Scan {
        let chars: Vec<char> = raw.chars().collect();
        let mask = vec![false; chars.len()];
        scan_containers(&chars, &mask, &fixture(), quotes)
    }

    #[test]
    fn brackets_nest_and_quotes_pair_by_the_task_switch() {
        let scan = scan_of("外（中（内）层）层", true);
        assert_eq!(scan.containers.len(), 2, "nested brackets both scan");
        assert!(!scan.containers[1].is_quote && !scan.containers[0].is_quote);
        assert_eq!(scan.containers[1].parent_open, None);
        assert_eq!(scan.containers[0].parent_open, Some(1));

        let scan = scan_of("引语“你好”与直引号 \"源文\" 成对。", true);
        assert_eq!(scan.containers.len(), 2, "curly and straight quotes pair");
        assert!(scan.containers.iter().all(|c| c.is_quote));

        let scan = scan_of("引语“你好”在无引语任务不成容器。", false);
        assert!(
            scan.containers.is_empty(),
            "quotes off leaves no containers"
        );
    }

    #[test]
    fn halfwidth_pairs_form_containers_alongside_the_fullwidth_pair() {
        let scan = scan_of("(内)（外）", true);
        assert_eq!(
            scan.containers.len(),
            2,
            "halfwidth and fullwidth pairs both scan in one pass"
        );
        assert!(scan.containers.iter().all(|c| !c.is_quote));

        let scan = scan_of("外（中(内)层）层", true);
        assert_eq!(
            scan.containers.len(),
            2,
            "cross-pair nesting links the pair"
        );
        assert_eq!(scan.containers[1].parent_open, None);
        assert_eq!(
            scan.containers[0].parent_open,
            Some(1),
            "the halfwidth inner bracket parents to the fullwidth outer"
        );

        let scan = scan_of("(内)（外）", false);
        assert_eq!(
            scan.containers.len(),
            2,
            "brackets scan regardless of the quote switch"
        );
    }

    #[test]
    fn sentence_final_reads_the_last_visible_char_in_direct_ranges() {
        let chars: Vec<char> = "整句进括号（你好 there。）收尾。".chars().collect();
        let scan = scan_of("整句进括号（你好 there。）收尾。", true);
        let container = &scan.containers[0];
        let direct = subtract_math(&direct_ranges(&scan.containers, container), &[]);
        assert!(ends_with_sentence_final(&chars, &direct, fixture().finals));

        let chars: Vec<char> = "短语级括注（你好 there）放行。".chars().collect();
        let scan = scan_of("短语级括注（你好 there）放行。", true);
        let direct = subtract_math(&direct_ranges(&scan.containers, &scan.containers[0]), &[]);
        assert!(!ends_with_sentence_final(&chars, &direct, fixture().finals));
    }

    #[test]
    fn sentence_final_reads_halfwidth_bracket_direct_ranges() {
        let chars: Vec<char> = "括注(you there.)收尾。".chars().collect();
        let scan = scan_of("括注(you there.)收尾。", true);
        let direct = subtract_math(&direct_ranges(&scan.containers, &scan.containers[0]), &[]);
        assert!(
            ends_with_sentence_final(&chars, &direct, fixture().finals),
            "the halfwidth pair is a container and its interior closing final reads"
        );

        let chars: Vec<char> = "短语括注(you there)收尾。".chars().collect();
        let scan = scan_of("短语括注(you there)收尾。", true);
        let direct = subtract_math(&direct_ranges(&scan.containers, &scan.containers[0]), &[]);
        assert!(
            !ends_with_sentence_final(&chars, &direct, fixture().finals),
            "phrase-level halfwidth annotation without a final stays clean"
        );
    }

    #[test]
    fn overlap_body_excludes_containers_regions_and_delimiters() {
        let raw = "术语（serendipity）与 $O(n)$ 定界，\n“源文”在列。";
        let chars: Vec<char> = raw.chars().collect();
        let scan = scan_of(raw, true);
        let contents: Vec<(usize, usize)> = scan
            .containers
            .iter()
            .map(|container| (container.open + 1, container.close - 1))
            .collect();
        let document = FieldDocument {
            markdown_forbidden: false,
            math: vec![(10, 15)],
            external: vec![(10, 15)],
        };
        let task = TaskPolicy {
            markdown_allowed: false,
            quote_container: true,
        };
        let body = overlap_body(&task, &chars, &document, &contents);
        assert!(
            !body.contains("serendipity"),
            "container interior rides out"
        );
        assert!(!body.contains("O(n)"), "math region rides out");
        assert!(
            !body.contains('（') && !body.contains('“'),
            "delimiters ride out"
        );
        assert!(body.contains("术语") && body.contains("定界"));
    }

    #[test]
    fn overlap_body_excludes_halfwidth_container_interiors_and_delimiters() {
        let raw = "术语(serendipity)与（译文）收尾。";
        let chars: Vec<char> = raw.chars().collect();
        let scan = scan_of(raw, true);
        let contents: Vec<(usize, usize)> = scan
            .containers
            .iter()
            .map(|container| (container.open + 1, container.close - 1))
            .collect();
        let document = FieldDocument {
            markdown_forbidden: false,
            math: Vec::new(),
            external: Vec::new(),
        };
        let task = TaskPolicy {
            markdown_allowed: false,
            quote_container: true,
        };
        let body = overlap_body(&task, &chars, &document, &contents);
        assert!(
            !body.contains("serendipity") && !body.contains("译文"),
            "cross-target bracket interiors ride out: {body:?}"
        );
        assert!(
            !body.contains('(') && !body.contains('（'),
            "both pair delimiters ride out: {body:?}"
        );
        assert!(body.contains("术语") && body.contains("收尾"));
    }
}
