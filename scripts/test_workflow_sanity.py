#!/usr/bin/env python3
"""Lock CI workflow-sanity job, path filter, and pinned linters (#2279)."""
from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CI = ROOT / ".github" / "workflows" / "ci.yml"
MAKEFILE = ROOT / "Makefile"
ZIZMOR = ROOT / ".github" / "zizmor.yml"


def fail(msg: str) -> int:
    print(msg, file=sys.stderr)
    return 1


def check_republish_empty_version_tag(path: Path) -> str | None:
    text = path.read_text(encoding="utf-8")
    name = path.name
    marker = 'if [ -n "${INPUT_VERSION}" ]; then'
    if text.count(marker) != 1:
        return f"{name}: explicit version branch must occur once"
    start = text.find(marker)
    else_at = text.find("\n          else\n", start)
    if else_at < 0:
        return f"{name}: missing else after the explicit version branch"
    explicit = text[start:else_at]
    needles = (
        'version="${INPUT_VERSION#v}"',
        'version="${version#patchloom-v}"',
        'tag="patchloom-v${version}"',
    )
    positions = [explicit.find(needle) for needle in needles]
    if any(pos < 0 for pos in positions) or positions != sorted(positions):
        return f"{name}: explicit version must strip v, then patchloom-v, then set the tag"
    if "gh release view" in explicit:
        return f"{name}: explicit version must not call gh release view"
    assign = (
        "tag=$(gh release view --repo patchloom/patchloom --json tagName --jq .tagName)"
    )
    if text.count(assign) != 1:
        return f"{name}: empty version must read gh JSON field tagName"
    if "--jq .tag_name" in text or "-q .tag_name" in text:
        return f"{name}: empty version must not select .tag_name"
    assign_at = text.find(assign)
    guard = 'if [ -z "${tag}" ] || [ "${tag}" = "null" ]; then'
    guard_at = text.find(guard, assign_at)
    exit_at = text.find("exit 1", guard_at if guard_at >= 0 else assign_at)
    strip_at = text.find('version="${tag#patchloom-v}"', assign_at)
    download_at = text.find('gh release download "${tag}"', assign_at)
    if not (0 <= assign_at < guard_at < exit_at < strip_at < download_at):
        return (
            f"{name}: empty or null tagName must exit 1 before "
            "GITHUB_OUTPUT and gh release download"
        )
    on_block = text.split("jobs:", 1)[0]
    if "tagName" not in on_block:
        return f"{name}: version input description must name tagName"
    return None


def isolate_job(text: str, name: str) -> str | None:
    match = re.search(rf"(?ms)^  {re.escape(name)}:.*?(?=^  [A-Za-z0-9_-]+:|\Z)", text)
    if not match:
        return None
    return match.group(0)


def _job_if(job: str) -> str:
    match = re.search(r"(?ms)^    if:.*?(?=^    [A-Za-z0-9_-]+:)", job)
    return match.group(0) if match else ""


def _first_step(job: str) -> str:
    steps_at = job.find("\n    steps:\n")
    if steps_at < 0:
        return ""
    rest = job[steps_at:]
    match = re.search(r"(?ms)^      - (?:name:|uses:).*?(?=^      - |\Z)", rest)
    return match.group(0) if match else ""


def test_codeql_does_not_pass_when_changes_did_not_succeed(security: str) -> str | None:
    """codeql-run, trivy, and dependency-review must not skip-success when the
    paths filter failed, was cancelled, or was abandoned. Docs-only, private,
    and a skipped changes job stay as they are (#2816)."""
    bad = ("failure", "cancelled", "abandoned")
    scan_jobs = ("codeql-run", "trivy", "dependency-review")
    for name in scan_jobs:
        job = isolate_job(security, name)
        if job is None:
            return f"could not isolate the {name} job"
        job_if = _job_if(job)
        if "needs.changes.result == 'skipped'" not in job_if:
            return f"{name} must still run the scan when changes is skipped"
        if "needs.changes.outputs.code == 'true'" not in job_if:
            return f"{name} must still run the scan when code changes"
        if "needs.changes.result == 'success'" in job_if:
            return f"{name} must stay skipped for a docs-only changes success"
        for result in bad:
            if f"needs.changes.result == '{result}'" not in job_if:
                return (
                    f"{name} can skip successfully when changes is {result}; "
                    "that skip must not happen"
                )
        step = _first_step(job)
        if "exit 1" not in step:
            return f"{name} must fail in its first step before any scan"
        for result in bad:
            if result not in step:
                return f"{name} first step must fail when changes is {result}"
        if "needs.changes.result == 'skipped'" in step:
            return f"{name} must not fail the scan when changes is skipped"
        if re.search(r"uses:\s+\S", step):
            return f"{name} first step must exit before any action scan"
    for name in ("codeql-run", "dependency-review"):
        job = isolate_job(security, name)
        if job is None or "!github.event.repository.private" not in _job_if(job or ""):
            return f"{name} must stay skipped on private repos"
    gate = isolate_job(security, "codeql-gate")
    if gate is None:
        return "could not isolate the codeql-gate job"
    if '"$RESULT" = "skipped"' in gate:
        return "codeql-gate must not fail a skipped scan"
    # A paths-filter failure used to skip codeql-run. The gate then saw
    # skipped and exited 0. The scan jobs now fail, so the gate's failure
    # check has to be what stops that result.
    if '[ "$RESULT" = "failure" ]' not in gate or "exit 1" not in gate:
        return "codeql-gate must exit 1 when changes did not succeed and the scan failed"
    return None


def check_codeql_gate(security: str) -> str | None:
    match = re.search(r"(?ms)^  codeql-gate:.*?(?=^  [A-Za-z0-9_-]+:|\Z)", security)
    if not match:
        return "could not isolate the codeql-gate job"
    job = match.group(0)
    cond = (
        '[ "$RESULT" = "failure" ] || [ "$RESULT" = "cancelled" ] '
        '|| [ "$RESULT" = "abandoned" ]'
    )
    if cond not in job:
        return "codeql-gate must exit 1 when the scan fails, is cancelled, or is abandoned"
    if '"$RESULT" = "skipped"' in job:
        return "codeql-gate must not fail a skipped scan"
    return None


def check_mcp_publisher_pin(registry: str) -> str | None:
    if "releases/latest" in registry:
        return "publish-mcp-registry.yml must not use releases/latest"
    if "v1.8.26" in registry or "0236fbded8db89b856ac1497158895350e29343e57d6106647ee30cd570af2e6" in registry:
        return "publish-mcp-registry.yml must not pin mcp-publisher v1.8.26"
    step_match = re.search(
        r"(?ms)^      - name: Install mcp-publisher\n.*?(?=^      - name: |\Z)",
        registry,
    )
    if not step_match:
        return "could not isolate Install mcp-publisher"
    step = step_match.group(0)
    required = (
        "releases/download/v1.8.27/",
        "mcp-publisher_linux_amd64.tar.gz",
        "a3cf5c66cc4c3fedaff7734482a6b3d043c8a420c5fa2726768e5c6d71fdd48b",
        "sha256sum -c",
    )
    for needle in required:
        if needle not in step:
            return f"Install mcp-publisher must include {needle}"
    sha_at = step.find("sha256sum -c")
    # The asset name contains ".tar.gz" before the checksum. The extract
    # command is what must follow sha256sum.
    tar_at = step.find("tar -xzf")
    help_at = step.find("./mcp-publisher")
    if not (0 <= sha_at < tar_at and sha_at < help_at):
        return "Install mcp-publisher must run sha256sum -c before tar and ./mcp-publisher"
    banned = ("releases/latest", "uname", "$(", "| tar", "continue-on-error", "|| true")
    for needle in banned:
        if needle in step:
            return f"Install mcp-publisher must not contain {needle}"
    return None


def main() -> int:
    ci = CI.read_text(encoding="utf-8")
    makefile = MAKEFILE.read_text(encoding="utf-8")

    if "workflow-sanity:" not in ci:
        return fail("ci.yml must define a workflow-sanity job")
    if ".github/workflows/**" not in ci:
        return fail("ci.yml path filter must include .github/workflows/**")
    if ".github/actions/**" not in ci:
        return fail("ci.yml path filter must include .github/actions/**")
    if "workflows:" not in ci:
        return fail("ci.yml must expose a workflows paths-filter output")
    if "needs.changes.outputs.workflows == 'true'" not in ci:
        return fail("workflow-sanity must gate on needs.changes.outputs.workflows")
    if "actionlint" not in ci or "zizmor" not in ci:
        return fail("workflow-sanity must run actionlint and zizmor")
    if re.search(r"actionlint@latest|zizmor@latest", ci):
        return fail("do not install actionlint or zizmor at @latest")
    if "zizmor@1.30.0" not in ci:
        return fail("pin zizmor@1.30.0 (not @latest)")
    if "actionlint_1.7.12" not in ci and "actionlint@1.7.12" not in ci:
        return fail("pin actionlint 1.7.12 (release tarball or install-action)")
    if "sha256sum -c" not in ci:
        return fail("workflow-sanity must verify the actionlint tarball with sha256sum -c")
    if "8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8" not in ci:
        return fail(
            "pin actionlint 1.7.12 tarball sha256 "
            "8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8"
        )
    if "needs.workflow-sanity.result" not in ci:
        return fail("aggregate ci job must fail when workflow-sanity fails")
    ci_job_match = re.search(r"(?ms)^  ci:\n.*\Z", ci)
    if not ci_job_match:
        return fail("could not isolate the aggregate ci job")
    ci_job = ci_job_match.group(0)
    if not re.search(r"^    needs:.*\bchanges\b", ci_job, re.M):
        return fail("aggregate ci job must need the changes job")
    if "CHANGES: ${{ needs.changes.result }}" not in ci_job:
        return fail("aggregate ci job must read needs.changes.result")
    if '"$CHANGES"' not in ci_job:
        return fail("aggregate ci gate must read the changes result")
    if not re.search(r"^    needs:.*\bsemver-checks\b", ci_job, re.M):
        return fail("aggregate ci job must need the semver-checks job")
    if "needs.semver-checks.result" not in ci_job:
        return fail("aggregate ci job must read needs.semver-checks.result")
    if '"$SEMVER"' not in ci_job:
        return fail("aggregate ci gate must read the semver-checks result")
    if (
        '[ "$r" = "failure" ] || [ "$r" = "cancelled" ] || [ "$r" = "abandoned" ]'
        not in ci_job
    ):
        return fail(
            "aggregate ci gate must exit when a job fails, is cancelled, or is abandoned"
        )
    if "exit 1" not in ci_job:
        return fail("aggregate ci gate must exit 1 on failure, cancelled, or abandoned")
    job_match = re.search(
        r"(?ms)^  workflow-sanity:.*?(?=^  [A-Za-z0-9_-]+:|\Z)",
        ci,
    )
    if not job_match:
        return fail("could not isolate the workflow-sanity job")
    job = job_match.group(0)
    if "timeout-minutes:" not in job:
        return fail("workflow-sanity must set timeout-minutes")
    if "persist-credentials: false" not in job:
        return fail("workflow-sanity must set persist-credentials: false")
    if "harden-runner" not in job:
        return fail("workflow-sanity must use harden-runner")
    if not ZIZMOR.is_file():
        return fail(".github/zizmor.yml is required for documented suppressions")
    if "workflow-sanity-test:" not in makefile:
        return fail("Makefile must define workflow-sanity-test")
    check_line = next(
        (line for line in makefile.splitlines() if line.startswith("check:")),
        "",
    )
    if "workflow-sanity-test" not in check_line:
        return fail("make check must include workflow-sanity-test")
    check_fast_line = next(
        (line for line in makefile.splitlines() if line.startswith("check-fast:")),
        "",
    )
    if "workflow-sanity-test" not in check_fast_line:
        return fail("make check-fast must include workflow-sanity-test")
    rust_cache = (ROOT / ".github" / "actions" / "setup-rust" / "action.yml").read_text(
        encoding="utf-8"
    )
    if "github.event_name == 'schedule'" not in rust_cache:
        return fail("setup-rust save-if must include schedule so main seeds the cache (#2433)")
    if "github.event_name == 'merge_group'" not in rust_cache:
        return fail(
            "setup-rust save-if must include merge_group so queue builds seed the cache (#2433)"
        )
    security = (ROOT / ".github" / "workflows" / "security.yml").read_text(encoding="utf-8")
    codeql_err = check_codeql_gate(security)
    if codeql_err:
        return fail(codeql_err)
    changes_err = test_codeql_does_not_pass_when_changes_did_not_succeed(security)
    if changes_err:
        return fail(changes_err)
    for name in ("publish-chocolatey.yml", "publish-scoop.yml"):
        republish_err = check_republish_empty_version_tag(ROOT / ".github" / "workflows" / name)
        if republish_err:
            return fail(republish_err)
    registry = (ROOT / ".github" / "workflows" / "publish-mcp-registry.yml").read_text(
        encoding="utf-8"
    )
    publisher_err = check_mcp_publisher_pin(registry)
    if publisher_err:
        return fail(publisher_err)
    print(
        "ok: workflow-sanity job, path filter, pinned linters, "
        "republish tagName, codeql-gate abandoned, and mcp-publisher pin"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
