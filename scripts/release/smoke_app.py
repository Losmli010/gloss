#!/usr/bin/env python3
"""发布冒烟：把打包出的应用真正跑起来，验证“能启动、活得住、日志无崩溃”，
防“发了却跑不起来”。判定三条，全部基于可观察行为：
  一、进程在预算时间内起来（窗口出现、事件循环在转）；
  二、再观察一段窗口后仍存活（排除启动即崩的慢炸弹）；
  三、日志出现启动标记，且没有任何崩溃。
辅助功能未授权只会让划词手势降级，不算冒烟失败——冒烟只管“能不能跑”。
被测对象收两种形态：目录即应用包（.app），系统（macOS）产物传包目录；
文件即裸可执行文件，系统（Windows）与系统（Linux）便携压缩包的载荷传
文件路径。三平台日志根同形，换一次性家目录（HOME）即隔离日志。
用法：python3 scripts/release/smoke_app.py <app-bundle | bare-executable>
"""

from __future__ import annotations

import glob
import os
import shutil
import subprocess
import sys
import tempfile
import time

START_TIMEOUT = int(
    os.environ.get("SMOKE_START_TIMEOUT", "30")
)  # 等进程起来并写出启动日志的预算（秒）
OBSERVE_SECONDS = int(os.environ.get("SMOKE_OBSERVE_SECONDS", "5"))  # 起来后再观察多久（秒）
POLL_INTERVAL = 0.5


def alive(proc: subprocess.Popen[bytes]) -> bool:
    return proc.poll() is None


def logs_contain(smoke_home: str, needle: str, ignore_case: bool = False) -> bool:
    logs_dir = os.path.join(smoke_home, ".gloss", "logs")
    if not os.path.isdir(logs_dir):
        return False
    for path in glob.glob(os.path.join(logs_dir, "**"), recursive=True):
        if not os.path.isfile(path):
            continue
        with open(path, encoding="utf-8", errors="replace") as fh:
            for line in fh:
                if ignore_case:
                    if needle.lower() in line.lower():
                        return True
                elif needle in line:
                    return True
    return False


def dump_logs(smoke_home: str, pattern: str) -> None:
    for path in sorted(glob.glob(os.path.join(smoke_home, pattern))):
        with open(path, encoding="utf-8", errors="replace") as fh:
            sys.stderr.write(fh.read())


def fail(msg: str) -> int:
    print(msg, file=sys.stderr)
    return 1


def resolve_executable(target: str) -> str:
    """可执行文件定位：目录即应用包（.app），取包内固定半路径；文件即裸可执行文件，原样返回。"""
    if os.path.isdir(target):
        return os.path.join(target, "Contents", "MacOS", "gloss")
    return target


def main() -> int:
    if len(sys.argv) != 2:
        print(
            "usage: %s <path/to/Gloss.app | path/to/gloss-executable>" % sys.argv[0],
            file=sys.stderr,
        )
        return 2

    bin_path = resolve_executable(sys.argv[1])
    if not (os.path.isfile(bin_path) and os.access(bin_path, os.X_OK)):
        return fail(
            "error: executable not found: %s (is the bundle or build output complete?)" % bin_path
        )

    smoke_home = tempfile.mkdtemp(prefix="gloss-smoke-")
    proc = None
    t0 = time.monotonic()
    try:
        # 日志隔离：换一个一次性用户目录，冒烟只认本次启动写出的日志，
        # 不碰开发机的真实日志目录。
        launch_log = os.path.join(smoke_home, "launch-stdout.log")
        env = os.environ.copy()
        env["HOME"] = smoke_home
        with open(launch_log, "ab") as log:
            proc = subprocess.Popen([bin_path], stdout=log, stderr=subprocess.STDOUT, env=env)
        print("started pid=%d (logs isolated in %s)" % (proc.pid, smoke_home))

        # ---- 判定 1：预算时间内进程活着，且日志写出启动标记 ----
        # 启动标记与入口日志宏的标记行对应；应用把日志落盘后才有。
        deadline = time.monotonic() + START_TIMEOUT
        started = False
        while time.monotonic() < deadline:
            if not alive(proc):
                print(
                    "error: process exited during startup (within %d s)" % START_TIMEOUT,
                    file=sys.stderr,
                )
                print("---- stdout/stderr ----", file=sys.stderr)
                with open(launch_log, encoding="utf-8", errors="replace") as fh:
                    sys.stderr.write(fh.read())
                return 1
            if logs_contain(smoke_home, "gloss starting"):
                started = True
                break
            time.sleep(POLL_INTERVAL)
        if not started:
            state = "alive" if alive(proc) else "dead"
            print(
                "error: no startup log within %ds (process state: %s)" % (START_TIMEOUT, state),
                file=sys.stderr,
            )
            print(
                "  cannot start without window services — smoke needs a machine with a display.",
                file=sys.stderr,
            )
            print("---- stdout/stderr ----", file=sys.stderr)
            with open(launch_log, encoding="utf-8", errors="replace") as fh:
                sys.stderr.write(fh.read())
            print("---- app log dir ----", file=sys.stderr)
            logs_dir = os.path.join(smoke_home, ".gloss", "logs")
            if os.path.isdir(logs_dir):
                for entry in sorted(os.listdir(logs_dir)):
                    sys.stderr.write("  %s\n" % entry)
            else:
                print("(dir not created)", file=sys.stderr)
            return 1
        print("ok: started and logged (%ds)" % int(time.monotonic() - t0))

        # ---- 判定 2：观察窗口内持续存活 ----
        deadline = time.monotonic() + OBSERVE_SECONDS
        while time.monotonic() < deadline:
            if not alive(proc):
                print(
                    "error: exited within the %d s observe window after startup (slow-start crash)"
                    % OBSERVE_SECONDS,
                    file=sys.stderr,
                )
                print("---- app logs ----", file=sys.stderr)
                dump_logs(smoke_home, os.path.join(".gloss", "logs", "gloss.log.*"))
                return 1
            time.sleep(POLL_INTERVAL)
        print("ok: stayed alive through the %ds observe window" % OBSERVE_SECONDS)

        # ---- 判定三：日志无崩溃 ----
        if logs_contain(smoke_home, "panic", ignore_case=True):
            print("error: panic found in logs:", file=sys.stderr)
            dump_logs(smoke_home, os.path.join(".gloss", "logs", "*"))
            return 1
        print("ok: no panic in logs")
    finally:
        if proc is not None:
            try:
                proc.terminate()
            except OSError:
                pass
            proc.wait()
        shutil.rmtree(smoke_home, ignore_errors=True)
    print("ok: smoke passed — the artifact starts, stays alive, and the logs are clean")
    return 0


if __name__ == "__main__":
    sys.exit(main())
