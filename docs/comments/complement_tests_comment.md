# complement 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 验收意图（工作包 3.4，2026-12-15）

- `scene_complement_catches_marks_outside_the_scene_allow_face`：汉字与允许面内标点放行，面外标记（直角引号、离位附随符）逐字符命中。
- `scene_complement_takes_the_allow_face_by_the_entry_language`：同一规则在 zh/en 两入口各取自己的允许表，场景外语标各中一次。
- `attached_faces_pass_by_position_and_dash_family_passes`：前邻数字、数字夹住按位置放行；离位附随符照判；破折号省略号家族整族放行。
- `face_complement_catches_everything_outside_the_registered_face`：单一面模式面外逐字符命中，入口语言不参与。
- `complement_refuses_empty_faces_and_the_bare_mode`：双缺、空面、空附随面交回类型化错误。
- `complement_triggers_everywhere_for_the_prescreen`：首字符集全域——预筛不漏补集规则。
