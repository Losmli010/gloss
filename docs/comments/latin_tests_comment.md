# latin 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 测试行为速览（BDD）

已统一迁往 docs/tests/gloss-plumb.md（以测试代码为唯一事实源）；本文件只留缘由与形态。

## 验收意图（工作包 2.1，2026-12-13）

- `latin_words_start_on_letters_stop_at_cjk_and_skip_single_letters`：字母起头、汉字截止、单字母不成片段（“图A”的 A 不划）、单位“5kg”的数字不作起点。
- `latin_words_swallow_inner_punct_and_shrink_cut_tails`：词内标点随片段（含空格续段）、尾随切错标点收缩（“OK,”收成“OK”）、C 加双加号的尾部加号被收缩到不足最短而不成片段、词内问叹号还给中文语境、多词句子的问号按词数保留。
- `latin_urls_and_paths_claim_their_spans`：四类网址前缀与盘符、点斜杠、点、波浪线四类路径形态各自认领，不被冒号改写。
- `latin_units_need_a_registered_symbol_and_a_digit_before`：登记面内加紧邻数字才算单位，裸符号是词。
- `latin_abbrs_need_short_upper_cores_or_dotted_marks`：全大写短核心与多点短记号算缩写，小写词不算。
- `latin_gaps_mark_half_punct_between_printable_sides_with_a_letter`：六枚半角标点、至少一侧字母、区间含两侧空格；纯数字之间与全角标点、引号不划。
- `latin_gaps_do_not_rescan_inside_a_previous_span`：窄缝扫描不回扫上一段覆盖过的位置（“a, ,b”只出一缝），逐个补缝场景钉死。
- `latin_multi_word_bodies_split_phrase_from_sentence`：多词片段按句末标点分句与短语。

## 性质（mod prop）

- `latin_output_stays_ordered_disjoint_and_in_bounds`：任意偏置混合文本上，片段与窄缝都升序、互不相交、不越界——匹配层直接消费本件产出的前提。

## 三张保护区的验收意图（工作包 3.4，2026-12-15，随模块迁至 zones_tests_comment）
