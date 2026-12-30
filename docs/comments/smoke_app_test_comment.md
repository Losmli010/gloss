# smoke_app_test 决策记录

> 按符号锚定（不写行号，防漂移）。改到相关代码时同步更新本文件。
> 本文件随仓库跟踪（docs/comments/ 入库），改名与合并用 git mv 保留历史；文件内不留指向本文件的指针。

## 冒烟被测对象两种形态的定位锁定（2026-12-31，Linux 移植 M3-02）

- 被测函数：`smoke_app.resolve_executable(target)`——目录即应用包（.app），取包内固定半路径；文件即裸可执行文件，原样返回。
- 夹具在（pytest）临时目录里摆两种形态的目录结构。运行：`python3.12 -m pytest scripts/release/smoke_app_test.py`。
- 与脚本单测同款全树发现面（`just hooks-test`），无独立登记动作。
