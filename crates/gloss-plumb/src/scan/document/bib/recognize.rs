//! 常量行带放行注记（langspec:allow）。

use super::marker::scan_entry_marker;
use super::marks::{
    bare_year_at, contains_type_marker, contains_url, contains_year, is_han, search_url,
    search_year_year_end, spaced_starts_with, starts_with_str, strip_span,
};

const COMMON_SURNAMES: &str = "王李张刘陈杨黄赵吴周徐孙马朱胡郭何高林罗郑梁谢宋唐许韩冯邓曹彭曾肖田董袁潘于蒋蔡余杜叶程苏魏吕丁任沈姚卢姜崔钟谭陆汪范金石廖贾夏韦付方白邹孟熊秦邱江尹薛闫段雷侯龙史陶黎贺顾毛郝龚邵万钱严覃武戴莫孔向汤常温康施文牛樊葛邢安齐易乔伍庞颜倪庄聂章鲁岳翟殷詹申欧耿关兰焦俞左柳甘祝包宁尚符舒阮柯纪梅童凌毕单季裴霍涂成苗谷盛曲翁冉骆蓝路游辛靳管柴蒙鲍华喻祁蒲房滕屈饶解牟艾尤阳时穆农司卓古吉缪简车项连芦麦褚娄窦戚岑景党宫费卜冷晏席卫米柏宗瞿桂全佟应臧闵苟邬边卞姬师和仇栾隋商刁沙荣巫寇桑郎甄丛仲虞敖巩明佘池查麻苑迟邝封谈匡鞠惠荆乐冀郁胥南班储栗燕楚鄢劳谌奚皮粟冼蔺楼闻厉伊仝区郜海阚花权强帅屠豆朴盖练廉禹井祖漆巴丰支卿狄计索宣晋相初门云容敬来扈晁芮都普阙浦戈伏鹿薄邸雍辜羊乌母裘修邰赫杭况宿鲜印逯隆茹诸战慕危玉银亢嵇公哈湛宾戎勾茅利於呼居揭干但尉冶斯元束檀衣信展阴昝智幸奉植衡富尧闭由"; // langspec:allow 常见单姓表，文献结构判据常量

const COMPOUND_SURNAMES: &[&str] = &[
    "欧阳", "太史", "端木", "上官", "司马", "东方", "独孤", "南宫", "万俟", "闻人", "夏侯",
    "诸葛", // langspec:allow 文献结构判据常量
    "尉迟", "公羊", "赫连", "澹台", "皇甫", "宗政", "濮阳", "公冶", "太叔", "申屠", "公孙",
    "慕容", // langspec:allow 文献结构判据常量
    "仲孙", "钟离", "长孙", "宇文", "司徒", "鲜于", "司空", "闾丘", "子车", "亓官", "司寇",
    "巫马", // langspec:allow 文献结构判据常量
    "公西", "颛孙", "壤驷", "公良", "漆雕", "乐正", "宰父", "谷梁", "拓跋", "夹谷", "轩辕",
    "令狐", // langspec:allow 文献结构判据常量
    "段干", "百里", "呼延", "东郭", "南门", "羊舌", "微生", "梁丘", "左丘", "西门", "第五",
    "南荣", // langspec:allow 文献结构判据常量
    "东里", "仲长", "即墨", "达奚", "褚师", // langspec:allow 文献结构判据常量
]; // langspec:allow 复姓表，文献结构判据常量

const TITLE_LIKE_PUNCT: &str = "，、；：·“”‘’《》〈〉（）【】「」『』—…！？,.;:!?()[]-"; // langspec:allow 题名性标点表，文献结构判据常量

const PROSE_LEADS: &[&str] = &[
    "注",       // langspec:allow 文献结构判据常量
    "说明",     // langspec:allow 文献结构判据常量
    "资料来源", // langspec:allow 文献结构判据常量
    "数据来源", // langspec:allow 文献结构判据常量
    "备注",     // langspec:allow 文献结构判据常量
    "按",       // langspec:allow 文献结构判据常量
    "以下",     // langspec:allow 文献结构判据常量
    "上述",     // langspec:allow 文献结构判据常量
    "其中",     // langspec:allow 文献结构判据常量
    "附注",     // langspec:allow 文献结构判据常量
    "参见",     // langspec:allow 文献结构判据常量
]; // langspec:allow 说明引导词表，文献结构判据常量

const PROSE_SENTENCE_LEADS: &[&str] = &[
    "本文",   // langspec:allow 文献结构判据常量
    "笔者",   // langspec:allow 文献结构判据常量
    "我们",   // langspec:allow 文献结构判据常量
    "作者",   // langspec:allow 文献结构判据常量
    "本章",   // langspec:allow 文献结构判据常量
    "本节",   // langspec:allow 文献结构判据常量
    "据统计", // langspec:allow 文献结构判据常量
    "例如",   // langspec:allow 文献结构判据常量
    "其中",   // langspec:allow 文献结构判据常量
    "此外",   // langspec:allow 文献结构判据常量
    "同时",   // langspec:allow 文献结构判据常量
    "因此",   // langspec:allow 文献结构判据常量
    "所以",   // langspec:allow 文献结构判据常量
    "但是",   // langspec:allow 文献结构判据记号，体例记号
    "然而",   // langspec:allow 文献结构判据常量
    "该文",   // langspec:allow 文献结构判据常量
    "该研究", // langspec:allow 文献结构判据常量
]; // langspec:allow 说明主语词表，文献结构判据常量

fn is_cjk_name_shape(chars: &[char]) -> bool {
    (2..=4).contains(&chars.len()) && chars.iter().all(|c| is_han(*c) || *c == '·') // langspec:allow 姓名间隔号，体例记号
}

pub(super) fn looks_personal_name(text: &[char]) -> bool {
    let s = strip_span(text);
    if !is_cjk_name_shape(s) {
        return false;
    }
    let compound: String = s.get(..2.min(s.len())).unwrap_or(&[]).iter().collect();
    if COMPOUND_SURNAMES.contains(&compound.as_str()) {
        return true;
    }
    (s.len() == 2 || s.len() == 3) && s.first().is_some_and(|c| COMMON_SURNAMES.contains(*c))
}

pub(super) fn looks_chinese_author(text: &[char]) -> bool {
    let mut s = strip_span(text);
    if s.last() == Some(&'等') {
        // langspec:allow 名单等字收尾，体例记号
        let mut trimmed = s.len() - 1;
        while trimmed > 0 && s.get(trimmed - 1).is_some_and(|c| c.is_whitespace()) {
            trimmed -= 1;
        }
        s = s.get(..trimmed).unwrap_or(&[]);
    }
    let mut parts: Vec<&[char]> = Vec::new();
    let mut start = 0usize;
    for (at, c) in s.iter().enumerate() {
        if matches!(c, ',' | '，' | '、') {
            // langspec:allow 名单分隔符，体例记号
            parts.push(s.get(start..at).unwrap_or(&[]));
            start = at + 1;
        }
    }
    parts.push(s.get(start..).unwrap_or(&[]));
    let parts: Vec<&[char]> = parts
        .into_iter()
        .map(strip_span)
        .filter(|part| !part.is_empty())
        .collect();
    !parts.is_empty() && parts.iter().all(|part| looks_personal_name(part))
}

pub(super) fn looks_corporate_author(text: &[char]) -> bool {
    const SUFFIXES: &[&str] = &[
        "委员会",
        "标准", // langspec:allow 文献结构判据记号，体例记号
        "协会",
        "学会",
        "大学",
        "学院",
        "研究院",
        "研究所",
        "出版社",
        "公司",
        "政府",
        "部",
        "局",
        "厅",
        "署",
        "中心",
        "集团",
        "银行",
        "医院",
        "中华人民共和国",
    ]; // langspec:allow 团体著者后缀表，文献结构判据常量
    let tail = strip_trailing_ws(strip_span(text));
    SUFFIXES.iter().any(|suffix| ends_with_word(tail, suffix))
}

fn ends_with_word(tail: &[char], word: &str) -> bool {
    let len = word.chars().count();
    tail.len() >= len && starts_with_str(tail.get(tail.len() - len..).unwrap_or(&[]), word)
}

fn strip_trailing_ws(chars: &[char]) -> &[char] {
    let tail = chars
        .iter()
        .rposition(|c| !c.is_whitespace())
        .map_or(0, |at| at + 1);
    chars.get(..tail).unwrap_or(&[])
}

pub(super) fn looks_surname_first(text: &[char]) -> bool {
    let s = strip_span(text);
    if !s.first().is_some_and(|c| c.is_ascii_uppercase()) {
        return false;
    }
    let surname = surname_len(s, 1);
    if surname == 0 {
        return false;
    }
    if s.get(1 + surname) != Some(&',') {
        return false;
    }
    let mut cursor = 2 + surname;
    while s.get(cursor).is_some_and(|c| c.is_whitespace()) {
        cursor += 1;
    }
    s.get(cursor).is_some_and(|c| c.is_ascii_uppercase())
}

fn surname_len(s: &[char], at: usize) -> usize {
    s.get(at..)
        .unwrap_or(&[])
        .iter()
        .take_while(|c| {
            c.is_ascii_alphabetic() || matches!(c, '\'' | '’' | '-') // langspec:allow 西文姓连字符，体例记号
        })
        .count()
}

pub(super) fn ends_with_initial(text: &[char], end: usize) -> bool {
    let mut stop = end.min(text.len());
    while stop > 0 && text.get(stop - 1).is_some_and(|c| c.is_whitespace()) {
        stop -= 1;
    }
    if stop == 0 || !text.get(stop - 1).is_some_and(|c| c.is_ascii_uppercase()) {
        return false;
    }
    if stop == 1 {
        return true;
    }
    let previous = text.get(stop - 2).copied().unwrap_or('\u{0}');
    !(previous.is_ascii_uppercase() || previous.is_ascii_lowercase())
}

pub(super) fn looks_cjk_title(text: &[char]) -> bool {
    let s = strip_span(text);
    if !s.iter().any(|c| is_han(*c)) {
        return false;
    }
    if looks_chinese_author(s) || looks_corporate_author(s) {
        return false;
    }
    let han = s.iter().filter(|c| is_han(**c)).count();
    if han >= 5 {
        return true;
    }
    if s.iter().any(|c| TITLE_LIKE_PUNCT.contains(*c)) {
        return true;
    }
    s.iter().any(|c| c.is_ascii_alphanumeric())
}

pub(super) fn find_author_sep(pre: &[char]) -> Option<(usize, bool)> {
    let candidates: Vec<usize> = (0..pre.len())
        .filter(|at| {
            matches!(pre.get(*at), Some('.' | '．' | '。')) // langspec:allow 著录句点，体例记号
                && pre
                    .get(at + 1)
                    .is_some_and(|c| c.is_whitespace() || is_han(*c) || c.is_ascii_alphabetic())
        })
        .collect();
    let first = *candidates.first()?;
    let left = strip_span(pre.get(..first).unwrap_or(&[]));
    let right = strip_span(pre.get(first + 1..).unwrap_or(&[]));
    if left.is_empty() || right.is_empty() {
        return None;
    }
    if looks_chinese_author(left) {
        return Some((first, false));
    }
    if is_cjk_name_shape(left) && !looks_personal_name(left) {
        return None;
    }
    if looks_cjk_title(left) {
        return None;
    }
    if looks_surname_first(left) {
        let last = candidates.last().copied().unwrap_or(first);
        return Some((last, candidates.len() > 1));
    }
    if left.len() <= 2 && left.iter().all(|c| c.is_ascii()) && candidates.len() > 1 {
        let mut index = 1usize;
        while index < candidates.len().saturating_sub(1)
            && candidates
                .get(index)
                .copied()
                .is_some_and(|pos| ends_with_initial(pre, pos))
        {
            index += 1;
        }
        return Some((
            candidates.last().copied().unwrap_or(first),
            candidates.len() > index + 1,
        ));
    }
    Some((first, false))
}

pub(super) fn match_author_start(text: &[char]) -> Option<usize> {
    const PERIODS: [char; 3] = ['.', '．', '。']; // langspec:allow 著录句点组，体例记号
    let limit = text.len().min(20);
    let mut longest = None;
    for len in (2..=limit).rev() {
        if text.get(..len).unwrap_or(&[])
            .iter()
            .all(|c| is_han(*c) || matches!(c, '·' | ',' | '，' | '、') || c.is_whitespace()) // langspec:allow 文献结构判据记号，体例记号
            && text.get(len).is_some_and(|c| PERIODS.contains(c))
        {
            longest = Some(len);
            break;
        }
    }
    if let Some(len) = longest
        && looks_chinese_author(strip_span(text.get(..len).unwrap_or(&[])))
    {
        return Some(len + 1);
    }
    latin_author_start(text)
}

fn latin_author_start(text: &[char]) -> Option<usize> {
    if !text.first().is_some_and(|c| c.is_ascii_uppercase()) {
        return None;
    }
    let surname = surname_len(text, 1);
    if surname == 0 {
        return None;
    }
    let after = 1 + surname;
    if text.get(after) == Some(&',') {
        let mut cursor = after + 1;
        while text.get(cursor).is_some_and(|c| c.is_whitespace()) {
            cursor += 1;
        }
        if text.get(cursor).is_some_and(|c| c.is_ascii_uppercase()) {
            return Some(cursor + 1);
        }
    }
    if text.get(after) == Some(&'.') {
        let mut cursor = after + 1;
        while text.get(cursor).is_some_and(|c| c.is_whitespace()) {
            cursor += 1;
        }
        if text.get(cursor).is_some_and(|c| c.is_ascii_uppercase()) {
            let given = surname_len(text, cursor + 1);
            if given > 0 {
                return Some(cursor + 1 + given);
            }
        }
    }
    None
}

pub(super) fn looks_reference_start(line: &[char]) -> bool {
    if contains_type_marker(line) || contains_url(line) {
        return true;
    }
    for at in 0..line.len() {
        let Some(year_end) = bare_year_at(line, at) else {
            continue;
        };
        let mut cursor = year_end;
        while line.get(cursor).is_some_and(|c| c.is_whitespace()) {
            cursor += 1;
        }
        if matches!(
            line.get(cursor),
            Some(',') | Some('，') | Some(':') | Some('：') // langspec:allow 起点锚分隔符，体例记号
        ) {
            return true;
        }
    }
    false
}

pub(super) fn is_prose_line(line: &[char], previous_text: &[char], indent: usize) -> bool {
    let s = strip_span(line);
    if s.len() < 2 {
        return false;
    }
    if prose_lead(s) {
        return true;
    }
    if contains_type_marker(s) || contains_url(s) {
        return false;
    }
    if s.contains(&'。') {
        // langspec:allow 中文句号，句读记号
        if s.len() < 12 {
            return false;
        }
        if indent == 0 {
            return true;
        }
        return !previous_text.is_empty()
            && strip_span(previous_text)
                .last()
                .is_some_and(|c| matches!(c, '.' | '。' | '！' | '？' | '!' | '?')); // langspec:allow 句末标点组，句读记号
    }
    if indent != 0 || s.len() < 12 || looks_reference_start(s) {
        return false;
    }
    if PROSE_SENTENCE_LEADS
        .iter()
        .any(|lead| starts_with_str(s, lead))
    {
        return true;
    }
    if strip_span(previous_text)
        .last()
        .is_some_and(|c| matches!(c, ']' | '］'))
        && bibliographic_tail(s)
        && search_year_year_end(s, 0).is_some()
    {
        return false;
    }
    true
}

fn prose_lead(s: &[char]) -> bool {
    for lead in PROSE_LEADS {
        if let Some(cursor) = spaced_starts_with(s, lead) {
            let mut probe = cursor;
            while s.get(probe).is_some_and(|c| c.is_whitespace()) {
                probe += 1;
            }
            if matches!(s.get(probe), Some(':') | Some('：')) {
                // langspec:allow 引导冒号，体例记号
                return true;
            }
        }
    }
    false
}

fn bibliographic_tail(s: &[char]) -> bool {
    for at in 0..s.len() {
        let Some(year_end) = bare_year_at(s, at) else {
            continue;
        };
        let mut cursor = year_end;
        cursor += skip_ws_to(s, cursor);
        if matches!(s.get(cursor), Some('.') | Some('。')) {
            // langspec:allow 年份尾句点，体例记号
            cursor += 1;
        }
        cursor += skip_ws_to(s, cursor);
        if cursor == s.len() {
            return true;
        }
    }
    let mut at = 0usize;
    while at < s.len() {
        if s.get(at).copied().is_some_and(is_han) {
            let run = s
                .get(at..)
                .unwrap_or(&[])
                .iter()
                .take_while(|c| is_han(**c))
                .count();
            if (2..=10).contains(&run) {
                let mut cursor = at + run;
                cursor += skip_ws_to(s, cursor);
                if matches!(s.get(cursor), Some(':') | Some('：')) {
                    // langspec:allow 出版地冒号，体例记号
                    return true;
                }
            }
            at += run.max(1);
        } else {
            at += 1;
        }
    }
    false
}

fn skip_ws_to(s: &[char], from: usize) -> usize {
    s.get(from..)
        .unwrap_or(&[])
        .iter()
        .take_while(|c| c.is_whitespace())
        .count()
}

pub(super) fn looks_bibliographic_line(body: &[char]) -> bool {
    let mut body = body;
    if let Some((_, _, content_start)) = scan_entry_marker(body) {
        body = body.get(content_start..).unwrap_or(&[]);
    }
    if contains_year(body) {
        return true;
    }
    if !(contains_type_marker(body) || contains_url(body)) {
        return false;
    }
    strip_urls(body)
        .iter()
        .any(|c| matches!(c, '.' | '．' | ',' | '，' | ':' | '：')) // langspec:allow 著录分隔符，体例记号
}

fn strip_urls(body: &[char]) -> Vec<char> {
    let mut out = Vec::with_capacity(body.len());
    let mut cursor = 0usize;
    while cursor < body.len() {
        match search_url(body, cursor) {
            Some((start, end)) if start == cursor => cursor = end,
            _ => {
                if let Some(&c) = body.get(cursor) {
                    out.push(c);
                }
                cursor += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(raw: &str) -> Vec<char> {
        raw.chars().collect()
    }

    #[test]
    fn author_sep_cuts_chinese_name_lists_and_stays_anonymous_on_titles() {
        let pre = chars("王力. 汉语史稿");
        assert_eq!(find_author_sep(&pre), Some((2, false)));
        let list = chars("王力, 李四, 等. 汉语史稿");
        assert_eq!(find_author_sep(&list), Some((9, false)));
        let title = chars("红楼梦. 研究");
        assert_eq!(find_author_sep(&title), None);
        let spaced = chars("高等教育. 大学");
        assert_eq!(find_author_sep(&spaced), None);
    }

    #[test]
    fn author_sep_walks_latin_initials_to_the_surname_boundary() {
        let initials = chars("J. R. Smith. Title");
        assert_eq!(find_author_sep(&initials), Some((11, false)));
        let surname_first = chars("Smith, J. R., Jones, A. B. Title");
        let (sep, ambiguous) = find_author_sep(&surname_first).expect("surname-first split");
        assert!(ambiguous, "multiple list candidates flag ambiguity");
        assert_eq!(surname_first[sep], '.');
    }

    #[test]
    fn personal_name_reads_surname_tables_and_compound_surnames() {
        assert!(looks_personal_name(&chars("王力")));
        assert!(looks_personal_name(&chars("司马迁")));
        assert!(looks_personal_name(&chars("欧阳修")));
        assert!(!looks_personal_name(&chars("高等教育")));
        assert!(looks_chinese_author(&chars("张三, 李四、王五")));
        assert!(looks_chinese_author(&chars("王力 等")));
    }

    #[test]
    fn prose_lines_take_leads_and_flagged_anchors() {
        assert!(is_prose_line(&chars("注：以下按时间排序。"), &[], 0));
        assert!(is_prose_line(&chars("本文的初稿完成于1980"), &[], 0));
        assert!(!is_prose_line(&chars("本文的初稿完成于1980年。"), &[], 12));
        assert!(!is_prose_line(&chars("北京: 中华书局, 1980."), &[], 4));
        assert!(!is_prose_line(&chars("短句。"), &[], 0));
    }
}
