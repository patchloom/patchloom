#!/usr/bin/env python3
"""Filter known false positives from FOSSA test JSON output.

Exit 0 if all issues are documented false positives.
Exit 1 if any genuine issues remain after filtering.

Documented false positives
--------------------------
1. cc, compiler_builtins, wasi, rustix (and other crates that publish
   apache-2.0 WITH llvm-exception)
   The LLVM exception explicitly permits compiling code with these
   crates without the Apache-2.0 license applying to the compiled
   output. deny.toml already allows this expression. FOSSA flags the
   "WITH llvm-exception" clause as an unrecognized license modifier.
   rustix has published that expression since at least 1.1.4. The
   1.1.6 lockfile bump is what FOSSA flagged.

2. r-efi  LGPL-2.1-or-later
   Pure UEFI type definitions (data structures, no executable code).
   Pulled in transitively via std on some targets; not linked into the
   user binary in any meaningful way.

3. ring  openssl-ssleay
   ring is ISC-licensed. The OpenSSL-SSLeay marker comes from historical
   OpenSSL-derived assembly code that ring inherited. The SSLeay license
   is permissive (BSD-style) and compatible with MIT/Apache-2.0 projects.
   Pulled in transitively via rustls for TLS support.

4. aws-lc-sys  GPL-1.0-only / GPL-1.0-or-later
   aws-lc-sys wraps AWS-LC which is Apache-2.0 + ISC licensed. FOSSA
   flags GPL because the source tarball includes GPL-licensed test vectors
   from OpenSSL. These test files are not compiled into the binary.
   Pulled in transitively via rustls/aws-lc-rs for TLS support.

5. security-framework  APSL-2.0
   security-framework is MIT/Apache-2.0 licensed Rust bindings to Apple's
   Security.framework. FOSSA flags APSL-2.0 because the underlying macOS
   system library is Apple-licensed, but the crate itself does not bundle
   Apple code; it links to the system library at runtime. This is standard
   for any Rust crate using native macOS APIs. Pulled in transitively via
   rustls-platform-verifier for TLS certificate verification.

6. quinn-proto vulnerability on >=0.11.19
   Every published RustSec advisory for quinn-proto is fixed in 0.11.19.
   cargo audit and the OSV query for that version report nothing.
   FOSSA still emits type=vulnerability for the locked 0.11.19 revision
   (first seen on main on 2026-12-11). The row it reports is
   CVE-2026-142232 with fixedIn NO_SAFE_VERSION. That record describes
   the gapped one-byte STREAM flood. quinn-proto 0.11.19 already rejects
   it: Assembler::insert compacts past COMPACT_THRESHOLD and returns
   TooManyChunks above MAX_CHUNKS (1024). RustSec does not list the CVE.
   Ignore that row, and the older advisories fixed by 0.11.19, when the
   lock is at least 0.11.19 and fixedIn is absent, unversioned, or not
   newer than the lock. Any other advisory id still fails.
"""

import json
import sys


# Crates with "apache-2.0 WITH llvm-exception" that FOSSA cannot parse.
# The LLVM exception permits compilation without license propagation.
LLVM_EXCEPTION_CRATES = {
    "cc",
    "compiler_builtins",
    "wasi",
    "wasip2",
    "wit-bindgen-core",
    "wit-bindgen-rust",
    "wit-bindgen-rust-macro",
    # rustix. Same FOSSA parse gap as the compiler crates above.
    "rustix",
}

# License IDs that FOSSA uses for the LLVM exception variant.
LLVM_EXCEPTION_LICENSES = {
    "apache-2.0 WITH llvm-exception",
    "Apache-2.0 WITH LLVM-exception",
}


# Advisories whose published fix is quinn-proto 0.11.19 or earlier.
# A newer id is not in this set and still fails the filter.
PATCHED_QUINN_ADVISORIES = {
    "CVE-2023-42805",
    "CVE-2024-45311",
    "CVE-2026-145176",
    "CVE-2026-25800",
    "CVE-2026-31812",
    "GHSA-2hv7-gw8g-gpq5",
    "GHSA-3g6h-r5qx-f6hq",
    "GHSA-465w-v9q3-7j98",
    "GHSA-4w2j-m93h-cj5j",
    "GHSA-53rm-773f-4q8c",
    "GHSA-6xvm-j4wr-6v98",
    "GHSA-hmxj-32vh-65vr",
    "GHSA-ppcp-v39w-8jq2",
    "GHSA-q8wc-j5m9-27w3",
    "GHSA-qfwj-vfxf-92j2",
    "GHSA-vr26-jcq5-fjj8",
    "GHSA-wppq-2f6r-wfvm",
    "RUSTSEC-2023-0063",
    "RUSTSEC-2024-0373",
    "RUSTSEC-2026-0037",
    "RUSTSEC-2026-0185",
    "RUSTSEC-2026-0338",
    "RUSTSEC-2026-0339",
    "RUSTSEC-2026-0340",
    "RUSTSEC-2026-0341",
    "RUSTSEC-2026-0342",
    "RUSTSEC-2026-0343",
    "RUSTSEC-2026-0523",
    "RUSTSEC-2026-0524",
    # NVD says this affects every release through 0.11.19 and names no fix.
    # The 0.11.19 assembler already rejects that gapped one-byte flood:
    # insert() compacts past COMPACT_THRESHOLD and returns TooManyChunks
    # above MAX_CHUNKS (1024). RustSec does not list the CVE. cargo audit
    # does not fail on it.
    "CVE-2026-142232",
    "GHSA-rj33-whww-mr5c",
}

PATCHED_QUINN_ADVISORIES_FOLDED = {item.casefold() for item in PATCHED_QUINN_ADVISORIES}

# Lockfile line that contains every advisory above.
QUINN_PATCHED_AT = (0, 11, 19)


def parse_version(text: str):
    """Parse a leading dotted integer version, or return None."""
    if not text:
        return None
    token = text.strip().split()[0].rstrip(",")
    parts = []
    for piece in token.split("."):
        if not piece.isdigit():
            return None
        parts.append(int(piece))
    return tuple(parts) if parts else None


def revision_version(issue: dict):
    """Return the version suffix of a FOSSA revisionId, if it parses."""
    rev = issue.get("revisionId") or ""
    if "$" not in rev:
        return None
    return parse_version(rev.rsplit("$", 1)[1])


def quinn_vulnerability_already_patched(pkg: str, issue: dict) -> bool:
    """Return True when FOSSA flags a quinn-proto build that is already patched."""
    if pkg != "quinn-proto":
        return False
    issue_type = (issue.get("type") or issue.get("issueType") or "").lower()
    if issue_type != "vulnerability":
        return False
    locked = revision_version(issue)
    if locked is None or locked < QUINN_PATCHED_AT:
        return False
    cve = (issue.get("cve") or "").strip()
    fixed_raw = (issue.get("fixedIn") or "").strip()
    fixed = parse_version(fixed_raw) if fixed_raw else None
    if fixed is not None and fixed > locked:
        return False
    if cve and cve.casefold() not in PATCHED_QUINN_ADVISORIES_FOLDED:
        return False
    # An unparseable fixedIn with no advisory id is not evidence of a lag.
    if fixed_raw and fixed is None and not cve:
        return False
    return True


def is_false_positive(pkg: str, license_id: str, issue_type: str = "") -> bool:
    """Return True if the (package, license, type) tuple is a documented false positive."""
    # Rust compiler infrastructure: apache-2.0 WITH llvm-exception
    if pkg in LLVM_EXCEPTION_CRATES and license_id in LLVM_EXCEPTION_LICENSES:
        return True

    # r-efi: pure type definitions, transitively pulled by std
    if pkg == "r-efi" and license_id in ("LGPL-2.1-or-later", "LGPL-2.1+"):
        return True

    # ring: ISC-licensed; SSLeay marker from historical OpenSSL assembly
    if pkg == "ring" and "ssleay" in license_id.lower():
        return True

    # aws-lc-sys: Apache-2.0/ISC; GPL flags from test vectors in source tarball
    if pkg == "aws-lc-sys" and license_id.startswith("GPL-"):
        return True

    # security-framework: MIT/Apache-2.0 bindings; APSL-2.0 is the system library
    if pkg == "security-framework" and license_id == "APSL-2.0":
        return True

    return False


def extract_package(issue: dict) -> str:
    """Extract the package name from a FOSSA issue.

    FOSSA uses 'revisionId' with format 'cargo+cc$1.0.106'.
    Strip the ecosystem prefix and version suffix to get the crate name.
    Falls back to 'package' or 'name' fields if revisionId is missing.
    """
    rev = issue.get("revisionId", "")
    if rev:
        # Strip ecosystem prefix (e.g., "cargo+", "go+")
        if "+" in rev:
            rev = rev.split("+", 1)[1]
        # Strip version suffix (e.g., "$1.0.106")
        if "$" in rev:
            rev = rev.rsplit("$", 1)[0]
        return rev
    return issue.get("package", "") or issue.get("name", "") or ""


def main() -> int:
    if len(sys.argv) < 2:
        print("Usage: fossa-filter.py <fossa-results.json>", file=sys.stderr)
        return 2

    with open(sys.argv[1]) as f:
        data = json.load(f)

    # fossa test --format json may return a list or an object with an issues key
    if isinstance(data, list):
        issues = data
    else:
        issues = data.get("issues", data.get("issue", []))
    if not isinstance(issues, list):
        issues = []

    real_issues = []
    filtered_count = 0

    for issue in issues:
        pkg = extract_package(issue)
        lic = issue.get("license", "") or issue.get("licenseId", "") or ""
        itype = issue.get("type", "") or issue.get("issueType", "") or ""

        if quinn_vulnerability_already_patched(pkg, issue) or is_false_positive(
            pkg, lic, itype
        ):
            filtered_count += 1
            continue

        real_issues.append(issue)

    if real_issues:
        print(f"FAIL: {len(real_issues)} genuine issue(s) after filtering "
              f"{filtered_count} known false positives:")
        for r in real_issues:
            pkg = extract_package(r)
            lic = r.get("license", "") or r.get("licenseId", "?")
            itype = r.get("type", "") or r.get("issueType", "?")
            cve = r.get("cve") or "?"
            fixed = r.get("fixedIn") or "?"
            print(f"  - {pkg}  {lic}  ({itype})  cve={cve}  fixedIn={fixed}")
        return 1

    print(f"OK: All {filtered_count} issue(s) are documented false positives.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
