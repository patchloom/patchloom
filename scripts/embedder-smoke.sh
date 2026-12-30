#!/usr/bin/env bash
# Pre-release embedder smoke: contracts hosts actually hit (not full CI).
# Usage: scripts/embedder-smoke.sh [path-to-patchloom-binary]
set -euo pipefail

BIN="${1:-target/debug/patchloom}"
if [[ ! -x "$BIN" ]]; then
  echo "error: binary not executable: $BIN (run make build first)" >&2
  exit 1
fi

tmpdir=$(mktemp -d)
trap 'rm -rf "$tmpdir"' EXIT

fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "OK: $*"; }

# --- #1694: bare identifier typo must not nuke surrounding syntax ---
printf 'const CONFIGURATION_VALUE_PRIMARY: i32 = 1;\nfn use_it() -> i32 { CONFIGURATION_VALUE_PRIMARY }\n' \
  >"$tmpdir/f.rs"
# Fail-closed fuzzy requires allow_absent_old when old is a typo of the live
# identifier (#1736 / default deny). Opt-in restores host-facing fuzzy apply.
"$BIN" replace CONFIGURATION_VALUE_PRIMRY \
  --new CONFIGURATION_VALUE_SECONDARY --fuzzy --allow-absent-old --apply \
  "$tmpdir/f.rs" >/dev/null
got=$(cat "$tmpdir/f.rs")
echo "$got" | grep -q 'const CONFIGURATION_VALUE_SECONDARY: i32 = 1;' \
  || fail "fuzzy typo lost const/type syntax: $got"
echo "$got" | grep -qx 'CONFIGURATION_VALUE_SECONDARY' \
  && fail "fuzzy typo bare-line replaced: $got"
pass "fuzzy identifier typo preserves syntax (#1694)"

# --- #1695: nested monorepo undo --list sees crate-local sessions ---
mkdir -p "$tmpdir/ws/crates/foo"
printf 'old\n' >"$tmpdir/ws/crates/foo/lib.txt"
"$BIN" --cwd "$tmpdir/ws/crates/foo" replace old --new new --apply lib.txt >/dev/null
list_out=$("$BIN" --cwd "$tmpdir/ws" undo --list 2>/dev/null || true)
echo "$list_out" | grep -qE '[0-9]{10,}' \
  || fail "undo --list from workspace missed nested session: $list_out"
pass "undo --list finds nested monorepo sessions (#1695)"

# --- plan accepts key alias (registry MCP covered by unit/integration) ---
printf '{"server":{"port":8080}}\n' >"$tmpdir/ws/config.json"
cat >"$tmpdir/ws/plan.json" <<'JSON'
{"ops":[{"op":"doc.set","path":"config.json","key":"server.port","value":9090}]}
JSON
"$BIN" --cwd "$tmpdir/ws" tx plan.json --apply >/dev/null
grep -q '9090' "$tmpdir/ws/config.json" || fail "plan key alias did not apply"
pass "plan doc.set accepts key alias (#1696/#1435)"

# --- #1935: --contain path escape JSON error_kind is guard_rejected ---
printf 'x\n' >"$tmpdir/ws/in.txt"
contain_json=$("$BIN" --json --cwd "$tmpdir/ws" --contain read /etc/passwd 2>/dev/null || true)
echo "$contain_json" | grep -q '"error_kind": "guard_rejected"' \
  || echo "$contain_json" | grep -q '"error_kind":"guard_rejected"' \
  || fail "contain escape must set error_kind guard_rejected: $contain_json"
pass "CLI --contain JSON error_kind is guard_rejected (#1935)"

# --- #1947: create without force peels already_exists (not invalid_input) ---
printf 'existing\n' >"$tmpdir/ws/taken.txt"
create_json=$("$BIN" --json --cwd "$tmpdir/ws" create taken.txt --content 'new' 2>/dev/null || true)
echo "$create_json" | grep -q '"error_kind": "already_exists"' \
  || echo "$create_json" | grep -q '"error_kind":"already_exists"' \
  || fail "create dest-exists must set error_kind already_exists: $create_json"
echo "$create_json" | grep -q '"applied": false\|"applied":false' \
  || fail "create dest-exists must set applied:false: $create_json"
# Must not claim invalid_input for dest-exists (hosts branch on kind for force).
echo "$create_json" | grep -q '"error_kind": "invalid_input"' \
  && fail "create dest-exists must not be invalid_input: $create_json"
echo "$create_json" | grep -q '"error_kind":"invalid_input"' \
  && fail "create dest-exists must not be invalid_input: $create_json"
pass "CLI create dest-exists JSON error_kind is already_exists (#1947)"

# --- rename dest-exists peels already_exists (sibling of create) ---
printf 'src\n' >"$tmpdir/ws/rename-src.txt"
printf 'dst\n' >"$tmpdir/ws/rename-dst.txt"
rename_json=$("$BIN" --json --cwd "$tmpdir/ws" rename rename-src.txt rename-dst.txt 2>/dev/null || true)
echo "$rename_json" | grep -q '"error_kind": "already_exists"' \
  || echo "$rename_json" | grep -q '"error_kind":"already_exists"' \
  || fail "rename dest-exists must set error_kind already_exists: $rename_json"
echo "$rename_json" | grep -q '"error_kind": "invalid_input"' \
  && fail "rename dest-exists must not be invalid_input: $rename_json"
echo "$rename_json" | grep -q '"error_kind":"invalid_input"' \
  && fail "rename dest-exists must not be invalid_input: $rename_json"
pass "CLI rename dest-exists JSON error_kind is already_exists"

# --- delete missing peels not_found (host recovery distinct from operation_failed) ---
delete_json=$("$BIN" --json --cwd "$tmpdir/ws" delete no-such-file.txt 2>/dev/null || true)
echo "$delete_json" | grep -q '"error_kind": "not_found"' \
  || echo "$delete_json" | grep -q '"error_kind":"not_found"' \
  || fail "delete missing must set error_kind not_found: $delete_json"
echo "$delete_json" | grep -q '"error_kind": "operation_failed"' \
  && fail "delete missing must not be operation_failed: $delete_json"
echo "$delete_json" | grep -q '"error_kind":"operation_failed"' \
  && fail "delete missing must not be operation_failed: $delete_json"
pass "CLI delete missing JSON error_kind is not_found"

# --- #1963 / #1972: sole binary peels binary (not no_matches / operation_failed) ---
printf 'x\0y' >"$tmpdir/ws/blob.md"
printf 'x\0y' >"$tmpdir/ws/blob.txt"
bin_json=$("$BIN" --json --cwd "$tmpdir/ws" read blob.txt 2>/dev/null || true)
echo "$bin_json" | grep -q '"error_kind": "binary"' \
  || echo "$bin_json" | grep -q '"error_kind":"binary"' \
  || fail "read sole binary must set error_kind binary: $bin_json"
echo "$bin_json" | grep -q '"error_kind": "no_matches"' \
  && fail "read sole binary must not be no_matches: $bin_json"
echo "$bin_json" | grep -q '"error_kind":"no_matches"' \
  && fail "read sole binary must not be no_matches: $bin_json"
md_bin=$("$BIN" --json --cwd "$tmpdir/ws" md dedupe-headings blob.md 2>/dev/null || true)
echo "$md_bin" | grep -q '"error_kind": "binary"' \
  || echo "$md_bin" | grep -q '"error_kind":"binary"' \
  || fail "md sole binary must set error_kind binary: $md_bin"
pass "CLI sole binary JSON error_kind is binary (#1963/#1972)"

# --- #1963: sole invalid UTF-8 peels invalid_encoding ---
printf 'hello \xff world' >"$tmpdir/ws/bad.txt"
enc_json=$("$BIN" --json --cwd "$tmpdir/ws" read bad.txt 2>/dev/null || true)
echo "$enc_json" | grep -q '"error_kind": "invalid_encoding"' \
  || echo "$enc_json" | grep -q '"error_kind":"invalid_encoding"' \
  || fail "read invalid UTF-8 must set invalid_encoding: $enc_json"
echo "$enc_json" | grep -q '"error_kind": "binary"' \
  && fail "invalid UTF-8 must not be binary: $enc_json"
echo "$enc_json" | grep -q '"error_kind":"binary"' \
  && fail "invalid UTF-8 must not be binary: $enc_json"
pass "CLI sole invalid UTF-8 JSON error_kind is invalid_encoding (#1963)"

# --- nested undo still works after contain smoke (sessions already created) ---
# Library-only find_backup_roots is unit-tested; CLI hosts use undo --list (#1695).

# --- #1981: library host refuse helper (CLI cannot exercise this surface) ---
# Derive repo root from this script so `make embedder-smoke` stays one gate.
# Use cargo name filters (substring), not --exact (needs full module path).
# Fail if a filter runs 0 tests (cargo exits 0 on empty filters).
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if [[ ! -f "$REPO_ROOT/Cargo.toml" ]]; then
  fail "could not locate Cargo.toml for library host tests (REPO_ROOT=$REPO_ROOT)"
fi
run_lib_filter() {
  local filter="$1"
  local out
  out=$(cd "$REPO_ROOT" && cargo test --lib --all-features "$filter" -- --test-threads=2 2>&1) || {
    echo "$out" >&2
    fail "library test filter '$filter' failed"
  }
  if ! echo "$out" | grep -qE 'test result: ok\. [1-9][0-9]* passed'; then
    echo "$out" >&2
    fail "library test filter '$filter' ran 0 tests"
  fi
}
# Host compile set (Bline and other crate embedders): no cli/mcp.
run_lib_filter_ast_files() {
  local filter="$1"
  local out
  out=$(cd "$REPO_ROOT" && cargo test --lib --no-default-features --features "ast,files" \
    "$filter" -- --test-threads=2 2>&1) || {
    echo "$out" >&2
    fail "library ast,files filter '$filter' failed"
  }
  if ! echo "$out" | grep -qE 'test result: ok\. [1-9][0-9]* passed'; then
    echo "$out" >&2
    fail "library ast,files filter '$filter' ran 0 tests"
  fi
}
run_lib_filter fuzzy_span_suspicious_default_policy
run_lib_filter replace_in_content_fuzzy_host_refuses
run_lib_filter replace_in_content_fuzzy_near_collision_reports_matched_text
pass "library fuzzy_span_suspicious host contracts (#1981)"

# --- #2064: public refuse_batch_if_suspicious_fuzzy (buffer multi-op hosts) ---
run_lib_filter refuse_batch_if_suspicious_fuzzy_rejects_wide_honesty
run_lib_filter refuse_batch_if_suspicious_fuzzy_after_live_content_edits
pass "library refuse_batch_if_suspicious_fuzzy host contracts (#2064)"

# --- #2168 / #2169: library for_each + lifecycle shell preflight ---
run_lib_filter execute_plan_for_each_expands_without_cli
run_lib_filter execute_plan_for_each_zero_match_is_no_match
run_lib_filter execute_plan_for_each_expands_before_path_guard
run_lib_filter execute_plan_guard_refuses_format_redirect
run_lib_filter refuse_lifecycle_shell_metas_rejects_redirects_and_substitutions
pass "library for_each expand + lifecycle shell preflight (#2168/#2169)"

# --- #2170-#2176: patch dest helpers + git copy ---
run_lib_filter patch_dest_helpers_public
run_lib_filter apply_patch_file_copy_creates_dest_keeps_source
run_lib_filter apply_patch_file_copy_refuses_existing_dest
pass "library patch dest preflight + git copy (#2170/#2171/#2172)"

# --- #2031-#2033: path-only non-text + apply_fragment_to_file + honesty ctors ---
run_lib_filter file_rename_binary_path_only
run_lib_filter file_rename_invalid_utf8_path_only
run_lib_filter file_delete_binary_path_only
run_lib_filter file_rename_force_binary_over_existing
run_lib_filter file_rename_moves_real_directory
run_lib_filter execute_plan_file_rename_moves_real_directory
run_lib_filter file_rename_directory_preview_reports_change
run_lib_filter doc_set_if_exists_missing_file_is_soft_ok
run_lib_filter apply_fragment_to_file_after
run_lib_filter content_edit_honesty_constructors
pass "library path-only rename/delete + apply_fragment + honesty constructors (#2031-#2033)"

# --- #2219 / #2220: Begin Patch + SEARCH/REPLACE unique apply ---
run_lib_filter apply_begin_patch_update_unique
run_lib_filter apply_begin_patch_update_ambiguous
run_lib_filter apply_begin_patch_add_delete_move
run_lib_filter apply_begin_patch_mixed_grammar
run_lib_filter apply_begin_patch_dest_exists
run_lib_filter apply_begin_patch_path_guard
run_lib_filter apply_search_replace_unique_ok
run_lib_filter apply_search_replace_multi_match_no_write
run_lib_filter apply_search_replace_replace_all
run_lib_filter apply_search_replace_empty_search
run_lib_filter apply_search_replace_missing_file
run_lib_filter apply_search_replace_path_guard
pass "library Begin Patch + SEARCH/REPLACE unique apply (#2219/#2220)"

# --- #2444 / #2445 / #2446 / #2449: public *_or_timeout deadline peels ---
# Substring filter: one cargo invocation must run every
# `*_or_timeout_deadline_is_parse_timeout` test (N>=1). Hosts call
# these, not crate-private try_*. Empty-vec / Option APIs stay empty.
# Run the host compile set too (ast,files; no cli). Remapper tests
# stayed green while public adapters hid a 5s deadline.
run_lib_filter or_timeout_deadline_is_parse_timeout
run_lib_filter_ast_files or_timeout_deadline_is_parse_timeout
pass "library public *_or_timeout deadline peels parse_timeout (#2444/#2445/#2446/#2449)"

# --- #2790 / #2791 / #2792: byte file ops, external backup store, entry hash ---
run_lib_filter file_create_bytes_force_nul_restores_and_keeps_hardlink
run_lib_filter file_append_bytes_invalid_utf8_appends
run_lib_filter byte_file_edit_
run_lib_filter file_replace_bytes_
run_lib_filter backup_store_outside_project_apply_skips_patchloom
run_lib_filter sha256_hex_for_delete_rename
run_lib_filter_ast_files file_create_bytes_force_nul_restores_and_keeps_hardlink
run_lib_filter_ast_files file_append_bytes_invalid_utf8_appends
run_lib_filter_ast_files byte_file_edit_
run_lib_filter_ast_files file_replace_bytes_
run_lib_filter_ast_files backup_store_outside_project_apply_skips_patchloom
run_lib_filter_ast_files sha256_hex_for_delete_rename
pass "library byte writes, external backup store, and delete/rename hash (#2790/#2791/#2792/#2890)"

echo "embedder-smoke: all checks passed"
