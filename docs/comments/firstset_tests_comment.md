# firstset 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md 的注释纪律节），测试的验收意图与辅助契约记录在此。

## 验收意图（工作包 2.2，2026-12-13）

- `first_set_reads_literals_classes_alternations_and_anchors`：字面取首字、类取区段、交
  替取并、锚不定约束首字符、大小写折叠加宽集合、汉字区段逐位成立——解析面的每一类都
  有可观察样本。
- `empty_able_repetitions_and_lookarounds_open_the_set_to_everywhere`：可空式全域、必耗式
  不全域、带尾式的可空重复也不全域——全域的判据是“能匹配空串”，不是“含有量词”。
- `concat_follows_prefixes_until_one_element_consumes`：可选头两端都在集内、零宽头放
  行、第一个必耗段起约束——连接式走法的三个角。
- `structural_sets_come_from_their_key_faces`：键面逐字给出且排序去重；空键面不触发任何
  位置（构造期另有拒收，这里是集合语义本身）。
- `membership_covers_range_edges_and_gaps`：端点在内、缝隙与区段外不在——闭区间语义。
- `any_set_holds_everything_and_reads_back_its_flag`：全域集旗标在、区段表空、任意字符（含
  码位上限与空字符）都在。

## 性质（mod prop）

- `first_set_covers_every_regex_match_start_char`（性质“首字符集可靠”）：任意可编译的小
  模式（字面、类、交替、量词组合）与任意短文本，正则的任一命中起点字符必须落在集合
  内。编译不过的生成样本跳过不判——性质判的是集合可靠性，不是生成器文法。这条是“人为放宽前提即变红”的本地证据：走法里任何一处少并一个支、错放一个锚，性质即红。
