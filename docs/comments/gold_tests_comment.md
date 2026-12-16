# gold 内联测试辅助契约

> 按符号锚定（不写行号，防漂移）。改到相关代码时同步更新本文件。
> 本文件随仓库跟踪（docs/comments/ 入库），改名与合并用 git mv 保留历史；文件内不留指向本文件的指针。

- 全组测试第一层：纯逻辑与临时目录夹具，不读真语料；夹具样本全是本测试手造的合成句，语料正文与评测判例正文不进断言输出。
- 2026-12-12 语言规范引擎纳入批零：`gold_loader_rejects_unknown_groups_empty_keys_and_duplicates` 钉金样行的加载期校验——组名五枚之外、空键、重复行、坏形状行各带行号或重复标识拒绝，空类别集合是合法钉样（零判罚样本照钉）。
- `gold_digest_is_deterministic_and_distinguishes_texts` 钉摘要确定性：空串落标准摘要向量（跨版本可比）、同文同摘要、异文异摘要、输出为六十四位十六进制词面——金样键的稳定性全靠这一条。
- `gold_corpus_judge_convention_flags_foreign_runs_in_chinese_replies` 钉语料判定口径：混外文的中文回复必出外文段类别、纯中文回复零类别——口径漂移先红这里，对拍才有的比。
- `gold_diff_reports_missing_extra_changed_and_ignores_uncompared_groups` 钉比对三类不一致（缺、多、类别漂移）各归其位、比对组外行不计、同集合比对为零——复核判罚面的最小单元。
- `gold_mismatch_report_lists_keys_and_categories_only_and_caps_the_listing` 钉不一致报告的输出纪律：只含组名、键名与类别名，条目清单二十行封顶、超出计数报出——两千行的差异不刷屏，敏感文本无落点。
- `gold_corpus_loader_reads_the_three_sets_and_fails_clear_on_broken_input` 钉语料装载三面：良构三集逐样装载且语料行以全文摘要为键、坏行与空集带文件名行号拒绝、缺文件拒绝——失败关闭不静默缩样。
- `gold_write_and_load_roundtrip_keeps_lf_and_sorted_deterministic_order` 钉落盘形态：换行符结尾、按组与键排序、往返一致——金样文件的内容只随判定输入与判定行为变化。
- `gold_committed_dataset_agrees_with_the_judge_offline` 是金样的常驻夹具：内嵌金样对现行判定器离线复算，判例三十五行、改法例八行逐行一致，语料三集（合规一千、复合三百、对抗一千零九十三）全数计入跳过计数——语料缺席的机器也钉得住评测两组，判定器漂移当场红。
- 2026-12-17 行数钉随工作包 4.5 走新数：门禁组 43 改 42、改法例组 8 改 9——直引号通过行按设计 6.4 迁修复例（金样该行随组迁移：门禁侧删行、改法例侧行带旧判定器的放行空集），语料三集 2,393 行逐字节不动（旧判定器冻结、语料只读，重钉仅触评测两组）；`legacy_judge` 显式直呼旧判定器（生产判定入口切换后，金样与对拍的旧侧不再经生产取数口转发）。
