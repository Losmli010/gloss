# scan_document 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 验收意图（工作包 7.1，2026-12-20）

- `marked_headings_carry_level_number_vector_and_forms`：标记标题的层级、编号向量、序次形式、点号形态、空格与题名区间逐件读回。
- `pattern_headings_detect_chapter_and_dotted_numbering_without_marks`：无标记文本只认章体与多段点分阿拉伯，正文行不认领。
- `list_items_read_marker_form_indent_and_final_punct`：四形列举标记、缩进（全角空格计一）与句末标点逐行读回。
- `captions_read_kind_chapter_prefix_ending_and_formula_tail`：图表题注的章前缀与三种结尾形态加式题注的行尾括号编号判读。
- `toc_entries_open_at_the_region_marker_and_read_leader_and_page`：目次区开合、两形引导与页码读回，闭区后题注行归题注表。
- `references_read_object_number_pairs_and_skip_opaque_regions`：五种引注形态读回对象与编号，掩蔽区内不产出、命中不越入掩蔽。
- `external_regions_and_marks_suppress_line_classification`：被标记行与被掩蔽行的整行放行语义。
- `unmarked_han_ordinal_lines_classify_as_list_items_not_headings`：汉字序数行的有意归属（列举项）锁定。
- `malformed_marks_and_external_regions_are_rejected_with_typed_errors`：五组非法输入的类型化拒绝与消息可读。
- `document_element_tables_are_well_formed_on_arbitrary_documents`：性质·区域良构扩到文档要素——任意文档文本上恒成功、五表升序互不相交不越界、确定性、标记与标题行一一对应；夹具标记按行折出，天然良构。
