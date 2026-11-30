"""文案域检查三（词条表文件唯一）的单测：文案目录之外声明词条前缀键逐行
拦截、普通配置键放行，另含词条表缺失的失败关闭守卫。

被测入口是门禁的运行函数；夹具建在测试框架（pytest）的临时目录，不落版本
库；共享夹具住本包支撑模块；用法见持续集成的钩子工作流。"""

from __future__ import annotations

import gate_report
import pytest

from i18n import run
from i18n.support import assert_fail, assert_pass, make_baseline


def test_catalog_key_outside_catalog_dir(tmp_path):
    assert_fail(tmp_path, "extra.toml", 'gloss_extra_foo = "x"')


def test_plain_toml_key_allowed(tmp_path):
    assert_pass(tmp_path, "plain.toml", 'app_title = "Gloss"')


def test_missing_catalog_file_fails_closed(tmp_path):
    make_baseline(tmp_path)
    (tmp_path / "crates/gloss-app/i18n/en.toml").unlink()
    with pytest.raises(SystemExit) as exc:
        run(str(tmp_path))
    assert exc.value.code == gate_report.EXIT_INFRA
