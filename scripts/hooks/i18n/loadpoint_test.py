"""文案域检查二（装入点集中）的单测：统一装入点之外的编译期文案资源引用
逐行拦截，字符串装入（include_str）与字节数组装入（include_bytes）两形态
各锁一例。

被测入口是门禁的运行函数；夹具建在测试框架（pytest）的临时目录，不落版本
库；共享夹具住本包支撑模块；用法见持续集成的钩子工作流。"""

from __future__ import annotations

from i18n.support import assert_fail


def test_include_str_outside_owner(tmp_path):
    content = 'const P: &str = include_str!("../i18n/zh.toml");'
    assert_fail(tmp_path, "crates/gloss-core/src/alias.rs", content, "alias.rs")


def test_include_bytes_outside_owner(tmp_path):
    content = 'const B: &[u8] = include_bytes!("../i18n/zh.toml");'
    assert_fail(tmp_path, "crates/gloss-core/src/blob.rs", content, "blob.rs")
