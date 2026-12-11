#!/usr/bin/env python3
"""Tests for scripts/fossa-filter.py."""

import json
import os
import subprocess
import sys
import tempfile

FILTER = os.path.join(os.path.dirname(__file__), "fossa-filter.py")


def run_filter(issues):
    """Run the filter on a list of FOSSA issues and return (exit_code, stdout)."""
    with tempfile.NamedTemporaryFile(mode="w", suffix=".json", delete=False) as f:
        json.dump(issues, f)
        f.flush()
        result = subprocess.run(
            [sys.executable, FILTER, f.name],
            capture_output=True, text=True,
        )
    os.unlink(f.name)
    return result.returncode, result.stdout


def test_empty_issues():
    rc, out = run_filter([])
    assert rc == 0, f"Expected 0, got {rc}: {out}"
    assert "0 issue(s)" in out


def test_llvm_exception_filtered():
    issues = [
        {"revisionId": "cargo+cc$1.0.106", "license": "apache-2.0 WITH llvm-exception", "type": "policy_conflict"},
        {"revisionId": "cargo+compiler_builtins$0.1.139", "license": "apache-2.0 WITH llvm-exception", "type": "policy_conflict"},
    ]
    rc, out = run_filter(issues)
    assert rc == 0, f"Expected 0, got {rc}: {out}"
    assert "2 issue(s)" in out


def test_rustix_llvm_exception_filtered():
    issues = [
        {
            "revisionId": "cargo+rustix$1.1.6",
            "license": "apache-2.0 WITH llvm-exception",
            "type": "policy_flag",
        },
    ]
    rc, out = run_filter(issues)
    assert rc == 0, f"Expected 0, got {rc}: {out}"
    assert "1 issue(s)" in out


def test_r_efi_filtered():
    issues = [
        {"revisionId": "cargo+r-efi$4.5.0", "license": "LGPL-2.1-or-later", "type": "policy_flag"},
    ]
    rc, out = run_filter(issues)
    assert rc == 0, f"Expected 0, got {rc}: {out}"


def test_unknown_crate_llvm_exception_not_filtered():
    """An unknown crate with llvm-exception license should NOT be filtered."""
    issues = [
        {"revisionId": "cargo+mystery-crate$0.1.0", "license": "apache-2.0 WITH llvm-exception", "type": "policy_conflict"},
    ]
    rc, out = run_filter(issues)
    assert rc == 1, f"Expected 1, got {rc}: {out}"
    assert "mystery-crate" in out


def test_genuine_issue_not_filtered():
    issues = [
        {"revisionId": "cargo+shady-crate$0.1.0", "license": "GPL-3.0", "type": "policy_conflict"},
    ]
    rc, out = run_filter(issues)
    assert rc == 1, f"Expected 1, got {rc}: {out}"
    assert "1 genuine" in out


def test_mixed_issues():
    issues = [
        {"revisionId": "cargo+cc$1.0.106", "license": "apache-2.0 WITH llvm-exception", "type": "policy_conflict"},
        {"revisionId": "cargo+r-efi$4.5.0", "license": "LGPL-2.1-or-later", "type": "policy_flag"},
        {"revisionId": "cargo+bad-crate$1.0.0", "license": "AGPL-3.0", "type": "policy_conflict"},
    ]
    rc, out = run_filter(issues)
    assert rc == 1, f"Expected 1, got {rc}: {out}"
    assert "1 genuine" in out
    assert "bad-crate" in out


def test_object_wrapper():
    """FOSSA may wrap issues in an object."""
    issues_obj = {"issues": [
        {"revisionId": "cargo+cc$1.0.106", "license": "apache-2.0 WITH llvm-exception", "type": "policy_conflict"},
    ]}
    with tempfile.NamedTemporaryFile(mode="w", suffix=".json", delete=False) as f:
        json.dump(issues_obj, f)
        f.flush()
        result = subprocess.run(
            [sys.executable, FILTER, f.name],
            capture_output=True, text=True,
        )
    os.unlink(f.name)
    assert result.returncode == 0


def test_case_insensitive_license():
    """FOSSA may use different casing for the license ID."""
    issues = [
        {"revisionId": "cargo+cc$1.0.106", "license": "Apache-2.0 WITH LLVM-exception", "type": "policy_conflict"},
    ]
    rc, out = run_filter(issues)
    assert rc == 0, f"Expected 0, got {rc}: {out}"


def test_quinn_proto_patched_cve_filtered():
    """0.11.19 already contains the fix for CVE-2026-145176 (0.11.18)."""
    issues = [
        {
            "revisionId": "cargo+quinn-proto$0.11.19",
            "type": "vulnerability",
            "cve": "CVE-2026-145176",
            "fixedIn": "0.11.18",
        },
    ]
    rc, out = run_filter(issues)
    assert rc == 0, f"Expected 0, got {rc}: {out}"


def test_quinn_proto_unnamed_on_patched_revision_filtered():
    """FOSSA can emit a vulnerability row with no CVE after OSV is clean."""
    issues = [
        {
            "revisionId": "cargo+quinn-proto$0.11.19",
            "type": "vulnerability",
            "cve": None,
            "fixedIn": None,
        },
    ]
    rc, out = run_filter(issues)
    assert rc == 0, f"Expected 0, got {rc}: {out}"


def test_quinn_proto_nvd_range_with_no_safe_version_filtered():
    """CVE-2026-142232 is the gapped-frame flood 0.11.19 already rejects."""
    issues = [
        {
            "revisionId": "cargo+quinn-proto$0.11.19",
            "type": "vulnerability",
            "cve": "CVE-2026-142232",
            "fixedIn": "NO_SAFE_VERSION",
        },
    ]
    rc, out = run_filter(issues)
    assert rc == 0, f"Expected 0, got {rc}: {out}"


def test_quinn_proto_unknown_cve_with_no_safe_version_not_filtered():
    issues = [
        {
            "revisionId": "cargo+quinn-proto$0.11.19",
            "type": "vulnerability",
            "cve": "CVE-2099-0002",
            "fixedIn": "NO_SAFE_VERSION",
        },
    ]
    rc, out = run_filter(issues)
    assert rc == 1, f"Expected 1, got {rc}: {out}"
    assert "CVE-2099-0002" in out


def test_quinn_proto_unknown_cve_not_filtered():
    issues = [
        {
            "revisionId": "cargo+quinn-proto$0.11.19",
            "type": "vulnerability",
            "cve": "CVE-2099-0001",
            "fixedIn": "0.11.20",
        },
    ]
    rc, out = run_filter(issues)
    assert rc == 1, f"Expected 1, got {rc}: {out}"
    assert "CVE-2099-0001" in out


def test_quinn_proto_unparseable_fixed_in_not_filtered():
    issues = [
        {
            "revisionId": "cargo+quinn-proto$0.11.19",
            "type": "vulnerability",
            "cve": None,
            "fixedIn": "see dashboard",
        },
    ]
    rc, out = run_filter(issues)
    assert rc == 1, f"Expected 1, got {rc}: {out}"


def test_quinn_proto_below_patched_line_not_filtered():
    issues = [
        {
            "revisionId": "cargo+quinn-proto$0.11.18",
            "type": "vulnerability",
            "cve": "RUSTSEC-2026-0524",
            "fixedIn": "0.11.19",
        },
    ]
    rc, out = run_filter(issues)
    assert rc == 1, f"Expected 1, got {rc}: {out}"


if __name__ == "__main__":
    tests = [f for f in dir() if f.startswith("test_")]
    passed = 0
    failed = 0
    for t in sorted(tests):
        try:
            globals()[t]()
            print(f"  PASS  {t}")
            passed += 1
        except AssertionError as e:
            print(f"  FAIL  {t}: {e}")
            failed += 1
    print(f"\n{passed} passed, {failed} failed")
    sys.exit(1 if failed else 0)
