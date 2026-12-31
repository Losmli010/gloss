#!/usr/bin/env python3
"""容量性与段塞失败自动复跑：识别托管运行器容量不足与测试二进制信号中止造成的假失败并复跑失败作业。

背景：托管运行器（macOS arm64）容量紧张时，作业取不到运行器被标记
取消，整个运行记为失败；系统（Linux）测试腿在无头显示服务下偶发测试
二进制以段塞（SIGSEGV）信号中止，归因存疑、本机同面复跑不复现——
段塞类按“复跑一次定性”的既有口径并入：复现即红灯保持，不掩盖回归。
判定规则：只处理失败与取消的作业，逐一读取检查运行注解与作业日志，
注解命中脚本内常量登记的容量关键词或日志命中登记的段塞中止行，才算
可复跑失败；全部失败作业都可复跑才复跑，混入真实失败时保持红灯不动；
只复跑第一次尝试，天然防循环，本工作流不在被触发名单里，工作流层面
也不会自触发。运行级整体取消（并发组取消）不进触发面：那是有更新的
运行接棒，不是容量不足。

接口读取失败按保守降级处理：打印稳定诊断并以零退出，保持红灯不动，
把判定留给人工；任何路径都不静默吞错。

用法：python3 scripts/ci/rerun_capacity_failures.py <run_id> --dry-run，加注只打印决策不实际复跑；仓库与令牌经托管平台的环境变量注入。
"""

from __future__ import annotations

import json
import os
import subprocess
import sys

CAPACITY_MARKERS = (
    "not acquired by Runner",
    "capacity constraints",
)
SEGFAULT_MARKER = "(signal: 11, SIGSEGV"
RETRYABLE_CONCLUSIONS = frozenset({"failure", "cancelled"})


class ApiUnavailable(Exception):
    """接口、注解或日志读取失败：保守降级为不复跑。"""


def gh_api(endpoint: str):
    out = subprocess.run(
        ["gh", "api", endpoint],
        capture_output=True,
        text=True,
    )
    if out.returncode != 0:
        raise ApiUnavailable(out.stderr.strip() or "gh api failed")
    try:
        return json.loads(out.stdout)
    except json.JSONDecodeError as err:
        raise ApiUnavailable("invalid json from %s: %s" % (endpoint, err)) from err


def job_annotations(repo: str, job_id: int) -> list[str]:
    endpoint = "repos/%s/check-runs/%d/annotations" % (repo, job_id)
    annotations = gh_api(endpoint)
    return [item.get("message", "") for item in annotations]


def job_log(repo: str, job_id: int) -> str:
    out = subprocess.run(
        ["gh", "api", "repos/%s/actions/jobs/%d/logs" % (repo, job_id)],
        capture_output=True,
        text=True,
    )
    if out.returncode != 0:
        raise ApiUnavailable(out.stderr.strip() or "gh api failed")
    return out.stdout


def is_capacity_caused(repo: str, job: dict) -> bool:
    messages = job_annotations(repo, job["id"])
    return any(marker in message for message in messages for marker in CAPACITY_MARKERS)


def is_segfault_caused(repo: str, job: dict) -> bool:
    return SEGFAULT_MARKER in job_log(repo, job["id"])


def is_known_transient(repo: str, job: dict) -> bool:
    return is_capacity_caused(repo, job) or is_segfault_caused(repo, job)


def rerun_failed_jobs(run_id: str, dry_run: bool) -> None:
    repo = os.environ["GITHUB_REPOSITORY"]
    jobs = gh_api("repos/%s/actions/runs/%s/jobs?per_page=100" % (repo, run_id))["jobs"]
    failed = [job for job in jobs if job["conclusion"] in RETRYABLE_CONCLUSIONS]
    if not failed:
        print("ok: no failed or cancelled jobs")
        return
    known_transient = {job["id"]: is_known_transient(repo, job) for job in failed}
    if not all(known_transient.values()):
        unresolved = [job["name"] for job in failed if not known_transient[job["id"]]]
        print(
            "skip: non-transient failures present, keeping the run red: %s" % ", ".join(unresolved)
        )
        return
    if any(job["run_attempt"] != 1 for job in failed):
        print("skip: failed jobs are past the first attempt, no further rerun")
        return
    if dry_run:
        print("dry-run: would rerun failed jobs of run %s" % run_id)
        return
    subprocess.run(
        ["gh", "run", "rerun", run_id, "--failed"],
        check=True,
    )
    print("ok: rerun requested for run %s" % run_id)


def main() -> int:
    if len(sys.argv) < 2:
        print("usage: rerun_capacity_failures.py <run_id> [--dry-run]", file=sys.stderr)
        return 2
    run_id = sys.argv[1]
    dry_run = "--dry-run" in sys.argv[2:]
    try:
        rerun_failed_jobs(run_id, dry_run)
    except ApiUnavailable as err:
        print("skip: api unavailable, keeping the run red: %s" % err)
    except subprocess.CalledProcessError as err:
        print("skip: rerun request failed, keeping the run red: %s" % err)
    return 0


if __name__ == "__main__":
    sys.exit(main())
