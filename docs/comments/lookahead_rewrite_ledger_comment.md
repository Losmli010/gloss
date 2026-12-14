# lookahead_rewrite_ledger 决策记录

> 按符号锚定（不写行号，防漂移）。改到相关代码时同步更新本文件。
> 本文件随仓库跟踪（docs/comments/ 入库），文件内不留指向本文件的指针。

## 环视改写逐条归入表（工作包 3.3，2026-12-14；停点一评审对象）

设计 5.4 定了两条裁决：环视从正则字符串变成有类型的数据，等价性逐条由机器判定；
逐条归入哪一类，是规则迁入批的交付物。本表登记的就是这份交付：3.1 迁入时机械
切分够不着、走人工改写表的全部五十七条（设计阶段估的是嵌套三十八、多支五、重复
体三、人工四；转换器逐条过完原式后实际剩下的集合是这五十七条，含守卫类与词表
类——计划的数字是设计期估计，本表按实际集合登记，逐条可对回规范工作区的转换
器改写表）。

原式形态列是设计期盘点（规范工作区盘点脚本的输出）对原始 YAML 正则的标记：
top×N 表示顶层（未进分组）环视 N 处，NESTED 表示环视全部嵌在分组里，BACKREF
表示带反向引用，INLINE-FLAG 表示带内联旗标。归入类列是设计 5.4 三类的本仓落位：
边沿谓词即声明式守卫（上下文谓词的 accept/reject），命名守卫即有名字有单元测试
的纯函数判据，折进模式主体即把环视条件折进模式让它约束量词伸缩——本仓未用
多段形态（[[match.stages]]），没有一条需要拆段。差分列是工作包 3.3 的逐条机器
判定（语料成品全量 103,513 行加每条规则 2 万条定向模糊串，比对单规则闭环的终稿
与诊断位；归因口径见差异归因表）。

| 规则号 | 原式形态 | 归入类 | 命名守卫 | 3.3 差分 |
| --- | --- | --- | --- | --- |
| C1-004.character.bom-residual | top×1（带内联旗标） | 边沿谓词（声明式守卫） | — | 一致 |
| C1-008.character.period-halfwidth | top×5 | 命名守卫加边沿谓词 | period-cn-context | 终稿差异 13 条按归因表登记；区域来源差异 7667；发现面差异 233 条见归因表 |
| C2-001.punctuation.figure-caption-period | NESTED | 折进模式主体 | — | 一致 |
| C2-003.punctuation.quote-sentence-period | top×2 | 边沿谓词（声明式守卫） | — | 一致 |
| C2-005.punctuation.comma-space | 无环视（词表、守卫类或纯字面） | 折进模式主体 | — | 区域来源差异 383 |
| C2-008.punctuation.dunhao-conjunction | NESTED | 命名守卫 | dunhao-conjunction-word | 发现面差异 1 条见归因表 |
| C2-009.punctuation.dunhao-approx-number | top×1 | 命名守卫加边沿谓词 | approx-amb-gate | 一致 |
| C2-010.punctuation.guard-ordinal-abbrev | 无环视（词表、守卫类或纯字面） | 守卫类保护区（豁免条目随规则落盘） | — | 一致 |
| C2-016.punctuation.colon-space | 无环视（词表、守卫类或纯字面） | 折进模式主体 | — | 一致 |
| C2-017.punctuation.statement-question-mark | top×3 | 命名守卫 | statement-question-gate | 一致 |
| C2-019.punctuation.question-run | top×1 | 折进模式主体 | — | 一致 |
| C2-021.punctuation.exclamation-run | top×2 | 边沿谓词（声明式守卫） | — | 终稿差异 2 条按归因表登记；区域来源差异 16；发现面差异 34 条见归因表 |
| C2-030.punctuation.bracket-space | top×6 | 命名守卫 | bracket-space-side | 区域来源差异 7 |
| C2-031.punctuation.bracket-sentence-period | top×2 | 边沿谓词（声明式守卫） | — | 发现面差异 6 条见归因表 |
| C2-032.punctuation.dash-length | top×41 | 命名守卫 | dash-length | 一致 |
| C2-034.punctuation.dash-as-connector | top×3 | 命名守卫加边沿谓词 | dash-year-pair | 一致 |
| C2-036.punctuation.ellipsis-form | top×2 | 命名守卫 | ellipsis-lone-gate | 一致 |
| C2-043.punctuation.connector-geo-range | top×5 | 命名守卫加边沿谓词 | geo-range-suffix | 一致 |
| C2-046.punctuation.connector-id-hyphen | 无环视（词表、守卫类或纯字面） | 守卫类保护区（豁免条目随规则落盘） | — | 一致 |
| C2-048.punctuation.connector-mixed-zhi | 无环视（词表、守卫类或纯字面） | 折进模式主体 | — | 一致 |
| C2-049.punctuation.month-day-interpunct | top×1 | 命名守卫加边沿谓词 | month-day-name-gate | 一致 |
| C2-050.punctuation.foreign-name-period | top×2 | 命名守卫 | foreign-name-period-gate | 一致 |
| C2-053.punctuation.angle-bracket-book-title | top×4 | 边沿谓词（声明式守卫） | — | 一致 |
| C2-056.punctuation.mixed-run | NESTED | 命名守卫 | mixed-run-context | 终稿差异 72 条按归因表登记；区域来源差异 4；发现面差异 287 条见归因表 |
| C3-002.numeral.approx-hanzi | top×1 | 命名守卫加边沿谓词 | approx-amb-gate | 一致 |
| C3-012.numeral.range-connector-mixed | top×3（带反向引用） | 命名守卫加边沿谓词 | range-symbol-mix-gate | 一致 |
| C3-019.numeral.time-dot-separator | top×4 | 命名守卫加边沿谓词 | time-dot-context | 一致 |
| C3-022.numeral.unit-spacing | top×1 | 命名守卫加边沿谓词 | unit-a-gate | 差异按归因表登记 |
| C3-023.numeral.unit-space-excess | top×1 | 命名守卫加边沿谓词 | unit-a-gate | 发现面差异 3 条见归因表 |
| C3-027.numeral.unit-no-period | top×1 | 边沿谓词（声明式守卫） | — | 发现面差异 8 条见归因表 |
| C3-028.numeral.prefix-case | top×1 | 词表体（逐键映射） | prefix-case-gate | 一致 |
| C3-029.numeral.cn-unit-symbol-mixed | top×4 | 命名守卫加边沿谓词 | unit-symbol-tail-gate | 一致 |
| C3-030.numeral.unit-plural | top×1 | 词表体（逐键映射） | prefix-case-gate | 一致 |
| C3-037.numeral.thousands-dunhao | top×1 | 边沿谓词（声明式守卫） | — | 发现面差异 73 条见归因表 |
| C3-038.numeral.amount-unit-scale | top×2 | 命名守卫加边沿谓词 | amount-scale-gate | 一致 |
| C3-039.numeral.approx-suffix-stack | top×1 | 命名守卫加边沿谓词 | approx-suffix-gate | 一致 |
| C3-040.numeral.ratio-colon-mix | top×3 | 命名守卫加边沿谓词 | time-form-gate | 区域来源差异 6462；发现面差异 5 条见归因表 |
| C5-003.mixed.quoted-word-unwrap | NESTED | 命名守卫 | quoted-word-gate | 一致 |
| C5-004.mixed.bare-sentence-quote | top×2 | 命名守卫 | bare-sentence-gate | 发现面差异 3 条见归因表 |
| C5-009.mixed.parallel-comma-dunhao | top×1 | 命名守卫加边沿谓词 | parallel-comma-gate | 区域来源差异 6；发现面差异 15 条见归因表 |
| C5-011.mixed.space-around-cn-punct | NESTED | 命名守卫 | cn-punct-space-side | 一致 |
| C5-012.mixed.cn-en-dash | top×17 | 命名守卫 | cn-en-dash-boundary | 一致 |
| C5-013.mixed.common-word-capitalized | top×1 | 命名守卫加边沿谓词 | sentence-start-capital-gate | 一致 |
| C5-016.mixed.en-question-fullwidth | top×2（带内联旗标） | 命名守卫加边沿谓词 | en-question-gate | 发现面差异 4 条见归因表 |
| C5-019.mixed.en-book-title-marks | NESTED | 命名守卫 | en-book-title-gate | 一致 |
| C5-020.mixed.en-article-title-marks | NESTED | 命名守卫 | en-book-title-gate | 一致 |
| C5-021.mixed.book-subtitle-dash | top×1 | 命名守卫 | subtitle-dash-gate | 发现面差异 68 条见归因表 |
| C5-022.mixed.article-subtitle-colon | NESTED（带内联旗标） | 命名守卫 | article-subtitle-gate | 发现面差异 130 条见归因表 |
| C5-024.mixed.hanzi-name-period | top×3 | 命名守卫加边沿谓词 | hanzi-name-dot-gate | 区域来源差异 7642；发现面差异 1 条见归因表 |
| C5-026.mixed.shell-fullwidth-colon | top×2（带内联旗标） | 命名守卫加边沿谓词 | shell-colon-gate | 发现面差异 1 条见归因表 |
| C5-027.mixed.shell-fullwidth-period | top×2（带内联旗标） | 命名守卫加边沿谓词 | shell-period-gate | 一致 |
| C5-028.mixed.shell-fullwidth-exclamation | top×2（带内联旗标） | 命名守卫加边沿谓词 | shell-period-gate | 一致 |
| C5-030.mixed.term-hanzi-annotate | top×19 | 词表体（逐键映射） | term-annotate-gate | 一致 |
| C5-031.mixed.paren-annotation-dup | PYBACKREF（带反向引用） | 命名守卫 | paren-dup-gate | 区域来源差异 2；发现面差异 310 条见归因表 |
| C5-032.mixed.paren-latin-strip | top×1 | 命名守卫 | paren-strip-gate | 区域来源差异 46；发现面差异 2 条见归因表 |
| C5-033.mixed.latin-stray | NESTED | 命名守卫 | latin-stray-gate | 区域来源差异 5603；发现面差异 34 条见归因表 |
| C5-034.mixed.bare-latin-annotate | NESTED | 命名守卫 | latin-stray-gate | 区域来源差异 5592；发现面差异 1 条见归因表 |

## 改写失误的修复记录（工作包 3.3，2026-12-14）

差分抓住的改写失误逐条修复，修复后语料差分清零（对应判据见差异归因表与
各守卫记录）：

- C1-008（句末点号）：3.1 改写的后锚接受谓词（后随非数字非空白非序数字）比
  原式收得紧——原式对点后随换行、空白与汉字序数字的形态照常命中，改写式一
  律否决，语料上 86 行漏修。修复：撤掉这枚接受谓词，边沿只留点号、数字与本
  批新增的拉丁字母门；点后虚词表补齐原式字类（原式四十五字含一枚重复的“的”，去重互异四十四，缺的是“了呢吧吗啊”）。
- C2-019/C2-021（问叹连用）：改写式要求半角问叹号后还有连打字，半角号收尾
  的连打（“？?”“！!”——注入语料的出错位形）整段漏修；破折号连用的方
  括号后随门在改写中丢失。修复：改写为“半角号在任一位”的线性两支并加后
  随方括号的拒绝谓词，跨度保持整段。
- C2-003（整句引用句号）：孤枚收尾字的字类漏了引号与换行，惰性量词沿字类
  伸进换行后的引号外，“他说：“……到位。\n”。”被误改为引号句号换位。修
  复：收尾字类补引号与换行（原式内容字类逐字对应）。
- C2-017（陈述句疑问）：“请”支的零宽否定问教改成了消耗一个字，“请是否”
  被吃掉“是”后失配，整支漏报；两条零宽边沿（汉字前邻、“还是”后随）原
  以规则级谓词近似，误伤了第二支。修复：改为可选组形式，两条边沿收进新守
  卫 statement-question-gate。
- C2-032（破折号补长）：字母数字邻接否决从两侧同现放宽成了任一侧，汉拉邻
  接的真补长形态（“只有—headhunter”）整段漏修，166 处。修复：改回两侧
  同现否决，与原式逐字对应。
- C2-036（省略号形态）：孤枚支的两侧门以规则级谓词近似，误伤连打支（原无
  门），“悬…。。。”只修了半截；3.1 注记里本就标了差分复核。修复：两侧门
  收进新守卫 ellipsis-lone-gate，只作用于孤枚支。
- C2-043（地域起止连接号）：地貌后缀门只看跨度后一位，原式的组内逐字否定
  环视每个字位都设卡，吐鲁番接半角横线接哈盆地的形态漏拦。修复：门改为扫过远端整段加跨
  度末位。
- C2-049（月日专名）：名字段的“非工生起头”写成了任意非工生字符，“样本
  标准差为12.5。方法细节参见”的句号被当名字段起头，数值误加引号改间隔号。
  修复：名字段换纯汉字类，工日、生日活字名由新守卫 month-day-name-gate
  否决（原式否定前瞻）。
- C2-050（外国人名句点）：点后虚词表缺“了呢吧吗啊”，句读形态误报。修复：
  补齐原表（去重互异四十四）。
- C2-053（单书名号）：名字段把原式的零宽首尾门写成了消耗字符，二字书名
  （〈原野〉〈祝福〉）整类漏修，语料上 545 行。修复：按原式字类与首尾非空
  白断言折成线性四支并。
- C2-056（标点混排）：连打垫底的否决条件写反（把“标点加问叹”写成了“问
  叹加标点”），“行不行，、给句话”一类连打形态误删。修复：按原式两条否
  定回视逐字改正。
- C3-022/C3-023（数值单位贴写与多余空隙）：A 支的“非等级”门以消耗尾字表
  达，跨度多了个尾字、列举加等级形态（“4A、5A级”）漏拦。修复：单位类改
  裸 A，等级与列举加等级两条否决收进新守卫 unit-a-gate。
- C3-028（词头大小写）：词表体丢了原式的数字前沿与字母后沿断言，“paper”
  的“pa”、“pass”的“pa”被误当单位改写大小写，语料上两千六百余处。修
  复：断言收进新守卫 prefix-case-gate。
- C3-038（金额满亿）：原式的四位前瞻锚（拆分点钉在整数段恰好留四位）在改
  写中丢失，惰性量词冻结后拆分点漂移，“126000万元”改成“1.26亿”。修复：
  改写式换定长四位尾段（跨度不再依赖量词伸缩），小数尾由新增归一变换
  strip_trailing_zero 收形，全零尾段由金额门拦下。
- C5-011（中文标点空隙）：括号体面表缺〔〕、破折号类混入半字线；夹字母垫
  括号的排除面允许零空隙直连，把字母直连全角括号加空隙的形态误拦、把字面表缺龟甲括号的形态漏放。
  修复：体面表与排除面逐格对回原式。
- C5-009（并列逗号）：前导字符表把龟甲侧括号写成另一枚，连串里第二段的
  引导位失配，第二段起漏改。修复：字符表逐字对齐。
- C5-012（中西文破折号）：跨度吃进两侧邻字（拉丁、一字线、汉字三件套），
  只报诊断的锚点随跨度过移。修复：跨度收回到一字线本身，两侧零宽判断收进
  命名守卫 cn-en-dash-boundary（判据改按一字线两侧读窗）。
- C2-017（陈述句疑问）：可选组的首字字类漏了间隔类排除（“请”后隔半角叹号再接
  “是否”的形态被当首字失配）。修复：首字类与原式间隔字类逐字对应。
- C3-029（中文单位与符号混写）：符号段末位的字母后随断言写成跨度末位的
  规则级谓词（只对中文段收尾的支有效），拉丁段收尾的支漏拦。修复：断言收
  进新守卫 unit-symbol-tail-gate（按跨度尾字分派）。
- C3-030（单位复数）：词表体丢了原式的数字前沿与字母后沿断言（“kgsS”的
  “kgs”被误改）。修复：复用词头大小写门。
- C3-037（千分位顿号）：多组连缀的收尾断言（非数字非顿号、或恰接完整三位
  组）在改写中丢失，“3、500、00”一类残组被误改。修复：后锚谓词按原式两支
  折成一处拒绝谓词，多组连缀照旧走超限降诊断。
- C2-008（顿号连词）差分补刀：合成词表缺鸣洽衷暖乐诗六字，“谐龄、和诗”
  一类形态漏拦。修复：合成词表补齐原式三十三字。
- C3-022（数值单位贴写）差分补刀：列举加等级形态的否定断言少一枚数字要求，
  “4A、A级”被误拦。修复：断言按原式补数字位。
- C2-032（破折号补长）差分补刀：资格门的虚词前缀变体少一枚零间距形态
  （虚词直贴一字线），“太—大连”一类平实汉汉破折号整段漏修。修复：变体
  按原式补零间距位。
