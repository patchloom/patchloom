# Patchloom Reference

This is the reference for Patchloom's meaningful commands, actions, operations, and notable command modes.

- Start with [Quickstart](../getting-started/quickstart.md) if you want a first success.
- Read [Core Concepts](../getting-started/concepts.md) for shared semantics like write modes, exit codes, and transaction behavior.
- Use this file when you need to choose the right feature or mode for a job, or when a pull request adds meaningful CLI surface and the docs coverage test expects it here.

## Global behaviors

Patchloom has a small set of global features that shape how other commands behave.

### Agent JSON

JSON and errors use one path contract:

- A path field is the path you typed. Separators are `/`.
- A missing file is `failed to read {that path}`.
- A file that does not parse is `parsing {that path}`.
- A `replace` that matches nothing is `no_matches`, or a `refused` row with `reason: "no_matches"`, including when another replace wrote the same file.

Command sections below follow this contract.

### Write modes

Patchloom write commands default to preview mode. The canonical semantics live in [Core Concepts](../getting-started/concepts.md#write-modes). The sections below focus on when to choose each mode.

<!-- ref:write-flag:diff -->
### `--diff`

- **What it does:** Prints the unified diff for a write command without mutating files.
- **Use when:** You want a human review step before applying a change, or you want to inspect the exact patch Patchloom would write.
- **Prefer instead:** Use `--check` for CI pass or fail behavior, or `--apply` to actually write files.

<!-- ref:write-flag:apply -->
### `--apply`

- **What it does:** Writes the requested change to disk.
- **Use when:** You have already previewed the change, or you trust the command and want the mutation to happen now.
- **Prefer instead:** Use `--diff` when reviewing, or `--check` when you only need a clean or dirty signal.
- **Not from project config:** `[defaults] apply` in `.patchloom.toml` is ignored. Write mode is `--apply` / `--check` / `--diff` / `--confirm` only.

<!-- ref:write-flag:check -->
### `--check`

- **What it does:** Calculates whether a write command would change files and returns exit code 2 when changes are pending.
- **Use when:** You are wiring Patchloom into CI, pre-commit validation, or agent workflows that should fail on drift.
- **Prefer instead:** Use `--diff` when you need the actual patch text, or `--apply` when you want the mutation.

<!-- ref:write-flag:confirm -->
### `--confirm`

- **What it does:** Shows the diff preview, then prompts `Apply? [Y/n]` on stderr. If confirmed, applies the change; if declined, exits without writing.
- **Use when:** You want a single-command preview-then-apply workflow instead of running the command twice.
- **Prefer instead:** Use `--apply` when scripting (no interactive prompt), or `--diff` when you only want the preview.

`--apply` and `--check` conflict with each other (and with `--confirm`). `--diff` is **not** exclusive: you can pass `--diff --apply` to print a unified diff after a successful write. When none of `--apply`, `--check`, or interactive confirm is used, the default is **preview** (show what would change without writing; exit 2 when changes would occur). When `--confirm` is used and stdin is not a TTY, the command shows the preview without prompting.

### Write policy flags

These flags shape how written content is normalized before it reaches disk.

<!-- ref:write-flag:ensure-final-newline -->
### `--ensure-final-newline`

- **What it does:** Ensures non-empty written files end with `\n`.
- **Use when:** You want simple newline hygiene on every touched file without running a separate cleanup command.
- **Prefer instead:** Use `tidy fix` when the goal is repo cleanup, not just normalization of files already being edited.

<!-- ref:write-flag:normalize-eol -->
### `--normalize-eol`

- **What it does:** Normalizes written line endings to `keep`, `lf`, `crlf`, or `cr`.
- **Use when:** A repo or downstream tool expects a specific line ending convention.
- **Prefer instead:** Use `--respect-editorconfig` when the repo already declares the desired convention there.

<!-- ref:write-flag:trim-trailing-whitespace -->
### `--trim-trailing-whitespace`

- **What it does:** Removes trailing spaces and tabs from touched lines before writing.
- **Use when:** You want text cleanup to happen automatically as part of another write command.
- **Prefer instead:** Use `tidy fix` when the goal is to sweep existing files for whitespace problems.

<!-- ref:write-flag:respect-editorconfig -->
### `--respect-editorconfig`

- **What it does:** Reads `.editorconfig` when present and applies matching write policy (`insert_final_newline`, `end_of_line`, `trim_trailing_whitespace`, and `charset`). `charset = utf-8-bom` ensures a leading UTF-8 BOM; `charset = utf-8` does not insert one (and strips a leading BOM). `tidy` writes `utf-16le` and `utf-16be` back when the file already has that BOM. A file with no UTF-16 BOM is not transcoded. Create and replace still refuse those charsets.
- **Use when:** The repo already encodes formatting policy in `.editorconfig` and Patchloom should follow it automatically.
- **Prefer instead:** Use explicit write flags, or `tx` `write_policy`, when the command should be self-contained and not depend on repo metadata.

<!-- ref:write-flag:collapse-blanks -->
### `--collapse-blanks`

- **What it does:** Collapses consecutive blank lines into a single blank line after writing. Useful after line deletion to prevent double-blank gaps.
- **Use when:** You are deleting lines (e.g. with `replace --whole-line --new ''`) and want to clean up the resulting blank line runs.
- **Prefer instead:** Omit when consecutive blank lines are intentional (e.g. section separators in code).

<!-- ref:write-flag:format -->
### `--format`

- **What it does:** Runs a shell command after every successful `--apply` write. Intended for formatters (e.g. `prettier --write .`, `cargo fmt`).
- **Use when:** The repo has an autoformatter and you want Patchloom to invoke it after each mutation so files stay formatted.
- **Prefer instead:** Omit when the formatter is already run separately, or when using `--diff`/`--check` modes (the command only fires on `--apply`).
- **Failure behavior:** Non-zero exit or timeout exits **1** with `error_kind: "format_failed"` under `--json`/`--jsonl`. The write may already be on disk; JSON includes `backup_session` when a session was created, plus `applied: true` (canonical; #1831), `write_applied: true` (deprecated alias), `files_changed`, and `files[].path` for written paths (#1795). Use `undo` or re-run the formatter.
- **Containment:** Under `--contain`, the command (including `[defaults] format` / `[format] command`) is scanned with the same shell-metacharacter refuse as plan lifecycle. Pipelines, `;`, redirects, and substitutions are `guard_rejected` and are not executed. Plain formatters such as `cargo fmt` still run. Without `--contain`, trusted local format is unchanged.

<!-- ref:write-flag:format-timeout -->
### `--format-timeout`

- **What it does:** Sets the maximum time in seconds the `--format` command is allowed to run before being killed. Defaults to 30 seconds.
- **Use when:** The formatter is slow (e.g. large monorepo) and the default 30 second timeout is insufficient.
- **Prefer instead:** Keep the default unless the formatter demonstrably needs more time.
- **Failure behavior:** Exceeding the timeout kills the formatter process tree and exits **1** with `error_kind: "format_failed"` (same envelope as a failing `--format` command). A background process that keeps the command's stderr open after the shell exits is covered by the same deadline. Patchloom kills that process tree and returns. It does not wait on the pipe.
- **Where the command comes from:** A `.patchloom.toml` in the working directory, or in a parent inside the same git repository, can set `[defaults] format` and `[format]`. Outside a git repository, a parent config still applies write policy, but those format commands (including `auto` and `by_extension`) are dropped. A symlink `.patchloom.toml` is refused and its target is not read. A parse error names the config path and the first error line only.

<!-- ref:write-flag:no-format -->
### `--no-format`

- **What it does:** Disables post-write formatting even if configured in `.patchloom.toml` (via `[format] auto = true` or `[defaults] format`).
- **Use when:** You want to skip formatting for a single invocation without changing the project config.
- **Prefer instead:** Omit when you want the configured formatter to run normally.

### Output and scope flags

These flags affect how Patchloom reports results or chooses which files to touch.

<!-- ref:global-flag:json -->
### `--json`

- **What it does:** Emits one machine readable JSON document for the command result.
- **Use when:** Another tool, script, or agent needs structured output instead of human oriented text.
- **Prefer instead:** Use `--jsonl` when you want one JSON object per result line for streaming style consumers.

<!-- ref:global-flag:jsonl -->
### `--jsonl`

- **What it does:** Emits one compact JSON value per result line instead of one aggregate document.
- **Use when:** A command naturally yields multiple result records, or you want compact machine-readable output from single-result commands like `create`, `delete`, `rename`, `status`, `tx`, `explain`, or `undo`.
- **Prefer instead:** Use `--json` when you want one aggregate document for the whole command.

<!-- ref:global-flag:quiet -->
### `--quiet`

- **What it does:** Suppresses non-JSON human readable output.
- **Use when:** Only the exit code or the file mutation matters and extra stdout noise would get in the way.
- **Prefer instead:** Use `--json` when another tool still needs structured output.

<!-- ref:global-flag:cwd -->
### `--cwd`

- **What it does:** Sets the working directory used to resolve relative paths for operation targets **and** meta-input files: `tx` plan files, `batch` ops files, `patch` patch files, `explain` plan files, and `--files-from` list files (absolute meta paths are unchanged).
- **Use when:** You are invoking Patchloom from outside the target repo, or you want scripts to behave predictably regardless of the caller's current directory. Example: `patchloom --cwd /repo batch ops.txt` finds `/repo/ops.txt`.
- **Prefer instead:** Use a plan level `cwd` in `tx` when the directory choice should travel with the plan itself, but keep it inside the invocation root. Relative plan `cwd` values resolve from the caller's working directory (`--cwd` or the process cwd), not from the plan file location.
- **Not a sandbox:** Without `--contain`, paths may escape via `../` or absolute paths. MCP always enforces containment; use `--contain` for the same on CLI. On Windows, drive-relative dests (`C:foo`) and root-relative dests (`\foo`) are `invalid_input`: they ignore `--cwd` (process current directory on that drive, or the drive root).

<!-- ref:global-flag:contain -->
### `--contain`

- **What it does:** Rejects file paths that escape the working directory (via `../`, absolute paths that resolve **outside** the workspace, or symlinks that resolve outside the workspace). Uses `PathGuard` with **`AllowIfContained`**: absolute paths that canonicalize under `--cwd` (or the process cwd) are allowed so agents may pass absolutized paths. Mirrors library-style containment for **reads and writes**: explicit paths on `search` / `read` / `replace` / `create` / `delete` / `rename` / `append` / `prepend` / `patch` / `md` / `doc` / `tidy` / `ast` (list, read, rename, validate, search, refs, deps, map, impact, diff, replace) / `status` / `tx` / `batch` (including binary/case-only rename). Also applies to **meta-input files**: `tx`/`explain` plan files, `batch` ops files, `patch` patch files, and `--files-from` list files (so a list path cannot open `/etc/passwd` or `../outside.txt` under `--contain`). MCP tool `path` arguments use the same **`AllowIfContained`** rule (always on); prefer relative paths.
- **Use when:** An agent or automation should not be able to read or write outside `--cwd` (or the process cwd). Pair with `--cwd` for a workspace root.
- **Default:** Off. CLI remains unrestricted for human scripts (same trust model as `make` / `sh`).
- **Prefer instead:** Use the MCP server when the agent already has MCP tools; containment is always on there (in-workspace absolute paths allowed; outside-workspace paths and `../` escapes are rejected).
- **Format hooks:** Config and `--format` shell commands are run through the same metacharacter refuse as plan `format`/`validate` (`refuse_lifecycle_shell_metas`). `curl|sh` and `;` are not executed.
- **Guarded reads:** With `--contain`, these reads are checked before the bytes are loaded: git `copy from` (apply, MCP `apply_patch`, and `patch check`), Begin Patch `check`, `patch merge --check`, `md lint-agents`, `md dedupe-headings`, and batch `@path` file payloads. A workspace symlink that points outside the tree is rejected.

<!-- ref:global-flag:glob -->
### `--glob`

- **What it does:** Restricts candidate files by one or more glob patterns. Patterns match either the basename or the path relative to the input root, so `sub/*.txt` matches files under a searched `sub/` directory.
- **Use when:** A command should only see a narrow file type or subtree, even if the input path is broader.
- **Prefer instead:** Use `--files-from` when another tool has already determined the exact file list.

| Form | Scope | Use |
|------|-------|-----|
| dest `*.txt` | Current directory only | CLI `search` / `replace` / `tidy` dest (Windows/PowerShell pass it through; Unix shells expand it before exec) |
| dest `**/*.txt` | Recursive dest glob | Nested files as a search/replace/tidy dest |
| `--glob '*.txt'` | Filter after walking dest roots | Nested files under `.` or `src/` |
| plan `path` | One file or directory | Never `*.txt`. Use replace `"glob": "*.txt"` or plan-level `for_each.glob` |

<!-- ref:global-flag:exclude -->
### `--exclude`

- **What it does:** Excludes paths matching the given glob patterns (applied after .gitignore and any custom ignore files). May be repeated. Complements `--glob`.
- **Use when:** You want to layer additional excludes (e.g. `target/**` or build artifacts) on top of custom ignore files / `.gitignore` for search, replace, or tidy.
- **Parity:** Matches `SearchOptions.exclude_patterns` and the library `collect_file_paths_with_ignores` precedence.
- **Directory prune:** A directory is skipped only when every descendant would match. A basename glob such as `_*` still walks a directory that contains a file the glob does not match.

<!-- ref:global-flag:ignore-file -->
### `--ignore-file`

- **What it does:** Specifies additional gitignore-style ignore files (e.g. `.agentignore`, `.cursorignore`) to respect during file collection. May be repeated.
- **Use when:** LLM agents or projects use tool-specific ignore files and want CLI / tx / MCP search (and replace/tidy) to honor the same layered ignores as the pure-library API.
- **Parity:** Matches `SearchOptions.custom_ignore_filenames`.

<!-- ref:global-flag:files-from -->
### `--files-from`

- **What it does:** Reads the target file list from a file, or from stdin when passed `-`. A relative list path is resolved under `--cwd` when that flag is set (absolute list paths are unchanged). Paths **inside** the list are still resolved against `--cwd` / the process cwd as usual, and under `--contain` each listed path must stay in the workspace.
- **Exact paths only:** Each line is one file path. Directory entries are skipped (not walked). Blank lines are ignored. Lines whose first non-whitespace character is `#` are comments and are ignored (#1811; gitignore-style). Paths that literally start with `#` are not supported.
- **No walk fallback:** An empty list (or only blanks) is `invalid_input` (exit 1). Patchloom does **not** report a successful empty inventory and does **not** walk `.`. A non-empty list that matches nothing still names `--files-from` in the no-matches message rather than bare `.`.
- **Failure behavior:** An empty list is `invalid_input`. A missing list file is `not_found`. Invalid UTF-8 (including a UTF-16 BOM) and a UTF-16 list without a BOM (NUL bytes that are still valid UTF-8) are `invalid_input`, not `not_found` of the listed names. On Windows, a drive-relative (`C:ok.txt`), root-relative (`\ok.txt`), trailing-dot, or ADS (`ok.txt:Zone.Identifier`) line is `invalid_input` of that dest (same peel as `create`); the list file is not named as missing. When every listed dest is a missing relative path (`nope.txt`), search/replace still report all-missing `not_found` of the `--files-from` list scope, not of each dest.
- **Use when:** Another tool already selected the exact paths and Patchloom should operate only on that set.
- **Prefer instead:** Use `--glob` for pattern based scoping, or direct path arguments when the target set is already small and obvious.

<!-- ref:global-flag:color -->
### `--color`

- **What it does:** Controls when ANSI color codes appear in output. `auto` (default) enables color when stdout is a terminal and the `NO_COLOR` environment variable is not set. `always` forces color even when piped. `never` disables color unconditionally.
- **Use when:** You need to override the default terminal detection, for example forcing color into a pager or disabling it in a terminal that renders escape codes literally.
- **Prefer instead:** Set the `NO_COLOR` environment variable when you want a global, tool-agnostic way to disable color across all CLI tools.

<!-- ref:global-flag:color-explicit -->
### `color_explicit` (internal)

- **What it does:** True when `--color` was present on the command line (including `--color auto`). Distinguishes an explicit choice from the default so empty `NO_COLOR` does not override a user-set `--color`.
- **Use when:** Dispatch needs to know whether color was requested. Not a CLI flag.
- **Prefer instead:** Pass `--color always` or `--color never` when you want to override terminal detection.

<!-- ref:global-flag:write-command -->
### `write_command` (internal)

- **What it does:** True after write flags are merged onto a write subcommand. Read-only commands leave this false so config `[defaults]` apply/check/diff cannot enable writes on search or read.
- **Use when:** Config merge needs to know the command mutates files. Not a CLI flag.
- **Prefer instead:** Use a write subcommand (`replace`, `tx`, `undo`) when you intend to mutate files.

<!-- ref:global-flag:format-config -->
### `format_config` (internal)

- **What it does:** Carries the per-extension formatter configuration loaded from `.patchloom.toml` (`[format.by_extension]` table) so that post-write formatting can run the correct formatter for each file type.
- **Use when:** You configure `[format] auto = true` and `[format.by_extension]` in `.patchloom.toml`. The field is populated automatically; it is not set via CLI flags.

<!-- ref:global-flag:verbose -->
### `--verbose`

- **What it does:** Prints diagnostic messages to stderr prefixed with `[patchloom]`. Shows which operations are running, search parameters, selector path evaluation steps, and MCP tool call timing. Can also be enabled by setting the `PATCHLOOM_LOG` environment variable to any value.
- **Use when:** A command produces unexpected results and you need to see what Patchloom is doing internally without reading source code.
- **Prefer instead:** Use `--json` when you need machine-readable output for downstream tools.

### Exit codes

Use [Core Concepts](../getting-started/concepts.md#exit-codes) as the canonical exit code table. When integrating Patchloom into CI or agent workflows, branch on exit codes instead of parsing human readable output.

## Commands

These are the main entry points. If you are deciding between commands, start here.

<!-- ref:command:search -->
## `search`

- **What it does:** Searches text files with literal or regex matching, optional context, counts, and file only results. JSON paths use `/`, including nested files on Windows. A directory walk skips binary and invalid UTF-8 files. Naming one explicit binary file fails with `error_kind: "binary"` (exit 1). Naming one explicit invalid UTF-8 file fails with `error_kind: "invalid_encoding"` (exit 1).
- **Use when:** You need to locate candidate edits, audit repo state, or narrow inputs before changing files. For AI agents, native search/grep tools are typically faster for simple pattern matching.
- **Prefer instead:** Use `replace` for actual text mutation, or `doc`, `md`, or `patch` when you already know the structured change you want.
- **Failure behavior:** Pattern miss on existing roots exits `3` with `error_kind: "no_matches"`. When every explicit path root (or non-stdin `--files-from` entry) is missing, exit `1` with `error_kind: "not_found"`. Empty pattern, incompatible flags (`-l` with `-L`, `--unique`, invalid regex) use `invalid_input`. Search `--unique` is rejected with a pointer at `replace --unique` (search is read-only).
- **Related:** `--glob`, `--files-from`, `replace`

<!-- ref:command:replace -->
## `replace`

- **What it does:** Performs mechanical string replacement across one or many text files, with literal or regex matching. A directory walk skips binary and invalid UTF-8 files. Naming one explicit binary file fails with `error_kind: "binary"` (exit 1). Naming one explicit invalid UTF-8 file fails with `error_kind: "invalid_encoding"` (exit 1). Regex `^` and `$` use the same line ends as `search` (LF, CRLF, and a lone CR), including mid-file CR. A path that contains `..` is opened at the resolved file even when the lexical spelling is absent.
- **Use when:** You are doing a rename, version bump, boilerplate rewrite, or another string level change where plain text semantics are enough. For AI agents doing single-file replacements, native search_replace tools are typically faster; use patchloom `replace` inside `tx` plans when batching multiple file edits.
- **Prefer instead:** Use `doc` for structured data, `md` for heading aware markdown, or `patch` when you already have a unified diff.
- **Failure behavior:** Soft pattern miss exits `3` with `error_kind: "no_matches"`; `--unique` multi-match exits `5` with `ambiguous`. All-explicit-path-missing (or all-missing `--files-from` list) exits `1` with `not_found`. Empty `--files-from` (empty list file or empty stdin) exits `1` with `invalid_input` (not pattern miss; #1796). Validation failures and invalid regex patterns use `invalid_input`.
- **Multi-path honesty:** Explicit multi-file lists report zero-match paths under `refused[]` with `reason: no_matches` while applying matches on other paths (#1792). Missing explicit paths soft-skip under `skipped[]` on CLI (partial apply); MCP `batch_replace` hard-fails missing paths and rolls back (#1793). Under `--json`/`--jsonl`, missing-path stderr lines are suppressed when paths are already in `skipped[]` (#1797). `--fuzzy` and context replace of a `..` spelling update the resolved file and do not report that spelling as `no_matches` when the write happened.
- **Related:** `search`, `tx`, `apply-fragment`

<!-- ref:command:apply-fragment -->
## `apply-fragment`

- **What it does:** Applies a freeform text fragment with a **required** placement anchor. Strips Morph-style lazy marker lines such as `// ... existing code ...` from `--fragment`, then inserts after/before an anchor or replaces a unique `old` span. Dry-run by default. **Morph** here means [MorphLLM Fast Apply](https://www.morphllm.com/) (a cloud apply product); Patchloom only reuses the common marker style and does not call Morph's API.
- **Use when:** An agent emitted a Morph-class lazy snippet but you know a unique placement (after/before/old). Prefer this over guessing without anchors.
- **Flags:** Exactly one of `--after`, `--before`, or `--old`. Provide text via `--fragment` or `--stdin`. Default uniqueness: fail when the anchor matches more than once. Pass `--allow-non-unique` only when multi-match is intentional (plan/MCP field is `unique`, default `true`). A fragment without a trailing newline is still placed on its own line next to a whole-line or indented whole-line anchor; the anchor's indent is copied (including when the `--after`/`--before` text itself includes those leading spaces). A trailing newline on `--fragment` after a whole-line `--after` does not insert a blank line.
- **Prefer instead:** `replace` for exact known spans; `ast replace` / `ast rename` for code structure; never a cloud Morph merge for offline deterministic hosts.
- **Failure behavior:** Missing placement or empty fragment after strip → `invalid_input` (exit 1). Anchor miss → `no_matches` (exit 3). Multi-match with default unique → `ambiguous` (exit 5). Preview without `--apply` → exit 2 when changes would apply.
- **Related:** `replace`, `tx` plan op `apply.fragment`, MCP `apply_fragment`, `docs/plans/morph-gap-matrix.md`

<!-- ref:command:patch -->
## `patch`

- **What it does:** Checks or applies a unified diff, a Codex `*** Begin Patch` document (Add / Update / Delete / Move), or an Aider SEARCH/REPLACE / DiffFenced document.
- **Use when:** The change already exists as a patch, Begin Patch envelope, or SEARCH/REPLACE document, or you want stale context detection instead of search and replace semantics.
- **Paths:** A relative patch file path is resolved under `--cwd`. Paths *inside* the unified diff are also resolved against `--cwd`. Git dest prefixes `a/` and `b/` also accept `a\` and `b\`.
- **Prefer instead:** Use `replace`, `doc`, or `md` when you want to describe the mutation directly instead of carrying a diff artifact.
- **Related:** `patch check`, `patch apply`, `patch merge`, `tx patch.apply`

<!-- ref:command:md -->
## `md`

- **What it does:** Performs heading aware markdown edits for sections, bullets, tables, and AGENTS linting. Write subcommands (and `lint-agents`) accept multiple files and honor `--glob` / `--files-from` as an include walk. A dest like `*.md` is `invalid_input`, not dest-glob expand. `move-section` stays single-file.
- **Use when:** Documentation needs semantic markdown edits that should not depend on raw byte offsets. Use `--glob` to edit every matching markdown file in one command.
- **Prefer instead:** Use `replace` for simple line level edits, or `patch` for exact diff application.
- **Related:** `md` actions, `tx` markdown operations

<!-- ref:command:doc -->
## `doc`

- **What it does:** Performs parser backed JSON, YAML, and TOML queries and mutations. Write subcommands honor `--glob` / `--files-from` as an include walk. `doc set --glob '**/package.json' version 2.0.0` treats the two positionals as selector and value. A dest like `*.json` is `invalid_input`, not dest-glob expand.
- **Use when:** Config or metadata changes should operate on keys and arrays instead of brittle text matching. Use `--glob` to set the same key in every matching file.
- **Prefer instead:** Use `replace` for plain text, `md` for markdown, or `patch` for existing diffs.
- **Related:** `doc` actions, `tx` document operations

<!-- ref:command:tidy -->
## `tidy`

- **What it does:** Checks or fixes trailing whitespace, line endings, and final newlines in text files. A directory walk skips binary and invalid UTF-8 files. Naming one explicit binary file fails with `error_kind: "binary"` (exit 1). Naming one explicit invalid UTF-8 file fails with `error_kind: "invalid_encoding"` (exit 1).
- **Use when:** You need repo text normalization, or a CI guard for basic text tidiness.
- **Failure behavior:** `tidy fix` with both `--dedent` and `--indent` exits `1` with `error_kind: "invalid_input"` under `--json`/`--jsonl`. An unusable spec value is rejected the same way, before any file is read: `--dedent` accepts `auto`, `tab`, or a non-negative integer, and `--indent` accepts `tab` or a non-negative integer (`auto` is dedent-only). `0` is a deliberate no-op, not an error. Numeric dedent counts leading whitespace *characters*, so indents made of multi-byte whitespace (U+00A0, U+3000) are handled per character rather than per byte. When every explicit path root is missing, exit `1` with `error_kind: "not_found"` (not vacuous clean success). Pending tidy issues under `tidy check` exit `2` (`CHANGES_DETECTED`).
- **Prefer instead:** Use write policy flags when the cleanup should only apply to files already being touched by another command.
- **Related:** `tidy check`, `tidy fix`, `tx tidy.fix`

<!-- ref:command:append -->
## `append`

- **What it does:** Appends content to the end of an existing file. If the file does not end with a newline, one is inserted before the appended content. Exactly one of `--content` or `--stdin` is required. Fails if the file does not exist (unlike `create`).
- **Use when:** Adding tests, changelog entries, rules, or any content to the end of a file without reading the entire file to find a unique anchor.
- **Failure behavior:** Missing file exits `1` with `error_kind: "not_found"`; bad flags, a directory, a dangling symlink, a symlink to a directory, or a FIFO use `invalid_input` (JSON envelopes). A symlink to a regular text file is followed and the target is updated. A symlink to a binary file (NUL in the first 8 KiB) is `error_kind: "binary"` and is not written.
- **Prefer instead:** Use `replace` when the insertion point is not the end of the file.
- **Related:** `create`, `prepend`, `tx file.append`

<!-- ref:command:prepend -->
## `prepend`

- **What it does:** Prepends content to the beginning of an existing file. Exactly one of `--content` or `--stdin` is required. Fails if the file does not exist or if the target is a directory.
- **Use when:** Adding headers, copyright notices, shebang lines, or any content to the beginning of a file without reading the entire file to find a unique anchor.
- **Failure behavior:** Same as `append`: `not_found` / `invalid_input` under `--json`/`--jsonl`.
- **Prefer instead:** Use `replace` when the insertion point is not the beginning of the file.
- **Related:** `append`, `create`, `tx file.prepend`

<!-- ref:command:create -->
## `create`

- **What it does:** Creates a file from literal content or stdin. Exactly one of `--content` or `--stdin` is required. Passing both is rejected with `--content and --stdin cannot be combined`, and passing neither is rejected with `either --content or --stdin must be provided`. Directory targets are rejected in all modes. When combined with `--confirm` and `--json` or `--jsonl`, the structured output includes `applied: true|false` so callers can tell whether the prompt was accepted.
- **Use when:** Generating a new tracked file is the whole task, or one step in a larger transaction. For AI agents creating a single file, native file creation tools are typically faster; use `file.create` inside `tx` plans when bundling with other edits.
- **Failure behavior:** Existing file without `--force` exits `1` with `error_kind: "already_exists"`. A symlink destination is not overwritten, including when the path contains `..`, and the message does not say to pass `--force`. Append and prepend still follow the file. Bad flags and non-file targets use `invalid_input`. On Windows, a trailing `\` or `/` on the dest is the same dest without those slashes (`keep.txt\\` is `keep.txt`), so an existing file is `already_exists` and is not unlinked. Pre-write failures under `--json`/`--jsonl` set `applied: false`.
- **Prefer instead:** Use `doc`, `md`, or `replace` when the file already exists and only needs edits.
- **Related:** `delete`, `tx file.create`

<!-- ref:command:delete -->
## `delete`

- **What it does:** Removes a file, symlink, FIFO, socket, or device node. Directory targets are rejected in all modes. Symlinks are unlinked without following the target (including dangling links and symlink-to-dir). When combined with `--confirm` and `--json` or `--jsonl`, the structured output includes `applied: true|false` so callers can tell whether the prompt was accepted.
- **Use when:** A file should disappear outright and no other atomic edits are needed. For AI agents deleting a single file, native delete tools are typically faster; use `file.delete` inside `tx` plans when bundling with other edits.
- **Failure behavior:** Missing file exits `1` with `error_kind: "not_found"`; directory targets use `invalid_input`. Pre-write failures under `--json`/`--jsonl` set `applied: false`.
- **Prefer instead:** Use `tx file.delete` when the removal must be bundled atomically with other changes.
- **Related:** `create`, `tx file.delete`

<!-- ref:command:rename -->
## `rename`

- **What it does:** Moves (renames) a file, real directory, symlink, FIFO, socket, or device node from one path to another. Files and real directories can be renamed. An existing file destination without `--force` is `already_exists`. A directory rename does not overwrite, and renaming a file onto a directory is `invalid_input`. Symlinks (including dangling and symlink-to-dir) are moved as directory entries without following the target, so write policies never rewrite the link target. When combined with `--confirm` and `--json` or `--jsonl`, the structured output includes `applied: true|false` so callers can tell whether the prompt was accepted.
- **Use when:** A file or directory needs to be relocated and no other atomic edits are needed. Use `file.rename` inside `tx` plans when bundling with other edits.
- **Failure behavior:** Missing source exits `1` with `error_kind: "not_found"`. An existing file destination without `--force` uses `already_exists`. Directory rename does not overwrite. A directory destination for a file rename is `invalid_input`. Pre-write failures under `--json`/`--jsonl` set `applied: false`.
- **Prefer instead:** Use `tx file.rename` when the rename must be bundled atomically with other changes.
- **Related:** `create`, `delete`, `tx file.rename`

<!-- ref:command:tx -->
## `tx`

- **What it does:** Runs multiple operations atomically, then optional format and validate steps.
- **Use when:** Editing 3 or more files in one task. Batches N operations into 1 tool call, eliminating agent round-trips. Also provides atomicity, rollback, and format/validate lifecycle. For AI agents, this is the primary speed advantage: one call instead of N.
- **Failure behavior:** A missing plan file names the path you typed (`failed to read missing.json`), not the resolved directory. A failed `..` resolve on doc, read, markdown, replace, search, or tidy uses the same `error_kind` as file create, delete, and rename for that OS error (`not_found` when the resolve itself is not found).
- **JSON status:** Preview (default), `--diff`, and `--check` with pending changes report `status: "changes_detected"` and exit `2`. Applied success reports `status: "success"` and exit `0`. Do not treat `ok: true` alone as "applied."
- **Prefer instead:** Use standalone commands when one direct operation is enough.
- **Related:** [examples](https://github.com/patchloom/patchloom/tree/main/examples), `tx` fields, `tx` operations

<!-- ref:command:batch -->
## `batch`

- **What it does:** Executes multiple operations from a simple line-oriented format. Each line is one operation with positional arguments (e.g., `doc.set config.json version "2.0.0"`). Internally builds a tx plan and delegates to the tx engine.
- **Use when:** Editing multiple files and the JSON tx plan format is too verbose. The line format covers 38 operations (doc.set, doc.delete, doc.merge, doc.ensure, doc.append, doc.prepend, doc.update, doc.move, doc.delete_where, replace with optional flags, file.append, file.prepend, file.create, file.delete, file.rename, md.upsert_bullet, md.table_append, md.replace_section, md.insert_after_heading, md.insert_after_section, md.insert_before_heading, md.move_section, md.dedupe_headings, md.lint_agents, tidy.fix, ast.rename, ast.replace, ast.replace_symbol, ast.delete_symbol, ast.rewrite_signature, ast.insert, ast.wrap, ast.imports, ast.reorder, ast.group, ast.move, ast.extract_to_file, ast.split) with minimal syntax. For AI agents, this is faster to generate than a full JSON plan.
- **Paths:** A relative ops file path is resolved under `--cwd` (same as `tx` plan files). Paths *inside* ops lines are also resolved against `--cwd`.
- **Replace order:** Batch `replace` is `replace PATH OLD NEW` (not CLI `replace OLD --new NEW path`). CLI flag `--new` (and plan-shaped `--from`/`--to`) is rejected with a PATH OLD NEW hint; path-last positionals also fail with a parse hint when the third token is an existing file. Bare `old=`/`new=` (and `from=`/`to=`) prefixes on those tokens are peeled.
- **`--if-exists`:** Optional on `replace`, `doc.set`, and `file.delete`. Soft-skips a missing file (and, for `doc.set`, a missing selector) so sibling lines still apply.
- **Plan-shaped keys:** Optional `key=value` prefixes on positionals are peeled so pasted plan/MCP keys do not become file bytes: file `content=`/`body=`/`path=`, md `heading=`/`content=`/`bullet=`/`row=` plus `md.move_section`/`md.dedupe_headings`/`md.lint_agents` `path=`/`before=`/`after=`, `file.rename` `from=`/`to=`, `ast.rename`/`ast.replace`/`ast.replace_symbol`/`ast.delete_symbol`/`ast.rewrite_signature` `old=`/`new=`/`symbol=`/`content=`/`parameters=`/`return_type=`, `ast.insert`/`ast.wrap`/`ast.group`/`ast.move`/`ast.extract_to_file`/`ast.split` `inside=`/`after=`/`before=`/`position=`/`wrapper=`/`preamble=`/`module=`/`target=`/`source=`/`order=`, doc `selector=`/`key=`/`value=`/`predicate=`, and `tidy.fix` `path=`.
- **`@path` payloads:** On `ast.insert` content, `ast.wrap` wrapper/preamble, and `ast.group` preamble, a token that is exactly `@path` is read from that file. Missing files fail closed (`not_found`). `@` inside other quoted source is not treated as a file. Under `--contain`, that path is checked before the file is opened.
- **Quoting:** Double-quoted tokens allow only `\"` and `\\`. Sequences like `\n` are **literal** (not newlines). Prefer `tx` / MCP JSON for multi-line content, or put real newlines outside one-line quoted strings.
- **Values (doc.set and friends):** After quote removal, each value token is parsed as JSON. Batch `doc.set f.json v "2.0"` still stores a **number** because the token text is `2.0`. Force a string with nested JSON quotes: `doc.set f.json v "\"2.0\""`, or use `tx` / MCP with `"value": "2.0"`. Same rule as CLI `doc set` (see agent-rules note).
- **Failure behavior:** A missing batch file names the path you typed. See [Agent JSON](#agent-json). Line parse failures (unknown op, bad arity, bad quotes, CLI-order replace) exit `4` (`PARSE_ERROR`) with `error_kind: "parse_error"` and `applied: false` under `--json`/`--jsonl`. Too many operations (over the hard cap) exits `1` with `invalid_input`. Runtime op failures use the shared tx exit codes. Preview with changes uses the same `status: "changes_detected"` / exit `2` contract as `tx`. A `replace` that matches nothing in a file another line did change still applies the hit, and `--json` lists that path in `refused` with `reason: "no_matches"`.
- **Prefer instead:** Use `tx` when you need format/validate lifecycle steps, strict mode, multi-line content, or operations not supported by the line format (patch.apply, replace with regex/nth, search, read).
- **Related:** `tx`

<!-- ref:command:list-files -->
## `list-files`

- **What it does:** Lists files under one or more roots using the same ignore, `--exclude`, and `--glob` rules as `search`. `.gitignore` applies even when the folder is not a git checkout. A `.gitignore` above a checkout is not applied inside that checkout. Caps results (`--max-results`, default 500) and reports `truncated` / `total_matched` when capped. `--max-depth` prunes the walk at each root. `--include-hidden` includes dotfiles (still never walks `.git` / `.patchloom`). `--json` / `--jsonl` emit the same report shape as MCP `list_files`. A root that contains `..` is the resolved directory: a directory symlink is followed before `..` is collapsed, matching `read` and `search`.
- **Use when:** An agent needs a bounded directory inventory without a second filesystem MCP, or a human wants the same ignore-aware listing as MCP `list_files`.
- **Failure behavior:** When every explicit root is missing, exit `1` with `error_kind: "not_found"`. Empty or whitespace-only paths, `--max-depth 0`, and an empty `--files-from` list exit `1` with `error_kind: "invalid_input"`. An empty list is not an empty directory.
- **Related:** `search`, `status`

<!-- ref:command:read -->
## `read`

- **What it does:** Prints the contents of one or more files, optionally restricted to a line range. `--lines` uses the same numbering as `search` (LF, CRLF, and a lone CR). Selected slices are joined with LF. Multiple files get `==> path <==` separators in text mode, a JSON array in `--json` mode, and one object per line in `--jsonl` mode.
- **Use when:** An agent needs to inspect one or several files before deciding on an edit. For AI agents, native read_file tools are typically faster for single-file reads.
- **Failure behavior:** Invalid `--lines` exits `1` with `error_kind: "invalid_input"`. When every path is missing, exit `1` with `error_kind: "not_found"`. When every explicit `--lines` range is past EOF, exit `3` with `error_kind: "no_matches"`. When every path is a directory or other non-file, exit `1` with `error_kind: "invalid_input"`. A mix of failures exits `1` and prefers `binary`, then `invalid_encoding`, then `invalid_input`, otherwise `not_found`. Partial success still exits `1` after emitting the successful reads. Those errors are not limited to missing files.
- **Prefer instead:** Use `search` when you need pattern matching, or `doc get` when the file is structured and you want a single value.

## Library API

Patchloom can be used as a Rust library (disable default `cli` feature for smaller dep). See `patchloom::api` (search_directory with context/globs/max_results, replace_text, read, `doc_get` / `doc_keys` / `doc_len`, etc) and `execute_plan` for tx. Full details and examples in crate docs and README "Embedding as a library". Recent expansions (#779 etc) and hygiene (#784) improved coverage.

- **Related:** `search`, `doc get`, `doc keys`, `doc len`

<!-- ref:command:status -->
## `status`

- **What it does:** Shows which files have uncommitted changes compared to git HEAD. This command is git-backed, so it must run inside a git repository.
- **Internal paths:** Entries under `.patchloom/` (backup sessions from `--apply`) are omitted so status reflects user project files, not Patchloom's undo store.
- **Use when:** An agent needs a quick summary of the working tree before committing, staging, or choosing which files to process. For AI agents, native git status or terminal commands are typically equivalent.
- **Failure behavior:** Outside a git repository (or if `git status` fails) exits `1` with `error_kind: "invalid_input"` under `--json`/`--jsonl`, and prints a `git init` hint in text mode.
- **Prefer instead:** Use `git status` directly when you need full git porcelain output or staging details (including untracked `.patchloom/` if you care about it).
- **Related:** `search`, `read`, `undo`

<!-- ref:command:undo -->
## `undo`

- **What it does:** Previews or restores files from a backup created by a previous write `--apply`. Before any `--apply` write, patchloom saves originals under `.patchloom/backups/<timestamp>/`. **Default is dry-run** (same singularity as other write commands): bare `patchloom undo` prints what would be restored, exits `2` (`CHANGES_DETECTED`), and does not change files. Pass `--apply` to restore (exit `0`). There is no `--latest`; without `--session`, the most recent backup is used. Dry-run JSON includes `status: "changes_detected"` and a `hint` field reminding agents to pass `--apply`. On case-insensitive filesystems (Windows NTFS, default macOS APFS), undo after a case-only rename (`Hello.txt` to `hello.txt`) restores the original directory-entry casing (#2345).
- **Use when:** An `--apply` operation produced an undesirable result and you want to revert. Especially useful when the working tree was not committed before applying changes.
- **Notable flags:**
  - `--list` shows available backup sessions. `--json` emits `{ "items": [...], "warnings": [...] }` (each item still has `timestamp`, `project_root`, `file_count`, `entries`). An in-project session ignores `project_root` on restore, and only a marked external store uses it as the write root. `--jsonl` emits one session object per line, then a `type: warnings` trailer when listing warnings exist (no stderr).
  - `--session <timestamp>` targets a specific session (defaults to most recent).
  - `--path <rel>` (repeatable) restores only those session files. An unknown path is `no_matches` and does not restore the rest. The session is kept (not removed) when `--path` is set. A path argument is matched after the same resolve used for the write: a relative path is joined to the session project, `..` is applied only after directory symlinks are followed, and the manifest still stores that resolved name.
  - `--apply` actually restores files (required for a real restore; omitted = preview only).
- **Failure behavior:** No backup sessions (`--list` empty, or restore with no sessions) exits `3` (`NO_MATCHES`) with `error_kind: "no_matches"`. If session directories exist but none have a readable `manifest.json`, `--list` exits `1` with `error_kind: "invalid_input"` (not `no_matches`) and the warning text (including the path) in the error message. A `--session` id that is not a directory under `.patchloom/backups/` (or a session directory in a marked external store) is not a session; undo reports `no_matches` and does not remove a project directory of that name.
- **Agent trap:** Do not treat exit `2` from bare `undo` as a completed restore. Re-run with `--apply`.
- **Prefer instead:** Use `git checkout` or `git stash` when working in a committed git repo.
- **Related:** `tx`, `replace`, `tidy`

<!-- ref:command:explain -->
## `explain`

- **What it does:** Parses a tx plan (JSON, YAML, or TOML) and prints a numbered, human-readable summary of each operation. A missing plan is `failed to read missing.json`. A plan that does not parse is `parsing bad.json`. Supports `--json` and `--jsonl` for structured output, plus `--stdin` for piped input. If both a path and `--stdin` are provided, stdin takes precedence and the path is ignored. Stdin parse errors say `parsing stdin`.
- **Use when:** A user or agent wants to review what a tx plan will do before running `tx --apply`. Converts machine-readable plan format into plain English descriptions.
- **Prefer instead:** Use `tx` directly (without `--apply`) to see the actual diff preview. Use `explain` when you want a quick overview without touching any files.
- **Related:** `tx`, `batch`

<!-- ref:command:schema -->
## `schema`

- **What it does:** Exports the complete registry of patchloom operations with JSON Schemas, tier-filtered subsets, and LLM-ready system prompt fragments. Each operation is annotated with a minimum capability tier (weak, medium, strong).
- **Use when:** You are building an AI agent that uses patchloom programmatically and need machine-readable operation schemas, or you want to generate a system prompt tailored to a specific model tier.
- **Notable flags:**
  - `--format json|prompt` (default: `json`): `json` outputs operation schemas as JSON, `prompt` outputs markdown suitable for LLM system prompts.
  - `--tier weak|medium|strong`: Filter operations by minimum capability tier. Help lists these as the only allowed values (clap enum; no `small`/`large` aliases).
  - `--examples`: Include usage examples in JSON output (omitted by default).
- **Prefer instead:** Nothing; this is the only programmatic way to discover available operations and their schemas.
- **Related:** `agent-rules`, `mcp-server`

<!-- ref:command:agent-rules -->
## `agent-rules`

- **What it does:** Prints an end-user AGENTS.md that teaches AI agents how to use patchloom. Includes command reference, exit codes, write modes, transaction plan format, and usage examples.
- **Use when:** You are setting up a project where agents should use patchloom for file operations and need an AGENTS.md or SKILL.md that describes patchloom's interface.
- **Notable flags:**
  - `--mode cli|mcp|all` (default: `all`): `cli` omits MCP section, `mcp` omits CLI shell examples, `all` includes everything.
  - `--platform linux|windows|all` (default: `all`): `linux` uses heredocs and single-quote syntax, `windows` uses file arguments and double-quote escaping, `all` shows both.
- **Prefer instead:** Nothing; this is the only way to generate the end-user agent documentation.
- **Related:** `completions`, `mcp-server`

<!-- ref:command:init -->
## `init`

- **What it does:** Sets up patchloom in the current project: creates `AGENTS.md` if needed, otherwise appends the rules to an existing agent instructions file, prints shell completion instructions, detects MCP configuration opportunities, and ensures `.gitignore` ignores `.patchloom/` (undo backups). When `.vscode/` or `.cursor/` already exists, it prints ready-to-copy `.vscode/mcp.json` or `.cursor/mcp.json` snippets.
- **Use when:** You just installed patchloom and want a single command to configure a project instead of running `agent-rules`, `completions`, and MCP setup separately.
- **Notable flags:**
  - `-y, --yes`: Skip confirmation prompts and auto-accept all actions (agent rules + shell completions install).
  - With global `--json` / `--jsonl`: agent-rules create/append is auto-accepted without `-y` so agent bootstrap does not report `ok: true` with `agent_rules: skipped` (#1833). Shell completion install still requires `-y` / interactive confirm.
  - Without `-y` and without `--json`/`--jsonl`, a non-interactive decline does not write `AGENTS.md` and reports `agent_rules: skipped_use_yes` (stderr names `--yes` / `--json`).
- **Prefer instead:** `agent-rules` if you only need the rules text, or `completions` if you only need shell completions.
- **Related:** `agent-rules`, `completions`, `mcp-server`, `status`, `undo`

<!-- ref:command:mcp-server -->
## `mcp-server`

- **What it does:** Starts an MCP (Model Context Protocol) server, exposing patchloom operations as structured tool calls. Supports stdio (default) and Streamable HTTP transport (with `--http`). Included by default in all builds.
- **Use when:** An MCP-capable AI agent can call patchloom tools directly via structured tool calls instead of constructing shell commands. Use `--http` for remote agents.
- **Notable flags:**
  - `--log <path>`: Log tool calls to a JSONL file (also settable via `PATCHLOOM_MCP_LOG` env var).
  - `--http`: Use Streamable HTTP transport instead of stdio.
  - `--host <addr>` (default: `127.0.0.1`): Bind address (requires `--http`). Non-loopback binds require `--bearer-token` or `--allow-unauthenticated`.
  - `--port <port>` (default: `8080`): Bind port (requires `--http`).
  - `--bearer-token <token>`: Require `Authorization: Bearer` on Streamable HTTP (requires `--http`). When the flag is omitted, `PATCHLOOM_MCP_BEARER_TOKEN` is used. The flag wins and does not read the environment. A non-loopback bind may use this instead of `--allow-unauthenticated`. TLS does not replace the token.
  - `--allow-unauthenticated`: Permit HTTP on a non-loopback bind with no token. Does not turn off `--bearer-token` when both are set.
  - `--allowed-host <name>`: Extra Host header name or IP to accept (requires `--http`; repeatable). The Host allowlist stays on for non-loopback binds. Defaults are `localhost`, `127.0.0.1`, and `::1`.
  - `--tls-cert <path>` / `--tls-key <path>`: TLS certificate and key PEM files for HTTPS (requires `--http`; both must be provided together).
- **Environment:** `PATCHLOOM_MCP_SURFACE=core|full` (env only; no CLI flag). Unset or `full` keeps the full inventory (product default). `core` registers the 12-tool pack for small agents. See [README.md](../../README.md) (MCP / coding agents).
- **Failure behavior:** Invalid bind address, TLS config, an empty, whitespace, or non-UTF-8 bearer token, or an unauthenticated non-loopback `--host` without `--bearer-token` or `--allow-unauthenticated` fails startup with `error_kind: "invalid_input"` and does not listen.
- **Prefer instead:** Use the CLI directly when the agent does not support MCP, or when patchloom is invoked from scripts and CI.
- **Related:** `batch`, `tx`

<!-- ref:command:completions -->
## `completions`

- **What it does:** Generates shell completion scripts for bash, zsh, fish, or elvish.
- **Use when:** You are installing Patchloom into an interactive shell and want faster command discovery.
- **Prefer instead:** Nothing, if Patchloom is only used from scripts or ephemeral CI runners.
- **Related:** [installation guide](../getting-started/installation.md)

<!-- ref:command:ast -->
## `ast`

- **What it does:** AST-aware operations on source code (22 languages, including HTML and CSS). Subcommands: `list` (extract symbol definitions), `read` (read a symbol by name), `rename` (rename identifiers, skipping strings/comments), `validate` (syntax validation), `search` (structural queries), `refs` (find references), `deps` (extract imports), `map` (ranked repo map via PageRank), `diff` (structural diff vs git refs), `impact` (transitive impact analysis), `replace` (scoped text replacement within a symbol, or within one node kind when `--kind` is set and the symbol is omitted), `replace-symbol` (replace a whole symbol span including leading docs/attributes), `delete-symbol` (remove a whole symbol span and collapse surrounding blanks), `insert` (insert source after/before/inside a symbol), `wrap` (wrap symbols or a line range), `imports` (add/remove/dedupe imports), `reorder` (reorder symbols), `group` (move symbols into a module), `move` (move symbols to another file), `extract-to-file` (extract one symbol to a new file), `split` (distribute symbols across files), `rewrite-signature` (rewrite a function signature). `list`, `read`, `replace`, `replace-symbol`, `delete-symbol`, and `validate` use the same line numbering as `search` (LF, CRLF, and a lone CR). A path containing `..` is opened at the resolved file for list, read, validate, search, refs, deps, map, impact, and diff, on the CLI and the MCP tools, and deps of one explicit binary file fails with `binary` (invalid UTF-8 with `invalid_encoding`), a directory stays a walk, `--glob` uses the resolved path, and git diff uses the repo-relative resolved name. When the resolved worktree leaf is missing, `ast diff` still asks git with that repo-relative name instead of reporting the path as outside the working directory. Directory JSON paths use `/` on Windows. `--kind` keeps a nested match on its parent instead of repeating that symbol.
- **Use when:** You need to list, read, rename, validate, search, or analyze symbols with structural awareness (skip strings, comments, and documentation). Especially useful for rename operations where the old name appears inside strings that should not be changed, and for impact analysis before refactoring. Use `replace-symbol` / `delete-symbol` when the whole definition (not a text snippet inside it) is the edit. Use `insert` / `wrap` / `imports` / `reorder` / `group` / `move` / `extract-to-file` / `split` / `rewrite-signature` when the matching plan op should run from the CLI.
- **Prefer instead:** Use `replace --word-boundary` for quick identifier renames when AST precision is not required. Use a language server (LSP) when cross-file type-aware rename is needed.
- **Related:** [`replace`](#replace), [`search`](#search)

## Command modes

These are meaningful command-specific modes that change how a top-level command behaves, even though they are not separate subcommands.

<!-- ref:search-mode:files-with-matches -->
### `search --files-with-matches`

- **What it does:** Emits only file paths that contain at least one match.
- **Use when:** You need a path list to feed into another tool or command instead of the matching lines themselves.
- **Prefer instead:** Use `search --count` when per-file match totals matter, or plain `search` when the matching lines matter.

<!-- ref:search-mode:files-without-match -->
### `search --files-without-match`

- **What it does:** Emits only file paths that contain no matches (`-L`, same as grep `-L`). Combining with `--files-with-matches` (`-l`) or `--count` (`-c`) is `invalid_input`. When every scanned file contains the pattern, CLI `--json` and MCP `search_files` with `files_without_match` return `error_kind: no_matches` (CLI exit 3) and an empty `files` list. The error text is `no files without matches for 'PATTERN' in SCOPE` (not a content-miss "no matches" line, and not a `-i` tip). That is not a tool crash.
- **Use when:** You need the complement of `--files-with-matches`: files in the scan that do not contain the pattern.
- **Prefer instead:** Use `--files-with-matches` when you want files that hit, or `--invert-match` when you want non-matching *lines* rather than files with zero hits.

<!-- ref:search-mode:count -->
### `search --count`

- **What it does:** Emits match counts per file instead of full matching lines.
- **Use when:** You are auditing prevalence, comparing files, or gating on how many matches remain.
- **Prefer instead:** Use plain `search` when you need the matching text, or `search --files-with-matches` when only file membership matters.

<!-- ref:search-mode:invert-match -->
### `search --invert-match`

- **What it does:** Shows lines that do not match the pattern.
- **Use when:** You are looking for non-conforming lines or excluding content that matches a known pattern.
- **Prefer instead:** Use plain `search` when you want the matching lines themselves.

<!-- ref:search-mode:multiline -->
### `search --multiline`

- **What it does:** Lets regex matches span multiple lines by making `.` match newlines.
- **Use when:** The pattern you care about is inherently block-shaped, such as a function body or multi-line stanza.
- **Prefer instead:** Use plain `search` for line-oriented patterns because it is simpler and easier to reason about.

<!-- ref:search-mode:before-context -->
### `search --before-context`

- **What it does:** Shows N lines before each match but none after (unless combined with `-A`).
- **Use when:** You need to see what precedes a match (function signature before a body, imports before usage) without cluttering output with lines after.
- **Prefer instead:** Use `--context` (`-C`) when symmetric context is fine, or combine `-B` and `-A` for independent before/after counts.

<!-- ref:search-mode:after-context -->
### `search --after-context`

- **What it does:** Shows N lines after each match but none before (unless combined with `-B`).
- **Use when:** You need to see what follows a match (function body after signature, error handling after a call) without lines before.
- **Prefer instead:** Use `--context` (`-C`) when symmetric context is fine, or combine `-B` and `-A` for independent before/after counts.

<!-- ref:search-mode:case-insensitive -->
### `search --case-insensitive`

- **What it does:** Matches regardless of case.
- **Use when:** The target text may appear in inconsistent capitalization across files.
- **Prefer instead:** Use case-sensitive search when exact spelling matters and false positives would be noisy.

<!-- ref:search-mode:assert-count -->
### `search --assert-count`

- **What it does:** Succeeds (exit 0) only if the total match count equals the given number. Exits 2 otherwise. Under `--json`/`--jsonl`, mismatch sets `ok: false`, `status: "changes_detected"`, and `error_kind: "changes_detected"` (same kind as plan/tx `search` assert_count and MCP `search_files`). With `--files-without-match`, the total is the number of listed files (each listed file has zero matches). It is not a sum of those per-file counts.
- **Use when:** An agent or CI pipeline needs to verify an invariant (e.g. "exactly 18 markers exist") in one call instead of searching and then comparing the count manually.
- **Prefer instead:** Use plain `search --count` when you want to see counts without a pass/fail assertion.

<!-- ref:search-mode:max-results -->
### `search --max-results`

- **What it does:** Caps the detailed `matches` array under `--json` (and line-oriented output) while `match_count` stays the full total. Also caps the `files` list in `--count`, `--files-with-matches`, and `--files-without-match` modes (`file_count` stays full). When a list is capped, JSON sets `truncated: true` (omitted when complete). Tx plan search results use the same `truncated` field for content matches.
- **Use when:** Agents need a bounded sample of hits or file paths without discarding the true total for budgeting or pagination (#1798).
- **Prefer instead:** Omit `--max-results` when you need every match line or the full file inventory.

<!-- ref:replace-mode:regex -->
### `replace --regex`

- **What it does:** Treats the pattern as a regex instead of a literal string.
- **Use when:** The change is pattern-based, or capture groups should shape the replacement.
- **Prefer instead:** Use literal replace for fixed text because it is simpler and less error-prone.

<!-- ref:replace-mode:if-exists -->
### `replace --if-exists`

- **What it does:** Returns success when no content matches are found, and soft-skips missing explicit paths (CLI `skipped[]`; plan/batch path ops succeed with zero matches instead of hard `not_found`).
- **Use when:** The replacement is intentionally idempotent and should not fail if the file or pattern is already gone or never present (for example optional config files in a batch).
- **Prefer instead:** Use default replace behavior when a missing match or missing path should be treated as drift or an error.

<!-- ref:replace-mode:nth -->
### `replace --nth`

- **What it does:** Replaces only the Nth occurrence of the target.
- **Use when:** Replacing every occurrence would be too broad and the exact positional match matters.
- **Prefer instead:** Use plain replace when every occurrence should change, or regex when the target can be narrowed semantically.

<!-- ref:replace-mode:insert-before -->
### `replace --insert-before`

- **What it does:** Inserts text before each match instead of replacing it. The matched text is preserved. A payload that already ends in a newline is still one sibling line (no extra blank line). Same wrap as `apply-fragment --before`.
- **Use when:** You need to add a line or annotation above an existing anchor without repeating the anchor in the replacement text.
- **Example:** `patchloom replace 'fn main() {' --insert-before '// entry' src/main.rs --apply`
- **Prefer instead:** Use `--new` when the matched text should actually change, not just receive a prefix.

<!-- ref:replace-mode:insert-after -->
### `replace --insert-after`

- **What it does:** Inserts text after each match instead of replacing it. The matched text is preserved. A payload that already ends in a newline is still one sibling line (no extra blank line). Same wrap as `apply-fragment --after`.
- **Use when:** You need to append content after an existing anchor, such as adding a comment or tag after a specific line.
- **Example:** `patchloom replace 'use std::io;' --insert-after 'use std::fs;' src/main.rs --apply` (anchor is positional OLD; insert text is on the flag; path last; never a second positional NEW).
- **Prefer instead:** Use `--new` when the matched text should actually change, not just receive a suffix.

<!-- ref:replace-mode:multiline -->
### `replace --multiline`

- **What it does:** Lets regex replacement span multiple lines by making `.` match newlines.
- **Use when:** The target pattern is a multi-line block rather than a single line.
- **Prefer instead:** Use line-oriented replace when the match should stay local and easy to inspect.

<!-- ref:replace-mode:case-insensitive -->
### `replace --case-insensitive`

- **What it does:** Matches regardless of case during replacement.
- **Use when:** The target text appears with inconsistent capitalization and should still be updated uniformly.
- **Prefer instead:** Use case-sensitive replace when exact spelling is part of the safety boundary.

<!-- ref:replace-mode:word-boundary -->
### `replace --word-boundary`

- **What it does:** Wraps the search pattern with `\b` (word boundary) anchors so it only matches as a standalone word. Prevents `SetupFile` from matching inside `BenchSetupFile`. The pattern is auto-escaped for regex metacharacters before anchoring.
- **Use when:** Renaming identifiers where the old name is a substring of other identifiers (e.g. `SetupFile` vs `BenchSetupFile`, `Task` vs `TaskResult`).
- **Prefer instead:** Use AST-aware rename (#647) when you need to skip matches inside strings and comments. Word boundary only prevents partial-word matches, not string/comment matches.

<!-- ref:replace-mode:whole-line -->
### `replace --whole-line`

- **What it does:** Replaces (or deletes) entire lines that contain a match, instead of replacing only the matched span. When combined with `--new ''`, removes matching lines entirely.
- **Use when:** You need to delete lines matching a pattern (dead code, lint suppressions, debug statements) or replace full lines based on a partial match.
- **Prefer instead:** Use regular replace when only the matched text should change while the rest of the line stays intact.

<!-- ref:replace-mode:range -->
### `replace --range`

- **What it does:** Restricts `--whole-line` matching to a line range (e.g. `--range 10:50`). Lines outside the range are not considered for matching. Requires `--whole-line`.
- **Use when:** The pattern matches lines you want to keep in other parts of the file (e.g. removing dead code from implementation but not from tests).
- **Prefer instead:** Omit when the pattern is specific enough to avoid false positives.

<!-- ref:replace-mode:unique -->
### `replace --unique`

- **What it does:** Fails with exit code 5 (AMBIGUOUS) if the pattern matches more than once in any single file. Enforces unambiguous, single-target edits. The check is per-file: matching once in file A and once in file B is allowed.
- **Use when:** You need a guardrail that the replacement targets exactly one location per file (CI scripts, automated pipelines, agent-driven edits where accidental bulk replacement is dangerous).
- **Prefer instead:** Use `--nth` to target a specific occurrence when you know which one you want, or omit when replacing all occurrences is the intent.

<!-- ref:replace-mode:before-context -->
### `replace --before-context`

- **What it does:** Provides context line(s) that must appear before the target for anchor-based disambiguation. When the pattern matches multiple times, the match nearest to this context is selected. The same selection applies to literal, regex, and `--whole-line` replaces. A literal replacement keeps `$` as text. Regex mode still expands `$1` and other captures. Routes through the tx engine fallback chain, which supports fuzzy anchor matching when the exact text is not found.
- **Use when:** The pattern matches multiple times in a file and you need to target one specific occurrence by its surrounding code. Requires explicit file paths (not directory scan).
- **Prefer instead:** Use `--nth` when you know the ordinal position. Use `--unique` when you want to enforce single-match without specifying context.

<!-- ref:replace-mode:after-context -->
### `replace --after-context`

- **What it does:** Provides context line(s) that must appear after the target for anchor-based disambiguation. Same semantics as `--before-context` but anchors on what follows the match instead of what precedes it. Both can be combined for even more precise targeting.
- **Use when:** The pattern matches multiple times and the distinguishing context comes after the match, not before.
- **Prefer instead:** Use `--before-context` when the preceding lines are more distinctive.

<!-- ref:replace-mode:require-change -->
### `replace --require-change` / library `ReplaceOptions.require_change`

- **What it does:** Zero matches become an error (CLI exit 3 / structured `EditErrorKind::NoMatch`) instead of soft success. Softened by `--if-exists` / `if_exists`.
- **Use when:** Agent hosts that treat a missed target as a tool error (fail closed). CLI already fails on no-match by default; the flag is explicit for plan/MCP/library parity.
- **Identity:** When the pattern matches but `new` equals `old`, the match counts and `require_change` is satisfied (CLI exit 0 with an "identical (no file changes)" note). That is not a zero-match failure. With `--json`, the response includes `"identity": true`.
- **JSON `error_kind`:** Soft no-match and `--unique` multi-match failures include `error_kind: "no_matches"` (exit 3) or `error_kind: "ambiguous"` (exit 5), matching tx plan JSON. Success responses omit the field.
- **Prefer instead:** Leave the default when soft no-match is intentional. When both `require_change` and `if_exists` are set, `if_exists` wins.

<!-- ref:replace-mode:command-position -->
### `replace --command-position` / library `ReplaceOptions.command_position`

- **What it does:** Replaces only tokens in shell **command position** (start of line, after `&&` `|` `;` / newlines, after wrappers like `sudo`, `timeout 30`, `nice -n 10`, `setsid`, `unshare`/`nsenter`/`taskset`/`prlimit`/`numactl`/`chrt`/`setpriv`, `runuser -u USER`, `busybox`, `chpst -u app`, `softlimit -m N`, `flock /lock`, `chroot /jail`, `envdir /env`, `setlock /lock`, `xargs`, `eval`, `source`, `env KEY=val`, `cmd /c`, `pwsh -Command`, and command strings for bash, sh, zsh, fish, dash, ash, ksh, mksh, and yash). Does not rewrite arguments (`uv pip`, `cmd /c echo python`) or longer words (`pipenv`). Literal only. Also available on plan/MCP replace and `batch_replace`.
- **Use when:** Migrating install tooling in shell scripts or agent-generated commands without breaking package names that embed the same substring.
- **Prefer instead:** Ordinary replace or `word_boundary` for identifiers. Cannot combine with `regex`, `case_insensitive`, `word_boundary`, `fuzzy`, `nth`, multiline/whole-line, context anchors, or insert-before/after.

<!-- ref:replace-mode:fuzzy -->
### `replace --fuzzy` / library `ReplaceOptions.fuzzy` / plan `fuzzy`

- **What it does:** When the exact pattern has zero matches, try similarity/anchor fallback (same chain as before/after context). Plan ops and MCP `replace_text` accept `fuzzy: true`. Pure fuzzy (no context) works on disk library, single-path tx, **glob** plan ops, and CLI (including directory roots expanded like ordinary replace).
- **Use when:** Agent edits may have whitespace or small typos but should still land with honest `match_mode` / `match_score` / `matched_text` in library results and CLI/MCP JSON (#1669, #1736). Multi-file CLI replace, plan/tx, and content_edits all roll up worst-case confidence (`fuzzy` > `anchored` > `exact`) so mixed batches never under-report fuzzy. Aggregate `match_score` is the **minimum** fuzzy score across paths/ops (lowest confidence), not the first fuzzy hit. Aggregate `matched_text` is the **widest** span by Unicode char count (not first-non-null; #2007). Per-path spans stay on `changes[]`.
- **Default safety (#1758):** When exact `old` is **absent**, Similarity/fuzzy **refuses to write** by default (even above `min_fuzzy_score`) and reports the best candidate. Set `--allow-absent-old` / `allow_absent_old` only for deliberate approximate recovery. Anchored matches (explicit context) still apply. Similarity candidates that fail the same length check as suggestion ranking are skipped, so a short token such as `confg` is not applied to a much longer identifier such as `configuration`.
- **Over-wide fuzzy refuse (#1981 / #2005 / #2008 / #2064):** `ReplaceOptions::for_agent()` sets `refuse_suspicious_fuzzy=true` so `replace_in_content` auto-refuses over-wide fuzzy as `EditErrorKind::FuzzySpanSuspicious` (`is_fuzzy_span_suspicious`). Custom options: call `api::fuzzy_span_suspicious(old, matched_text, match_score)` (or `FuzzySpanPolicy`) before trust. Default policy: refuse when matched is wider than `max(4 * old_chars, old_chars + 40)`, or score is in `[0.90, 0.95)` and ratio `> 2`. Buffer multi-op after `apply_content_edits`: `refuse_batch_if_suspicious_fuzzy(&batch, &FuzzySpanPolicy::default())` (#2064). File multi-op with a final gate: `apply_content_edits_to_file_with_span_policy(..., Some(&FuzzySpanPolicy::default()))` refuses before write/backup (#2008).
- **Prefer instead:** Exact replace when the target string is known; `ast rename` for code identifiers.

<!-- ref:replace-mode:min-fuzzy-score -->
### `replace --min-fuzzy-score` / library `ReplaceOptions.min_fuzzy_score` / plan `min_fuzzy_score`

- **What it does:** When a fuzzy match is found, reject it if its similarity score is below this floor (`0.0..=1.0`). Exact and anchored matches are unaffected. Available on CLI (`--min-fuzzy-score`), plan/MCP (`min_fuzzy_score`), and `ReplaceOptions` (#1687).
- **Use when:** Refuse weak similarity hits. Agent hosts using [`ReplaceOptions::for_agent`] get floor **0.90** (`AGENT_MIN_FUZZY_SCORE`). CLI examples may still use `0.80` as a looser floor.
- **Does not mean:** `score >= min_fuzzy_score` alone authorizes a write when exact `old` is absent; that still requires `allow_absent_old` (#1758).
- **Prefer instead:** Exact replace when the target string is known.

<!-- ref:replace-mode:allow-absent-old -->
### `replace --allow-absent-old` / library `ReplaceOptions.allow_absent_old` / plan `allow_absent_old`

- **What it does:** Opt in to historical fuzzy behavior: when exact `old` is not in the file, apply the best Similarity candidate above `min_fuzzy_score` (if any). Default is **false** (fail closed; no write).
- **Use when:** You intentionally want approximate recovery and will verify `matched_text`.
- **Prefer instead:** Leave unset for agent hosts; use exact strings or AST renames.

<!-- ref:replace-mode:for-agent -->
### library `ReplaceOptions::for_agent` / `AGENT_MIN_FUZZY_SCORE`

- **What it does:** Shared constructor for coding-agent hosts so primary and fallback replace paths use one policy (#1965): `unique=true`, `require_change=true`, `fuzzy=true`, `min_fuzzy_score=Some(0.90)` (`AGENT_MIN_FUZZY_SCORE`), **`allow_absent_old=false`**.
- **Use when:** Embedding patchloom in an agent runtime with more than one replace call site. Prefer `ReplaceOptions::for_agent()` over hand-copied `ReplaceOptions { ... }` blocks that can drift.
- **Over-wide fuzzy:** `for_agent` includes `refuse_suspicious_fuzzy=true` (auto-refuse). Multi-op: use `ContentEditsResult.op_honesty` for per-replace `old` + span (#2006), or `refuse_batch_if_suspicious_fuzzy` for the full batch gate (#2064). File Apply with pre-write gate: `apply_content_edits_to_file_with_span_policy` (#2008). Custom options still call `api::fuzzy_span_suspicious` before trust (#1981).
- **Overrides:** Struct update: replace-all → `unique: false`; deliberate approximate recovery → `allow_absent_old: true`; word-boundary rename → `fuzzy: false`, `min_fuzzy_score: None`, `word_boundary: true`.
- **Not:** A host-specific recovery preset with `allow_absent_old: true`. Fail-closed missing-`old` remains the library default; recovery stays an explicit override (#1980 closed not planned).
- **Prefer instead:** `ReplaceOptions::default()` only for non-agent / soft no-match library callers.

<!-- ref:create-mode:stdin -->
### `create --stdin`

- **What it does:** Reads the new file content from stdin instead of `--content`.
- **Use when:** Another tool is generating the content, or shell composition is cleaner than embedding the full text in one argument.
- **Prefer instead:** Use `create --content` for short inline content that should stay visible in the command itself.

<!-- ref:create-mode:force -->
### `create --force`

- **What it does:** Overwrites an existing file instead of failing.
- **Use when:** File recreation is intentional and should replace previous contents deterministically.
- **Prefer instead:** Use default create behavior when accidental overwrite would be dangerous.

<!-- ref:patch-mode:file -->
### `patch FILE`

- **What it does:** Reads the unified diff from a file path (positional argument).
- **Use when:** The patch already exists as a saved artifact that should be reviewed, reused, or passed around directly.
- **Prefer instead:** Use `patch --stdin` when another tool is piping the patch text dynamically.

<!-- ref:patch-mode:stdin -->
### `patch --stdin`

- **What it does:** Reads the unified diff from stdin instead of a file argument.
- **Use when:** Another tool is generating or piping the patch text directly.
- **Prefer instead:** Use `patch FILE` when the diff should be stored as a tangible artifact.

<!-- ref:patch-mode:replace_all -->
### `patch apply --replace-all`

- **What it does:** For SEARCH/REPLACE / DiffFenced documents only, updates every exact match instead of requiring a unique match.
- **Use when:** The SEARCH block is intentionally repeated and every occurrence should change.
- **Prefer instead:** Default unique apply when a multi-match would be accidental.
- **Failure:** Unified diff or Begin Patch with `--replace-all` / `replace_all` is `invalid_input` (no write).

<!-- ref:doc-mode:predicate -->
### `doc --predicate`

- **What it does:** Supplies the key-value predicate used by `doc delete-where`. Object arrays use a field key (e.g. `name=react`). Scalar arrays match the element with `.=a`, `_=a`, or `value=a` (`value` is accepted as an agent-friendly alias for element match).
- **Use when:** Array cleanup should target matching objects or scalar values instead of deleting by fixed index or selector path alone.
- **Prefer instead:** Use `doc delete` when one direct selector path can remove the target without predicate filtering.

<!-- ref:doc-mode:stdin -->
### `doc --stdin`

- **What it does:** Reads merge payload content from stdin for `doc merge`.
- **Use when:** The object being merged is generated by another tool or is awkward to express inline.
- **Prefer instead:** Use `doc merge --value` for short, self-contained object literals.

<!-- ref:doc-mode:as -->
### `doc --as`

- **What it does:** Overrides path-based format detection for `doc` (`json`, `jsonc`, `yaml`, `toml`, `env`, `ini`, `properties`). `jsonc` uses the JSON parser with comments and trailing commas.
- **Use when:** The file has no extension (for example `Makefile` as `.env`) or the extension does not match the contents.
- **Prefer instead:** Rely on `.json` / `.jsonc` / `.ini` / `.properties` / `.env` detection when the name is enough.
- **Note:** This is not write `--format`, which runs a post-write formatter command.

<!-- ref:doc-mode:if-exists -->
### `doc set --if-exists`

- **What it does:** Soft-skips when the file is missing or the selector is not present. The key is not created. Same as plan/MCP/batch `if_exists` on `doc.set`.
- **Use when:** You want to update a key only if it already exists, without a racy `doc has` first.
- **Prefer instead:** Default `doc set` when a missing file should be `not_found` or a missing selector should create the key.

<!-- ref:md-mode:stdin -->
### `md --stdin`

- **What it does:** Reads replacement or inserted markdown content from stdin for the section-editing commands.
- **Use when:** The markdown payload is generated, large, or easier to stream than to quote inline.
- **Prefer instead:** Use `--content` when the inserted text is small and should stay visible in the command.

<!-- ref:tx-mode:plan-stdin -->
### `tx -`

- **What it does:** Reads the transaction plan from stdin instead of a plan file. Defaults to JSON; use `--plan-format` for YAML or TOML.
- **Use when:** The plan is generated on the fly or piped from another tool.
- **Prefer instead:** Use `tx FILE` when the plan should be stored, reviewed, or reused.

<!-- ref:tx-mode:plan-yaml -->
### `tx --plan-format yaml`

- **What it does:** Tells `tx` to parse the plan as YAML (or TOML) instead of JSON. Auto-detected from file extension for plan files; required when piping YAML from stdin.
- **Use when:** The plan is easier to write or generate in YAML/TOML, or when JSON verbosity is friction for inline agent-generated plans.
- **Prefer instead:** Use JSON plans when interoperability or strict schema validation matters more than writability.

## `doc` actions

Use these when the top level `doc` command is right, but you need a specific structured operation.

**Comment and structure preservation:** All `doc` write operations preserve inline comments, section comments, and formatting in YAML and TOML files. The parser edits the concrete syntax tree (CST) directly, so only the changed values are rewritten while surrounding comments and whitespace stay intact. This includes operations that change array length (`append`, `prepend`, `delete-where`), which use text-level splicing to preserve comments on the affected file. For YAML, anchors (`&name`), aliases (`*name`), and merge keys (`<<: *name`) are kept when the edit does not require expanding them (for example, changing a sibling field that is not part of the shared defaults). Emptying one or more sequence items (including a document-root list, or nested arrays to `[]`) keeps those anchors and comments instead of dumping the document. Local overrides of merge-inherited keys add an explicit key beside `<<` rather than exploding the merged map. An interior edit of a pure mapping alias (`service_a: *shared` or a list item `- *shared`) becomes a merge (`<<: *shared` plus the local key) so sibling aliases stay aliases. Deleting an inherited key, or replacing the alias with a map that does not keep every inherited key, still writes a concrete map for that site; unrelated structure is left alone. Plain `true`, `false`, `null`, `yes`, `no`, `on`, and `off` stay plain. A date (`2020-01-01`), a sexagesimal (`1:30`), or an underscore integer (`1_000`) is quoted when the whole plain scalar is that type, including a map key. A whole binary integer (`0b10`) is written in double quotes (`"0b10"`), including a map key. A typed word, including a `0b` word, inside a longer plain scalar is left as written. An edit that does not touch a plain date leaves that date unquoted.

**Java properties:** The key runs to the first unescaped `=`, `:`, space, tab, or form feed. Whitespace after a space, tab, or form feed separator is skipped, and one following `=` or `:` is skipped too. A second `=` or `:` stays in the value (`key==value` is `=value`). The rest of the line is the value. A line with no separator is skipped. Escapes are `\n`, `\r`, `\t`, `\f` (form feed), and `\u` plus four hex digits. A `\u` escape that is not four hex digits, or that is not a Unicode character, is a parse error. A line that ends with an odd number of `\` is one logical line with the next physical line. That backslash is removed, and leading whitespace on the continued line is not part of the value. A doubled `\\` is a literal backslash and does not join.

**INI:** The first `=` or `:` on a line separates the key and the value. Spaces around that separator are not part of either side. A later `=` or `:` stays in the value (`url=http://example.com:8080`). `a:b=c` is key `a` and value `b=c`. A `;` or `#` after whitespace is a comment and is not part of the value. A blank line, a `#` or `;` comment, and a `[section]` header are not keys. An empty `[section]` is a section with no keys. Spaces around the name inside the brackets are not part of the name (`[ database ]` is `database`). A selector `database.server.port` addresses the existing key `server.port` in section `database`. `database.host` is still section `database` and key `host`. A section whose name contains a dot is that whole name. Selector `server.port` addresses section `[server.port]`, not section `[server]` and key `port`. A selector that would build a section inside a section matches nothing. A header that is only spaces is a parse error. Any other line, including an empty key (`=value` or `:value`), is a parse error. An update keeps the separator that line already used and rewrites every copy of that key. A new key is written with `=`. A full write puts root keys before the first section header, because a key after a header is read as part of that section.

**Env:** A `.env` assignment keeps a leading `export` and a trailing `#` comment when the value changes. That includes a value that already spans lines inside quotes, and a new value that contains a newline. The comment stays after the closing quote.

**Multi-document YAML:** Streams with more than one `---` document are modeled as a JSON array (one element per document). Use a document index in the selector (`0.metadata.name`, `[1].spec.ports[0].port`). A bare top-level key on a multi-doc file fails with an actionable type error that points at the index form. `doc merge` of any overlay (object or array) into the multi-doc root is also `type_error` (would replace the whole stream). Successful writes re-serialize with `---` separators (not as a single YAML sequence), so `kubectl apply -f` style multi-doc files stay valid. A `---` line at column 0 inside a quoted scalar or a flow node is a parse error. It is not returned as a JSON array. An indented `---` inside a block scalar stays part of that value.

**Selector predicates:** Filter array items (or values of an object map) inside a selector path.

- `=` equality. Unchanged from historical `key=value`. The value may contain `=` or `>` (`items[url=a=b]`, `items[url=a>b]`).
- `!=` not-equal (`items[status!=disabled]`). A missing field does not match.
- `>`, `>=`, `<`, `<=` numeric compare on JSON numbers or numeric strings (`servers[port>8000]`). The operand after the operator must parse as a number (`[port>abc]` is `invalid_input`). A present non-numeric field vs one of these operators is `invalid_input`, not a lexicographic compare. A missing field does not match.
- `[!key]` matches when `key` is absent, JSON `false`, or `null` (`flags[!deprecated]`).
- `[key=/pattern/]` is an unanchored Rust regex on a string field (`deps[name=/^@scope\//].version` matches `@scope/a`). An empty `//` or a pattern that does not compile is `invalid_input`. A present non-string field is `invalid_input`. A missing field does not match. `[!key=/pattern/]` is rejected. `[key!=/pattern/]` stays literal not-equal.

Predicates can be chained: `data[type=server][port>8000]`.

**JSON write summary:** Every doc write success payload under `--json` / `--jsonl` includes `changed` (bool). `doc delete` and `doc delete-where` also include `removed` (usize). Agents should not treat exit 0 alone as "something was deleted"; check `removed` / `changed` for idempotent no-ops. The same fields appear on MCP `doc_delete` / `doc_delete_where` and on `execute_plan` / `tx` reports (plus a `mutations` array with per-op `path`, `op`, `changed`, `removed` for multi-step plans).

<!-- ref:doc-action:get -->
### `doc get`

- **What it does:** Reads the value at a selector path from a JSON, YAML, or TOML file.
- **Use when:** You need one precise value without mutating the document.
- **JSON success (#1838):** Under `--json`/`--jsonl`, success is `{"ok":true,"value":...,"path":...,"selector":...}` (not a bare JSON value). Text mode stays bare. Missing selector is `error_kind: no_matches` (exit 3). A bare top-level key on multi-document YAML (array root) is `error_kind: type_error` (exit 1) with an index-form hint (`0.key` / `[0].key`), same as `doc set` on that shape.
- **Prefer instead:** Use `doc flatten` when you are exploring an unfamiliar file and need a broader map of its contents.

<!-- ref:doc-action:has -->
### `doc has`

- **What it does:** Checks whether a selector path exists.
- **Use when:** A script or workflow needs a presence check before choosing a later action.
- **Exit codes (#1843):** Always exits **0** for a valid document when the answer is `true` or `false`. Missing key is not `no_matches`. Real failures (missing file, parse error) still fail non-zero.
- **JSON success (#1838):** `{"ok":true,"value":true|false,"path":...,"selector":...}` under `--json`/`--jsonl`.
- **Prefer instead:** Use `doc ensure` when the real goal is to create the value if it is missing.

<!-- ref:doc-action:keys -->
### `doc keys`

- **What it does:** Lists the keys of an object at a selector path.
- **Selector:** Optional; defaults to `.` (document root).
- **Use when:** You want to inspect the shape of a structured object before choosing an edit.
- **Prefer instead:** Use `doc get` when you already know the exact selector path you want.

<!-- ref:doc-action:len -->
### `doc len`

- **What it does:** Counts items in an array or object.
- **Selector:** Optional; defaults to `.` (document root).
- **Use when:** You need a quick cardinality check in scripts, CI, or exploratory work.
- **Prefer instead:** Use `doc select` or `doc get` when the actual values matter more than the count.

<!-- ref:doc-action:set -->
### `doc set`

- **What it does:** Sets or creates a value at a selector path.
- **`--if-exists`:** Soft-skips a missing file or missing selector (does not create the key). Plan/MCP/batch already had this field; the CLI flag is `#2537`.
- **Use when:** One exact selector path should be updated deterministically.
- **Prefer instead:** Use `doc merge` for multi field updates, or `doc ensure` when existing values should be preserved. Use `doc update` for predicate or wildcard multi-match (`items[name=a].v`, `items[*].enabled`).
- **Failure behavior:** Predicate or wildcard selectors fail closed (exit 1) with `error_kind: "invalid_input"` and machine-stable `suggested_op: "doc.update"` under `--json` / plan / MCP (#2133). The same mapping applies when the predicate is an **intermediate** parent segment (e.g. `items[id=a].val`), not only a leaf (#2138).
- **Leading slash:** A single leading `/` is stripped (JSON Pointer habit). `/feature_flag` sets key `feature_flag`, not a key named `/feature_flag` (#1794). Prefer bare keys in agent prompts.
- **Root selector:** `.` (also empty or `/`) is the document root. `doc keys FILE .` lists top-level keys. `doc set FILE . VALUE` replaces the whole document.
- **JSONC:** A block comment is replaced with a space before parse, so `1/*c*/2` is not the number `12`.
- **TOML integers:** A JSON integer that does not fit in `i64` is written as a TOML integer, not a float. A CLI token that is digits with an optional leading `+` or `-`, and that fits in neither `i64` nor `u64`, stays that text. `doc set` does not round it through a float. A leading `+` on a value that fits in `u64` stays an integer (`+9223372036854775808` is `9223372036854775808`). `+42` and the `i64` limits stay integers. `01` and `-01` stay text.
- **TOML array of tables:** A same-length update replaces an element that is no longer a table. The old table is not left in place.
- **YAML lists:** A comment between entries stays with the list. A comment after the last entry and before the next key stays outside the splice.

<!-- ref:doc-action:delete -->
### `doc delete`

- **What it does:** Removes the value at a selector path.
- **Use when:** A selector path or node is obsolete and should disappear cleanly.
- **Idempotency:** When the selector matches nothing, the command exits 0 and does not rewrite the file.
- **JSON summary:** With `--json` / `--jsonl`, success payloads include `changed` (bool) and `removed` (`1` when a value was deleted, `0` on no-match). Exit 0 with `"removed": 0` is expected for idempotent cleanup of a missing key.
- **Failure behavior:** Predicate or wildcard on a single-path delete (leaf or intermediate parent, e.g. `items[id=a].val`) fails closed with `error_kind: "invalid_input"` and `suggested_op: "doc.delete_where"` under `--json` / plan / MCP (#2133 / #2138). Prefer `doc delete-where` or a concrete index path.
- **Prefer instead:** Use `doc delete-where` when the target is a subset of array items instead of one direct selector path.

<!-- ref:doc-action:delete-where -->
### `doc delete-where`

- **What it does:** Deletes array items that match a predicate (`--predicate key=value`). For scalar arrays, use `.=x`, `_=x`, or `value=x`. This is a separate filter from selector predicates used by `doc update`.
- **Use when:** You need to remove selected objects or scalar values from a list without rebuilding the whole array by hand.
- **Idempotency:** When no elements match the predicate, the command exits 0 and does not rewrite the file (same as `doc delete` on a missing key). Use `doc update` when a missing match should be an error.
- **JSON summary:** With `--json` / `--jsonl`, success payloads include `changed` (bool) and `removed` (usize). Exit 0 with `"removed": 0` and `"changed": false` means the predicate matched nothing (idempotent cleanup). A non-zero `removed` means that many array items were deleted.
- **Prefer instead:** Use `doc delete` when one direct selector path can remove the target.

<!-- ref:doc-action:merge -->
### `doc merge`

- **What it does:** Deep merges an object payload into an existing document.
- **Use when:** Several related fields should be added or updated together.
- **Prefer instead:** Use `doc set` when one exact path should change and merge semantics are unnecessary.

<!-- ref:doc-action:append -->
### `doc append`

- **What it does:** Appends a value to an array.
- **Use when:** New items should appear at the end of the list.
- **Prefer instead:** Use `doc prepend` when order or precedence means the new item should come first.

<!-- ref:doc-action:prepend -->
### `doc prepend`

- **What it does:** Inserts a value at the front of an array.
- **Use when:** The new item should win by order, or defaults should be introduced at the front of the list.
- **Prefer instead:** Use `doc append` when simple chronological growth is enough.

<!-- ref:doc-action:select -->
### `doc select`

- **What it does:** Reads only the values that match a selector path or predicate. The predicate is part of the selector (`items[name=a]`). There is no `--predicate` flag on `doc select` (`doc delete-where` is the command that takes `--predicate`). One match is the value itself. Two or more matches are an array. That is the same rule as `doc get` (#1838).
- **Use when:** You need a filtered read view of a larger structure.
- **Prefer instead:** Use `doc update` or `doc delete-where` when the end goal is mutation rather than inspection.

<!-- ref:doc-action:update -->
### `doc update`

- **What it does:** Sets the same new value at every location matching a selector. Wildcards (`items[*].enabled`) and selector predicates (`items[name=foo].v`) filter inside the selector string. There is no separate `--where` or `--predicate` flag (unlike `doc delete-where`).
- **Use when:** A broad but uniform change should apply across many selected elements.
- **Prefer instead:** Use `doc set` when the change only targets one path.

<!-- ref:doc-action:move -->
### `doc move`

- **What it does:** Moves or renames a selector path.
- **Use when:** Schema cleanup or path migration should preserve the value while changing the selector path.
- **Prefer instead:** Use `doc set` plus `doc delete` only when the move semantics are not a clean fit.

<!-- ref:doc-action:ensure -->
### `doc ensure`

- **What it does:** Creates a value only if it is currently missing.
- **Use when:** You need idempotent config bootstrapping and must not overwrite existing values.
- **Prefer instead:** Use `doc set` when the desired value should win even if the selector path already exists.

<!-- ref:doc-action:flatten -->
### `doc flatten`

- **What it does:** Lists leaf selector paths and their values.
- **Use when:** You are discovering the shape of an unfamiliar structured file.
- **Prefer instead:** Use `doc get` for one targeted read, or `doc keys` when only the object shape matters.

<!-- ref:doc-action:diff -->
### `doc diff`

- **What it does:** Compares two structured files by their semantic content.
- **Use when:** You care about structural value changes more than raw formatting differences.
- **Prefer instead:** Use `patch` or ordinary diff tooling when the exact textual patch matters.

## `md` actions

Use these when markdown structure matters more than raw text matching.

<!-- ref:md-action:replace-section -->
### `md replace-section`

- **What it does:** Replaces the body of a heading section. The section runs from after the matched heading until the next heading of the **same or higher** level (CommonMark hierarchy). Nested lower-level headings (for example `## API` under `# Intro`) are part of that section and are replaced too. The heading query drops CommonMark closing hashes, so `## API ##` matches a heading stored as `API`. A body that is only the blank line before the next heading stays a blank line after the replace. Two setext underline lines in a row are not an inverted body range.
- **Use when:** A section should be treated as authoritative content that can be rewritten in one step. Prefer peer-level headings (all `##`) when you must keep sibling sections.
- **Prefer instead:** Use `md insert-after-heading` when existing section content should stay and you only need to add more text. Target a `##` heading when you only want that subsection, not a parent `#` that owns nested `##` children.

<!-- ref:md-action:insert-after-heading -->
### `md insert-after-heading`

- **What it does:** Inserts content **immediately after the heading line** (before any existing body such as tables or paragraphs). It does **not** insert after the full section body.
- **Use when:** You want to add a note, intro, or status line under a heading while keeping the rest of the section body after the insert (for example intro text before an existing table).
- **Prefer instead:** Use `md insert-after-section` when adding a **sibling** `##` section after this section's body. Use `md replace-section` when the whole section should be regenerated.

<!-- ref:md-action:insert-after-section -->
### `md insert-after-section`

- **What it does:** Inserts content after the **full section body** (after the last line of the section, before the next same-or-higher heading). Sibling placement for new sections.
- **Use when:** You want to add a new `## FAQ` (or similar) after `## Config` including Config's existing body.
- **Prefer instead:** Use `md insert-after-heading` only for content under the heading line, not for a new sibling section.

<!-- ref:md-action:insert-before-heading -->
### `md insert-before-heading`

- **What it does:** Inserts content immediately before a heading line. A leading UTF-8 BOM stays at the start of the file. The insert goes after it.
- **Use when:** You want to add a preface or a new section boundary before an existing heading.
- **Prefer instead:** Use `md insert-after-section` when the addition belongs after the previous section's body.

<!-- ref:md-action:upsert-bullet -->
### `md upsert-bullet`

- **What it does:** Ensures a bullet exists under a heading, without duplicating it.
- **Use when:** Rules, checklists, or recurring notes should be added idempotently.
- **Prefer instead:** Use `md replace-section` when the entire list should be rewritten.

<!-- ref:md-action:dedupe-headings -->
### `md dedupe-headings`

- **What it does:** Removes **later whole sections** whose heading text and level match an earlier heading (heading line plus body until the next same-or-higher heading). It does not only delete the duplicate heading line; unique content under the second heading is removed with it.
- **Use when:** Generated markdown or hand edited docs have accumulated repeated sections that should collapse to one, and keeping only the first section body is correct.
- **Prefer instead:** Use `md lint-agents` when the goal is diagnosis rather than mutation. Do not use dedupe if later duplicate-titled sections hold unique content you need to keep or merge.
- **JSON:** Object with `ok`, `path`, `removed` (heading strings), `applied` (false for preview/check), and `backup_session` after a real apply. JSONL still emits one JSON string per removed heading.
- **Preview text:** Default mode prints `md: would remove duplicate:` and does not write the file (exit 2). `--apply` is what removes the later section.
- **Containment:** Under `--contain`, each path is checked before the file is read. Same check for `md lint-agents`.

<!-- ref:md-action:lint-agents -->
### `md lint-agents`

- **What it does:** Checks AGENTS style markdown for common problems.
- **Use when:** You want a CI style guard for agent instruction files before they drift into invalid or confusing structure.
- **Prefer instead:** Use `md dedupe-headings` when you already know the file should be auto corrected.
- **JSON (#1854 / #1859):** Object envelope `{ok, path, issue_count, issues}` (single-file diagnostic; MCP `md_lint` uses the same shape). `tidy check --json` is multi-file: `{ok, issue_count, issues}` with `path` on each issue (no top-level path). `ok` is true when there are no issues. CLI exit `2` when `issue_count > 0`. MCP keeps the tool call successful (`isError=false`) and agents branch on `ok` / `issue_count`. JSONL still emits one issue object per line (no envelope).

<!-- ref:md-action:table-append -->
### `md table-append`

- **What it does:** Appends a row to the markdown table under a heading.
- **Use when:** A docs table should grow without manually rebuilding its existing rows.
- **Prefer instead:** Use `md replace-section` when the whole table should be regenerated from source data.

<!-- ref:md-action:move-section -->
### `md move-section`

- **What it does:** Moves a heading section to a new position, either within the same file (reorder) or to a different file. The section (heading plus body) is extracted from the source and inserted at the target location. Both files are updated atomically.
- **Use when:** Reorganizing documentation structure by moving sections between files or reordering sections within a file.
- **Prefer instead:** Use `md replace-section` for rewriting content in place, or manual cut and paste when the move involves non-contiguous content.

## `patch` actions

Use these when the change already exists as a unified diff.

<!-- ref:patch-action:check -->
### `patch check`

- **What it does:** Dry-run a unified diff without writing. Per-file status is `would_change` (exit 2) when the patch applies and content would change (including pure git renames, 100% copies, and empty creates where content is identical but the dest is new), `unchanged` when the result equals the current file, or fail-closed statuses for problems (`missing` → `not_found`, rename/copy/empty-create dest exists → `already_exists`, unsupported git-meta → `invalid_input`, `stale` → `ambiguous` / exit 5). With `--contain`, Begin Patch `check`, content loads, and `merge --check` use the same path guard as apply. A workspace symlink that points outside the tree is rejected before the target is read.
- **Use when:** CI or agents need the same “would change” signal as `patch apply` preview before committing to `--apply`.
- **Prefer instead:** Use `patch apply` when the patch should be written, or `replace` and `doc` when you do not actually need to carry a diff file.
- **JSON:** Includes `applied: false`. Do not treat historical status `clean` as “nothing to do”; that name meant “applies without fuzz” and confused agents.

<!-- ref:patch-action:apply -->
### `patch apply`

- **What it does:** Applies a unified diff, including git renames with hunks, pure renames (`similarity index 100%` with `rename from` / `rename to`), and 100% git copies (`copy from` / `copy to`, dest created, source kept). A hunked git copy keeps that source and applies the hunks to the copy. A hunk whose body ends before the `@@` old and new counts are satisfied is a parse error, including when the diff ends there. Also detects Codex Begin Patch and Aider SEARCH/REPLACE / DiffFenced (`<<<<<<< SEARCH`). SEARCH/REPLACE is unique unless `--replace-all`. Optional C-quoted paths with spaces and octal escapes. Git-meta binary / mode-only dests are listed for preflight then apply refuses. Use `--on-stale merge` to retry with three-way merge when context is stale. Empty-hunk `+++ /dev/null` (git `deleted file mode`, no hunks) unlinks. A hunked delete applies the minus lines first; leftover bytes rewrite the file (preview `--diff` to see them). Path-only unlink is `file.delete`. With `--contain`, the `copy from` path is checked before it is read.
- **Use when:** The desired change is already available as patch text, a Begin Patch envelope, or a SEARCH/REPLACE document and should be replayed directly.
- **Failure behavior:** Missing rename/source target → `not_found`. Git rename or copy destination already present → `already_exists` (same policy as `rename` without `--force`; remove the dest or use `file.rename --force`). Unsupported git-meta (binary payload, mode-only) → `invalid_input` (dest still appears in `parse_unified_diff` / `patch_declared_paths`). Stale minus lines on a hunked delete are `ambiguous` (exit 5) and the file is not removed; regenerate minus lines from the current file, or use `file.delete` for path-only unlink.
- **Prefer instead:** Use `replace`, `md`, or `doc` when you would rather describe the desired mutation at a higher level.

<!-- ref:patch-action:merge -->
### `patch merge`

- **What it does:** Three-way merges a unified diff. Conflicts emit `<<<<<<< patchloom (ours)` / `=======` / `>>>>>>> patch (theirs)` markers.
- **Use when:** Patch context is stale but you still want partial replay instead of regenerating the diff.
- **Flags:** `--check` reports `clean`/`merged`/`conflict` per file. A 100% copy or an empty new file is exit 2 even when the bytes match the loaded text. Conflicts block `--apply` unless `--allow-conflicts`. Exit **8** (`CONFLICTS`) when conflicts remain. A copy or rename whose source is missing is `not_found` and is not applied.

## `tidy` actions

Use these when newline and whitespace correctness is the main concern.

<!-- ref:tidy-action:check -->
### `tidy check`

- **What it does:** Reports missing final newlines, mixed line endings, and trailing whitespace in text files. A directory walk skips binary and invalid UTF-8 files. Naming one explicit binary file fails with `error_kind: "binary"` (exit 1). Naming one explicit invalid UTF-8 file fails with `error_kind: "invalid_encoding"` (exit 1).
- **Use when:** You want a non mutating tidy audit for CI or local review.
- **Prefer instead:** Use `tidy fix` when the goal is to normalize the files immediately.

<!-- ref:tidy-action:fix -->
### `tidy fix`

- **What it does:** Applies newline and whitespace normalization to text files. A directory walk skips binary and invalid UTF-8 files. Naming one explicit binary file fails with `error_kind: "binary"` (exit 1). Naming one explicit invalid UTF-8 file fails with `error_kind: "invalid_encoding"` (exit 1). With no write-policy flags (and without `--respect-editorconfig`), it enables final-newline and trailing-whitespace fixes and unmixes mixed line endings so it matches the issues bare `tidy check` always reports. Uniform CRLF or LF files stay as they are unless `--normalize-eol` is set. Pass explicit flags (or EditorConfig) to narrow the fix set.
- **Use when:** Existing files already need cleanup and the cleanup itself is the task.
- **Prefer instead:** Use write policy flags on another write command when normalization should only apply to files already being touched by that command.

## `tx` reference

`tx` is the place where Patchloom's features compose. Use [Core Concepts](../getting-started/concepts.md) for the canonical explanation of rollback and exit codes, and [examples](https://github.com/patchloom/patchloom/tree/main/examples) for plan templates.

### Plan fields

<!-- ref:tx-field:version -->
### `version`

- **What it does:** Declares the plan schema version. Patchloom rejects plans whose version does not match the version it supports.
- **Use when:** Every plan must include this field. It ensures forward-compatibility safety so an old patchloom build does not silently misinterpret a plan written for a newer schema.
- **Required:** Yes. Plans without a version field are rejected.

<!-- ref:tx-field:cwd -->
### `cwd`

- **What it does:** Sets the base directory used to resolve relative paths inside the plan.
- **Use when:** You need plan operations and lifecycle steps to run from a specific subdirectory under the invocation root.
- **Important:** Relative values resolve from the invocation working directory (`--cwd` or the process cwd), not from the plan file's directory. In MCP mode, `plan.cwd` must be a **relative** path under the server workspace root; it is honored for op path re-rooting. Absolute path strings, `../` escapes, and combining `cwd` with `for_each` are rejected as invalid params (not silently stripped). If the resolved path does not exist or is not a directory, the plan is rejected with PARSE_ERROR (exit 4).
- **Prefer instead:** Use the CLI `--cwd` flag when the directory choice is a caller concern rather than part of the plan itself.

<!-- ref:tx-field:write_policy -->
### `write_policy`

- **What it does:** Applies newline, EOL, and whitespace normalization across all pending writes in the plan.
- **Use when:** Every write in the transaction should share the same normalization policy.
- **Fields:** Supports `ensure_final_newline` (bool), `normalize_eol` (`keep`, `lf`, `crlf`, or `cr`), `trim_trailing_whitespace` (bool), and `collapse_blanks` (bool).
- **Failure behavior:** Invalid `normalize_eol` values exit **1** with `error_kind: "invalid_input"` (not `operation_failed` / 9).
- **Precedence:** Patchloom starts from the invocation's per-file write policy, including CLI flags and any `--respect-editorconfig` values, then overrides only the keys set here.
- **Prefer instead:** Use CLI write flags when one invocation needs defaults, but the plan itself should stay generic.

<!-- ref:tx-field:strict -->
### `strict`

- **What it does:** Rolls back file writes when a format or validation step fails. Defaults to `true` when omitted from the plan.
- **Use when:** Partial writes are unacceptable and post-write failure should behave like a full transaction failure (the default for agent workflows).
- **Prefer instead:** Set `"strict": false` in the plan, `[tx] strict = false` in `.patchloom.toml`, or `patchloom tx plan.json --apply --no-strict` when writes may stay on disk even if later validation reports a problem.

<!-- ref:tx-field:operations -->
### `operations`

- **What it does:** Lists the ordered mutations that make up the transaction.
- **Alias:** `ops` is accepted on deserialize (common agent shorthand). Serialized plans still emit `operations`.
- **Use when:** One logical change spans several steps or several mutation types.
- **Prefer instead:** Use a standalone command when one direct operation is enough.
- **Unknown keys:** Extra keys on an operation warn and are ignored. `command` is not an operation field. It is only the shell alias on `format` and `validate` steps. An operation that sets `command` warns and does not run that string.

<!-- ref:tx-field:format -->
### `format`

- **What it does:** Runs shell commands after writes are staged to disk but before validation. The steps still run when every file operation is already satisfied. A plan that only lists `format` or `validate` runs those commands.
- **Use when:** Generated or edited files should be normalized by tools like `cargo fmt`, `prettier`, or `black` as part of the same workflow.
- **Step fields:** Each entry accepts `cmd` (required shell command) and `timeout` (seconds, default `60`).
- **Failure behavior:** Any non-zero exit or timeout fails the transaction. Error output reports the failing step number, exit status, the lifecycle working directory (`cwd`), and a truncated snippet of the command's stderr when available. With `strict: true`, Patchloom rolls back the staged writes.
- **Prefer instead:** Run formatting outside `tx` when it does not need to participate in the transaction's success criteria.

<!-- ref:tx-field:validate -->
### `validate`

- **What it does:** Runs shell commands that decide whether the transaction should be reported as valid.
- **Use when:** Build, test, or policy checks are part of the definition of success for the change.
- **Step fields:** Each entry accepts `cmd` (required shell command), `required` (bool, default `false`), and `timeout` (seconds, default `60`).
- **Failure behavior:** `required: true` makes the step gate transaction success. `required: false` still reports the validation problem to stderr. Error output reports the failing step number, exit status, the lifecycle working directory (`cwd`), and a truncated snippet of the command's stderr when available.
- **Prefer instead:** Use standalone verification outside `tx` when the mutation and the validation lifecycle should stay separate.

<!-- ref:tx-field:verify -->
### `verify`

- **What it does:** Runs pre/post-operation symbol verification checks to ensure structural safety.
- **Use when:** A refactoring plan must preserve the number of functions, test methods, or other AST symbols.
- **Field value:** Array of check objects. Each is either `{"kind": "function", "attr": "test"}` (symbol count) or `{"check": "unique_names"}` (named check).
- **CLI equivalent:** `--verify="kind=function,attr=test"` (repeatable).
- **Failure behavior:** When a check fails, the transaction rolls back and exits with `VALIDATION_FAILED` (6).
- **Prefer instead:** Omit when the plan only touches configuration files or non-code content.

<!-- ref:tx-field:for_each -->
### `for_each`

- **What it does:** Glob-driven batch expansion. When present, the plan's `operations` are treated as templates and expanded once per matching file. Template variables (`{path}`, `{item}` as an alias for `{path}`, `{dir}`, `{stem}`, `{ext}`, `{name}`) are substituted in all operation fields. A path field that is still a lone `{placeholder}` after expansion is rejected as `invalid_input` (not a later opaque `not_found`).
- **Escape mechanism:** Double the braces to produce a literal brace in the output. `{{path}}` becomes `{path}` (not substituted), `{{stem}}` becomes `{stem}`, etc. Use this when operation values must contain literal brace-wrapped text that should not be treated as template variables.
- **Use when:** The same structural transform (extract tests, add headers, reorder symbols) must be applied to many files matching a glob pattern.
- **Field value:** Object with `glob` (required), `exclude` (optional array of glob patterns), and `filter` (optional, e.g. `has_symbol(tests)`).
- **MCP:** Do not set `for_each` together with `plan.cwd` (rejected). Use workspace-relative `{path}` templates without `cwd`.
- **Failure behavior:** A zero-match glob is `no_matches` (exit 3 / `EditErrorKind::NoMatch`), not a successful empty apply. Combining `plan.cwd` with `for_each` is `invalid_input`. A glob (or exclude glob) that globset cannot parse, and a `filter` other than `has_symbol(NAME)`, are `invalid_input` (exit 1), not `parse_error` (exit 4). If any expanded operation fails, the entire batch rolls back atomically.

<!-- ref:tx-field:agent_preset -->
### `agent_preset`

- **What it does:** When true, every `replace` in the plan uses the library agent preset: `unique`, `require_change`, fuzzy matching with floor 0.90, and `allow_absent_old` false. Those four fields on the op are ignored for that run. A `command_position` replace stays exact: the preset does not force fuzzy on it. `unique`, `require_change`, and `allow_absent_old: false` still apply. An op that sets `fuzzy: true` itself is still rejected.
- **Use when:** An agent wants one switch instead of setting the four fields on every replace. Leave it off for replace-all or a looser fuzzy floor.
- **Field value:** Boolean. Omitted is false.
- **Failure behavior:** Same as the preset fields themselves (`ambiguous`, `no_matches`, `fuzzy_span_suspicious`). A zero-match replace fails closed.

<!-- ref:tx-field:expected_sha256 -->
### `expected_sha256`

- **What it does:** Map of plan path to the sha256 hex of that file's text before the plan runs. The engine checks that pre-plan text before the op uses the file, including when an earlier op in the same plan already changed the pending body. When the plan path contains `..`, the hash is of the resolved file, and the map key stays that plan path. A binary file, invalid UTF-8, or a special node is hashed from the on-disk bytes (link text in entry mode), not from the empty pending snapshot. A directory `tidy.fix` checks each child under the plan-relative key. A canonical path that is not under the plan cwd does not skip the check. A `..` path and a plain path that resolve to the same file share one pending body; the map key is still the spelling on each op. `read` also returns `sha256` of the whole file, including when `lines` or `offset`/`limit` returns a slice. For `file.delete`, `file.rename`, and a patch path that uses entry mode, a symlink is hashed as the link text. The check does not open the target. `read` follows a symlink, so its `sha256` is the target text and does not match a delete or rename of the link.
- **Use when:** A write must apply only if the file is still the version that was read. Same idea as HTTP `If-Match` and a whole-file checksum on a line edit.
- **Field value:** Object of path to 64 hex characters. Omitted skips the check.
- **Failure behavior:** A mismatch or a missing file is `error_kind: stale` (exit 1) and nothing is written. A symlink mismatch on an entry-mode path reports the link-text hash. A hash that is not 64 hex characters is `invalid_input`.

### Transaction operations

The operations below are the building blocks inside `operations`.

<!-- ref:tx-op:replace -->
### `replace`

- **What it does:** Runs text replacement inside a transaction.
- **Use when:** A text rewrite needs to share atomic rollback, formatting, or validation with other operations.
- **Requires:** Exactly one of `to`, `insert_before`, or `insert_after`, matching top level `replace`.
- **Regex insert semantics:** In regex mode, `insert_before` and `insert_after` preserve the matched text, they do not insert the raw pattern string.
- **Optional fields:** `case_insensitive` (bool, default false), `multiline` (bool, default false), and `if_exists` (bool, default false) match the top level `replace --case-insensitive`, `--multiline`, and `--if-exists` flags. Library-aligned plan fields: `require_change` (bool, default false; hard-fails the op on zero matches when `if_exists` is false) and `command_position` (bool, default false; shell invocable rewrite).
- **Related:** top level `replace`

<!-- ref:tx-op:apply.fragment -->
### `apply.fragment`

- **What it does:** Applies a freeform fragment with a required placement anchor inside a transaction (Morph-style `// ... existing code ...` lines stripped).
- **Use when:** Batching Morph-class freeform snippets with known after/before/old anchors.
- **Requires:** Exactly one of `after`, `before`, or `old`. Non-empty `fragment` after marker strip. `unique` defaults true.
- **Related:** CLI `apply-fragment`, MCP `apply_fragment`, top level `replace`

<!-- ref:tx-op:doc.set -->
### `doc.set`

- **What it does:** Runs a targeted structured set inside a transaction.
- **Pending body:** A `doc.set` pair on `sub/../app.json` and `app.json` shares the same pending body as a text `replace` of those spellings.
- **Use when:** A precise config update must be bundled atomically with other repo changes.
- **Field naming:** Use `selector` for the path expression in `doc.set`, `doc.delete`, `doc.append`, `doc.prepend`, `doc.update`, `doc.ensure`, and `doc.delete_where`.
- **Optional fields:** `if_exists` (bool, default false). When true, a missing file or missing selector is a soft success (no write). The key is not created. Default remains fail-hard (`not_found` for a missing file; a missing selector creates the key).
- **Related:** top level `doc set`

<!-- ref:tx-op:doc.delete -->
### `doc.delete`

- **What it does:** Removes a structured value inside a transaction.
- **Use when:** Schema cleanup should happen as one step in a larger atomic change.
- **Related:** top level `doc delete`

<!-- ref:tx-op:doc.merge -->
### `doc.merge`

- **What it does:** Deep merges structured content inside a transaction.
- **Use when:** Several related structured fields should change together as part of one plan.
- **Related:** top level `doc merge`

<!-- ref:tx-op:doc.append -->
### `doc.append`

- **What it does:** Appends to an array inside a transaction.
- **Use when:** List growth must stay atomic with other edits in the same plan.
- **Related:** top level `doc append`

<!-- ref:tx-op:doc.prepend -->
### `doc.prepend`

- **What it does:** Prepends to an array inside a transaction.
- **Use when:** Ordered config precedence should change as part of a larger atomic mutation.
- **Related:** top level `doc prepend`

<!-- ref:tx-op:doc.update -->
### `doc.update`

- **What it does:** Updates all matching structured nodes inside a transaction. Matching is via the `selector` field (wildcards and selector predicates), not a separate predicate field.
- **Use when:** A broad structured rewrite should be coupled to other edits and validations.
- **Failure behavior:** When the selector matches nothing, the plan exits 3 (`no_matches`); unlike idempotent `doc.delete`, a miss is an error.
- **Related:** top level `doc update`

<!-- ref:tx-op:doc.move -->
### `doc.move`

- **What it does:** Moves or renames a structured selector path inside a transaction.
- **Use when:** Schema migration must stay atomic with related code or docs edits.
- **Related:** top level `doc move`

<!-- ref:tx-op:doc.ensure -->
### `doc.ensure`

- **What it does:** Adds a structured value only if it is missing, inside a transaction.
- **Use when:** Idempotent bootstrapping should happen together with other plan steps.
- **Related:** top level `doc ensure`

<!-- ref:tx-op:doc.delete_where -->
### `doc.delete_where`

- **What it does:** Deletes array items matching a predicate inside a transaction.
- **Use when:** Targeted list cleanup must be coordinated with other transactional edits.
- **Related:** top level `doc delete-where`

<!-- ref:tx-op:md.replace_section -->
### `md.replace_section`

- **What it does:** Replaces a markdown section body inside a transaction. The section ends at the next heading of the same or higher level; nested lower-level headings are included in the replaced range.
- **Use when:** Docs regeneration should be part of a larger all or nothing repo change. Prefer peer-level headings when siblings must survive.
- **Failure behavior:** Missing heading exits 3 (`no_matches`) with the heading name in the error.
- **Related:** top level `md replace-section`

<!-- ref:tx-op:md.insert_after_heading -->
### `md.insert_after_heading`

- **What it does:** Inserts markdown content immediately after a heading line (before existing body) inside a transaction.
- **Use when:** A release note or docs annotation under a heading must be added atomically with code or config changes.
- **Related:** top level `md insert-after-heading`; sibling sections: `md.insert_after_section`

<!-- ref:tx-op:md.insert_after_section -->
### `md.insert_after_section`

- **What it does:** Inserts markdown content after the full section body (sibling placement) inside a transaction.
- **Use when:** Adding a new section after an existing section's content as part of a multi-op plan.
- **Related:** top level `md insert-after-section`

<!-- ref:tx-op:md.insert_before_heading -->
### `md.insert_before_heading`

- **What it does:** Inserts markdown content before a heading line inside a transaction.
- **Use when:** Docs structure must change as one step in a broader plan.
- **Related:** top level `md insert-before-heading`

<!-- ref:tx-op:md.upsert_bullet -->
### `md.upsert_bullet`

- **What it does:** Ensures a markdown bullet exists inside a transaction.
- **Use when:** Idempotent docs or checklist updates should stay coupled to other edits.
- **Related:** top level `md upsert-bullet`

<!-- ref:tx-op:md.table_append -->
### `md.table_append`

- **What it does:** Appends a markdown table row inside a transaction.
- **Use when:** Documentation tables should be updated together with the code or metadata they describe.
- **Related:** top level `md table-append`

<!-- ref:tx-op:md.move_section -->
### `md.move_section`

- **What it does:** Moves a markdown section to a new position, optionally to a different file. The moved range ends at the next heading of the same or higher level; nested lower-level headings move with the parent.
- **Use when:** Section reordering or cross-file moves should be atomic with the rest of the plan.
- **Related:** top level `md move-section`

<!-- ref:tx-op:md.dedupe_headings -->
### `md.dedupe_headings`

- **What it does:** Removes later whole sections whose heading text+level already appeared (heading and body until the next same-or-higher heading). Unique content under the second heading is discarded, not merged.
- **Use when:** Cleanup of generated docs should stay atomic with the rest of the plan. Do not use when duplicate headings intentionally hold different bodies that must both survive.
- **Related:** top level `md dedupe-headings`

<!-- ref:tx-op:md.lint_agents -->
### `md.lint_agents`

- **What it does:** Lints an AGENTS.md file for common problems (duplicate headings, dangerous commands outside code fences, missing final newline) inside a transaction.
- **Use when:** Agent rules validation should be part of a larger plan, e.g., lint before and after markdown edits to confirm no new issues.
- **Related:** top level `md lint-agents`, MCP `md_lint`

<!-- ref:tx-op:tidy.fix -->
### `tidy.fix`

- **What it does:** Applies tidy normalization inside a transaction. A directory path expands with the same ignore-aware walker as CLI `tidy fix` (one write per text file; #2534). Path globs are not dest-glob expand; use `for_each` for glob batches.
- **Use when:** Text cleanup should be part of the same atomic success criteria as other edits, including a whole directory the way CLI `tidy fix docs/` works.
- **Defaults (#1840):** When the op omits write-policy fields, matches bare CLI `tidy fix`: trim trailing whitespace and ensure final newline; mixed EOL flattens to the dominant style; uniform CRLF/LF stays. Set `normalize_eol: keep` to opt out of flattening. Precedence: tidy defaults → plan `write_policy` → op fields. At commit, plan `write_policy` is not re-applied to paths last written by `tidy.fix` so op fields stick (#1847); CLI/EditorConfig policy still applies. A later non-tidy write clears that and restores full plan policy.
- **Related:** top level `tidy fix`

<!-- ref:tx-op:file.append -->
### `file.append`

- **What it does:** Appends content to the end of an existing file inside a transaction. Inserts a newline separator if the file does not end with one. A symlink to a regular file is followed. A dangling symlink is `invalid_input`. A binary target, including through a symlink, is `binary` and is not written.
- **Use when:** Adding content to a file must be atomic with other operations in the same plan. Fails if the file does not exist.
- **Related:** top level `append`

<!-- ref:tx-op:file.prepend -->
### `file.prepend`

- **What it does:** Prepends content to the beginning of an existing file inside a transaction. Symlink and binary rules match `file.append`.
- **Use when:** Adding a header, license, or shebang line must be atomic with other operations in the same plan. Fails if the file does not exist.
- **Related:** `file.append`, top level `append`

<!-- ref:tx-op:notebook.edit -->
### `notebook.edit`

- **What it does:** Replaces the source of one Jupyter cell inside a transaction, addressed by the cell `id`. The new body is one string and is stored as an nbformat array of lines. Cell type, outputs, and the rest of the file stay put. The cell is not run.
- **Use when:** An agent should change one notebook cell without editing the raw JSON `source` array through `doc.set`.
- **Failure behavior:** A missing cell id is `no_matches`. A duplicate id is `ambiguous`. A missing file is `not_found`. Invalid notebook JSON is `parse_error`. The same body does not rewrite the file.
- **Related:** `doc.set` for JSON that is not a notebook cell

<!-- ref:tx-op:file.create -->
### `file.create`

- **What it does:** Creates a file inside a transaction.
- **Use when:** New files must appear only if the full plan succeeds.
- **Related:** top level `create`

<!-- ref:tx-op:file.delete -->
### `file.delete`

- **What it does:** Deletes a file inside a transaction.
- **Use when:** File removal should roll back if later format or validation steps fail.
- **Optional fields:** `if_exists` (bool, default false). When true, a missing file is a soft success (no write). Default remains fail-hard (`not_found`).
- **Related:** top level `delete`

<!-- ref:tx-op:file.rename -->
### `file.rename`

- **What it does:** Renames (moves) a file, symlink, or special node inside a transaction. Path-only for non-regular files so symlink targets are never rewritten by write policy.
- **Use when:** File renames should roll back if later format or validation steps fail. More efficient than `read` + `file.create` + `file.delete` as a single operation.
- **Related:** top level `rename`

<!-- ref:tx-op:search -->
### `search`

- **What it does:** Searches a file for a pattern inside a transaction and includes match results in the JSON output without writing anything.
- **Use when:** An agent needs to locate patterns before replacing them in the same plan, enabling locate-then-edit in a single call.
- **Optional fields:** `literal`, `regex`, `case_insensitive`, `multiline`, `invert_match`, `context`/`before_context`/`after_context`, `globs`, `exclude_patterns`, `custom_ignore_filenames` (for agent/tool ignore layering), `max_results`, `assert_count`. Match and ignore options match the top-level `search` command. File-list modes (`--files-with-matches` / `--files-without-match` / `--count`) are CLI and MCP `search_files` only.
- **Related:** top level `search`

<!-- ref:tx-op:read -->
### `read`

- **What it does:** Reads a file inside a transaction and includes its content in the JSON output without writing anything. The JSON read result carries the same line metadata as top level `read` (`start_line`, `end_line`, `total_lines`), and when no line range is requested it preserves the raw file content exactly.
- **Use when:** An agent needs to inspect file content before or after other operations in the same plan, enabling "understand then edit" in a single call.
- **Related:** top level `read`

<!-- ref:tx-op:patch.apply -->
### `patch.apply`

- **What it does:** Applies a unified diff inside a transaction. Supports `on_stale: "merge"` for three-way merge when the on-disk file diverged from the patch base, and `allow_conflicts: true` to write conflict markers instead of failing during staging. Empty-hunk `+++ /dev/null` (git `deleted file mode`, no hunks) unlinks. A hunked delete applies the minus lines first; leftover bytes rewrite the file (preview `--diff`). Path-only unlink is `file.delete`.
- **Use when:** Patch replay needs to compose with earlier in-plan edits and share the same rollback or validation behavior.
- **Failure behavior:** Merge conflicts without `allow_conflicts` exit **8** (`CONFLICTS`) with `error_kind: "conflicts"` under `--json` (not generic `operation_failed` / 9). Stale context without merge exits **5** (`ambiguous`). Stale minus lines on a hunked delete leave the file in place; regenerate minus lines from the current file, or use `file.delete` for path-only unlink.
- **Related:** top level `patch apply`, `patch merge`

<!-- ref:tx-op:ast.rename -->
### `ast.rename`

- **What it does:** Renames all occurrences of an identifier within a file using tree-sitter AST awareness, skipping strings, comments, and documentation. References inside the renamed symbol and callers are updated atomically. Fields are `path`, `old`, and `new` (same names as `replace` / `ast.replace`). CLI: `ast rename <path> --old <OLD> --new <NEW>`.
- **Use when:** You need a precise identifier rename that respects language semantics (e.g., renaming `old_fn` to `new_fn` without touching the string `"old_fn"` in a log message).
- **Failure behavior:** Missing identifier exits 3 (`no_matches`) with the old name in the error (plan and CLI).
- **Related:** `replace` (text-level), `ast replace`

<!-- ref:tx-op:ast.replace -->
### `ast.replace`

- **What it does:** Replaces text inside one named symbol, or inside one tree-sitter node kind when `kind` is set and `symbol` is empty. Text outside that scope is left as it is.
- **Use when:** You need to change a value inside one function, or limit the edit to a node kind such as `line_comment` and omit the symbol.
- **Failure behavior:** A missing symbol, or no text in the kind, exits **3** (`no_matches`). The error names the kind when `kind` is set. A replace on a file with no grammar exits **1** (`invalid_input`) and says `no grammar`. That covers a symbol with no kind, and a kind with or without a symbol. Empty symbol and empty kind is `invalid_input`.
- **Related:** `replace` (file-level), `ast.rename` (identifier rename)

<!-- ref:tx-op:ast.replace_symbol -->
### `ast.replace_symbol`

- **What it does:** Replaces a whole symbol span, including leading doc comments and attributes, with new source. `content` is re-indented to the symbol's column. Fields: `path`, `symbol`, `content`. CLI: `ast replace-symbol`. MCP: `ast_replace_symbol`.
- **Use when:** You need to rewrite a function or type as a unit without sending the old body as `--old`.
- **Failure behavior:** Missing symbol exits **3** (`no_matches`) with `error_kind: "no_matches"`.
- **Related:** `ast.replace` (text inside a symbol), `ast.delete_symbol`

<!-- ref:tx-op:ast.delete_symbol -->
### `ast.delete_symbol`

- **What it does:** Removes a whole symbol span, including leading doc comments and attributes, and collapses surrounding blank lines to one. Fields: `path`, `symbol`. CLI: `ast delete-symbol`. MCP: `ast_delete_symbol`.
- **Use when:** You want to delete a function or type without a text `--old` / empty `--new` round trip.
- **Failure behavior:** Missing symbol exits **3** (`no_matches`) with `error_kind: "no_matches"`.
- **Related:** `ast.replace_symbol`, `ast.replace`

<!-- ref:tx-op:ast.rewrite_signature -->
### `ast.rewrite_signature`

- **What it does:** Rewrites a function signature using tree-sitter. Structured fields `visibility`, `parameters`, and `return_type` map to [`FunctionSigEdit`](https://docs.rs/patchloom); optional `new_signature` replaces the whole signature span. Field `old` (alias `name`) is the function name. CLI: `ast rewrite-signature`. Library: `api::ast_rewrite_signature`. MCP: `ast_rewrite_signature`.
- **Body gap:** High-level paths accept a logical `new_signature` without trailing whitespace and preserve the original gap before `{` (or insert a conventional space if the original was already glued). Trait/extern forms ending in `;` do not get a spurious space. See #1503 / `splice_function_signature`.
- **Use when:** Changing parameter lists, visibility, or return types without a brittle line scan (LLM agent hosts and embedders).
- **Failure behavior:** Missing function name exits 3 (`no_matches`) with the function name in the error; JSON plans report `error_kind: "no_matches"`.
- **Visibility:** On Java, `visibility` replaces only `public`, `protected`, or `private`. `static`, `final`, and annotations stay. When there is no access keyword, the new visibility is inserted at the start of the signature.
- **Return type:** On C and C++, the span includes qualified names, `auto`, `decltype`, and a preceding type qualifier such as `const` when only whitespace separates it from the type. Swift takes `-> Int` (the arrow is part of the text). Kotlin and PHP take `: Int` or `: string` (the colon is part of the text). C# takes the type only, such as `Task<string>`, placed before the name; an empty C# return is `invalid_input`. Ruby can replace parameters and has no return type. Shell parameters and return types, a Ruby return type, visibility on these languages, and HTML or CSS stay `invalid_input` and do not write.
- **Related:** `ast.replace`, `ast.rename`

<!-- ref:tx-op:ast.insert -->
### `ast.insert`

- **What it does:** Inserts new source code at a position relative to an existing symbol (before, after, inside-start, inside-end). Handles indentation matching and blank-line separation. CLI: `ast insert PATH --content CODE --after SYMBOL`.
- **Use when:** You need to add a new function, field, or statement adjacent to or inside an existing symbol without manually computing line numbers.
- **Failure behavior:** Missing container/adjacent symbol exits **3** (`no_matches`) with `error_kind: "no_matches"`.
- **Related:** `ast.wrap`, `ast.group`

<!-- ref:tx-op:ast.wrap -->
### `ast.wrap`

- **What it does:** Wraps an existing symbol with a prefix and suffix, re-indenting the original body. Commonly used for wrapping a function in an `impl` block, a `mod` block, or an `if` guard. CLI: `ast wrap PATH --wrapper "mod tests" --symbols a,b`.
- **Use when:** You need to add structural nesting around an existing symbol (e.g., wrapping free functions in an `impl`, adding `#[cfg(test)]` module wrappers).
- **Failure behavior:** Missing symbol or empty symbols list exits **3** / **1** (`no_matches` / `invalid_input`). Bad line-range numbers use `invalid_input`.
- **Related:** `ast.insert`, `ast.group`

<!-- ref:tx-op:ast.imports -->
### `ast.imports`

- **What it does:** Adds or removes import statements from a file. Supports `add` and `remove` actions with deduplication. Language-aware: handles `use` (Rust), `import` (Python/JS/TS/Go/Java), `#include` (C/C++). CLI: `ast imports PATH --add "use std::io;"`.
- **Use when:** You need to manage imports programmatically after moving symbols, adding new dependencies, or cleaning up unused imports.
- **Related:** `ast.move`, `ast.extract_to_file`

<!-- ref:tx-op:ast.reorder -->
### `ast.reorder`

- **What it does:** Reorders top-level symbols (or symbols inside a scope) according to a strategy: `alphabetical`, `reverse`, `kind-first` (types before functions), or a custom ordered list of names. Preserves attached doc comments and attributes. CLI: `ast reorder PATH --order alphabetical`.
- **Use when:** You want to enforce a consistent declaration order (e.g., alphabetical functions, types-first convention) or manually arrange symbols to match a specification.
- **Failure behavior:** Missing container symbol exits **3** (`no_matches`). Malformed custom order items exit **1** with `invalid_input`.
- **Related:** `ast.group`, `ast.move`

<!-- ref:tx-op:ast.group -->
### `ast.group`

- **What it does:** Moves one or more symbols into a new or existing module block within the same file. Supports a preamble (e.g., `use super::*;`) and configurable placement (first-symbol position, end of file, or after a specific symbol). CLI: `ast group PATH --module tests --symbols a,b`.
- **Use when:** You want to organize related symbols into a `mod tests { ... }` block or group utility functions into a sub-module without extracting to a separate file.
- **Failure behavior:** Missing symbols exit **3** (`no_matches`) with `error_kind: "no_matches"`.
- **Related:** `ast.extract_to_file`, `ast.move`, `ast.reorder`

<!-- ref:tx-op:ast.move -->
### `ast.move`

- **What it does:** Moves symbols from one file to another, removing them from the source and inserting at a specified position in the target. Supports creating the target file with an optional prepend. Preserves attached doc comments and attributes. Set `update_imports` (Rust only) with `old_module_path` and `new_module_path` to rewrite consumer `use` statements of the moved symbols (default off; missing module paths fail with `invalid_input`). CLI: `ast move PATH --target DEST --symbols a,b`.
- **Use when:** You need to relocate functions, structs, or constants between files during a refactoring (e.g., moving helpers from `lib.rs` to `utils.rs`).
- **Failure behavior:** Missing source or target anchor symbols exit **3** (`no_matches`) with `error_kind: "no_matches"`. `update_imports: true` without both module paths, or `update_imports: true` on a non-Rust file, exits **1** with `error_kind: "invalid_input"`.
- **Insert at start:** A first line that starts with `#![` is a Rust inner attribute, not a shebang. `position: start` inserts after the whole attribute, including a multiline `#![cfg_attr(`.
- **Related:** `ast.extract_to_file`, `ast.group`, `ast.imports`

<!-- ref:tx-op:ast.extract_to_file -->
### `ast.extract_to_file`

- **What it does:** Extracts a single symbol from a source file into a new target file. For module blocks, it can unwrap the module wrapper and un-indent the body. Leaves an optional replacement text (e.g., `mod tests;`) in the source. Supports a prepend for the target (e.g., `use super::*;`). Set `update_imports` (Rust only) with `old_module_path` and `new_module_path` to rewrite consumer `use` statements of the extracted symbol (default off; missing module paths fail with `invalid_input`). CLI: `ast extract-to-file --source SRC --symbol NAME --target DEST`.
- **Use when:** You want to extract a test module, a large struct, or a helper block into its own file while leaving a `mod` declaration behind.
- **Failure behavior:** Missing symbol exits **3** (`no_matches`) with `error_kind: "no_matches"`. Existing target without force exits **1** with `error_kind: "already_exists"`. `update_imports: true` without both module paths, or `update_imports: true` on a non-Rust file, exits **1** with `error_kind: "invalid_input"`.
- **Related:** `ast.split`, `ast.move`, `ast.imports`

<!-- ref:tx-op:ast.split -->
### `ast.split`

- **What it does:** Splits a file into multiple target files by distributing symbols. Each target specifies which symbols it receives and an optional prepend. Symbols not assigned to any target stay in the source (controlled by `keep_in_source`). Supports `source_suffix` and `source_prefix` for adding `mod` declarations. Enforces exhaustive accounting by default. CLI: `ast split --source SRC --targets '[{"path":"a.rs","symbols":["A"]}]'`.
- **Use when:** A file has grown too large and you want to distribute its symbols across several new files in one atomic operation, with `mod` re-exports generated automatically.
- **Failure behavior:** Duplicate or unaccounted symbols exit **1** with `error_kind: "invalid_input"`.
- **Related:** `ast.extract_to_file`, `ast.move`, `ast.group`

## Library API

- **What it does:** Use patchloom as a Rust library (`default-features = false`, enable `ast`/`mcp` as needed). High level entry points in `patchloom::api` (search, replace_text, etc), plus `execute_plan`, `make_plan`, `PathGuard` for containment, and full plan types for tx. All public types are `Send + Sync`.
- **Use when:** Embedding in LLM coding agents, custom tools, or tests without CLI spawn overhead. See `cargo doc --no-default-features --features ast --open`.
- **Notable:** `search_directory(root, pattern, opts)` for parallel content search with globs/context (library equivalent of CLI search). Error paths and guards documented in api.rs.
- **Related:** README "As a library", `src/api.rs`, `src/lib.rs` docs, examples/README.md entry for search_directory.

### Embedder surfaces (LLM agent hosts)

| Need | API |
|------|-----|
| Fail-closed text replace | `ReplaceOptions.require_change` + `edit_error_kind` / `classify_error`; prefer `ReplaceOptions::for_agent()` for shared agent primary+fallback policy (`unique`, `require_change`, fuzzy @ `AGENT_MIN_FUZZY_SCORE` 0.90, `allow_absent_old: false`, `refuse_suspicious_fuzzy: true`; #1965 / #2005). Approximate recovery stays a one-line override (`allow_absent_old: true`), not a second constructor (#1980). Custom options: refuse over-wide spans with `api::fuzzy_span_suspicious` / `FuzzySpanPolicy` (#1981); multi-op use `op_honesty` (#2006) or `refuse_batch_if_suspicious_fuzzy` (#2064) |
| Plan `for_each` without `cli` | `api::expand_for_each` / `execute_plan` (needs `files`; #2169). Expands before PathGuard. Zero-match is `NoMatch`. Do not combine with `plan.cwd`. |
| Plan format/validate shell | Raw `sh -c` / `cmd /C`. MCP strips. `api::lifecycle_cmds` + `api::refuse_lifecycle_shell_metas`; `execute_plan(..., Some(guard))` refuses metas as `GuardRejected` (#2168). `true` / `cargo fmt` / `rustfmt` still run. |
| Patch dest preflight | `api::unquote_git_c_string` / `parse_diff_file_path` / `parse_diff_git_paths` / `patch_declared_paths` (#2170–#2176). Do not quote-peel only or whitespace-split `diff --git`. `parse_diff_git_paths` accepts the full line or the pair after that prefix. Git copy creates dest and keeps source. Empty-create apply writes an empty dest and reports `changed: true`. Mixed binary/empty-create dests are listed; apply refuses unsupported git-meta. |
| Codex Begin Patch | `looks_like_begin_patch` / `begin_patch_declared_paths` / `apply_patch` / `apply_patch_file` / `apply_begin_patch` (#2219). Mixed Begin Patch + unified-diff is a typed error. Update hunks require a unique exact match. Do not copy a Begin Patch parser. |
| SEARCH/REPLACE unique apply | `parse_search_replace` / `apply_search_replace_blocks` / `apply_search_replace_document` / `looks_like_search_replace` (#2220/#2221/#2584). `apply_patch` / `apply_patch_file` / CLI `patch apply` / MCP `apply_patch` detect the grammar. Dest is the path above `-------` after SEARCH. Dest-less applies to `apply_patch`'s path (`file_hint`); multi-file / `apply_patch_file` / CLI / MCP still need dest. Default unique on the four-argument functions (multi-match is `ambiguous`, no write; the error names `apply_search_replace_document` and `apply_patch_with_replace_all`). `apply_patch_with_replace_all` / `apply_patch_file_with_replace_all` (`replace_all: true`), MCP `replace_all`, or CLI `--replace-all` updates every exact match. `true` on a unified diff or Begin Patch is `invalid_input` and does not write. Empty SEARCH is invalid input. Do not flip `ReplaceOptions.unique` on generic `replace_text`. |
| Non-`anyhow` error kinds | `classify_error(&dyn Error)` / `classify_error_ref` (#1659); `EditErrorKind::FormatFailed` for post-write hooks; `EditErrorKind::TypeError` for multi-doc / wrong-root doc navigation (CLI `error_kind: type_error`; #1883); `EditErrorKind::AlreadyExists` for create/rename dest-exists (#1947); `EditErrorKind::NotFound` / `Conflicts` / `ChangesDetected` for peels that previously collapsed to `OperationFailed`; `EditErrorKind::Binary` / `InvalidEncoding` for sole-path non-text loads (#1963) |
| CLI-stable error kind strings | `api::error_kind_str(&err)` returns the same strings as CLI JSON (`already_exists`, `not_found`, `guard_rejected`, `binary`, `invalid_encoding`, …) without scraping Display (#1948); bool peels: `is_already_exists`, `is_not_found`, `is_conflicts`, `is_changes_detected`, `is_type_error`, `is_format_failed`, `is_guard_rejected`, `is_invalid_input`, `is_binary`, `is_invalid_encoding`, `is_load_text_strict_fail` (binary\|encoding\|invalid_input), `is_no_match`, `is_ambiguous` |
| Path binary preflight | `api::is_binary_file` / `files::is_binary_file` (8 KiB NUL probe; open fail → false; #1884 / #1910); writers still enforce binary on apply |
| Text I/O honesty | Sole path: `api::load_text` / `files::load_text_strict` (binary → `Binary` / `binary`, invalid UTF-8 → `InvalidEncoding` / `invalid_encoding`; #1894 / #1910 / #1963); peels: `api::is_binary` / `is_invalid_encoding` / `is_load_text_strict_fail`; walks: `try_read_text_file` / `SoftTextSkip` / `read_text_file` (`NotRegularFile` / `not_regular_file` for FIFO/socket/dir; #2122); tx probe `read_and_probe` (content soft, IO hard); sole helper `ops::file::sole_explicit_non_text`; multi-path `explicit_multi_path_non_text_refused` (search/replace/tidy; specials not dropped via `is_file`); patch file+targets Strict (#1896) |
| Multi-doc library merge | `api::doc_merge(path, value, mode, guard, selector)` with `Some("0")` / `Some("[0]")` for document 0; root object overlay on multi-doc is `TypeError` (#1909) |
| Document keys / length | `api::doc_keys(path, selector)` / `api::doc_len(path, selector)` (#2280). Empty or `"."` is the document root. Keys on an array (including multi-doc YAML root) is `TypeError` (`keys on items[0]` / `len on items`). Missing selector is `NoMatch`. Multi-match (`items[*]`) is `Ambiguous` and names `items[0]` / `items[1]`. Missing file (library/CLI/MCP `doc_get`/`doc_has`/`doc_keys`/`doc_len` / `doc_query`) is `NotFound` / `not_found`. |
| Line-oriented insert | `insert_before` / `insert_after` default (#1885): newline when payload looks like a new line or anchor is whole-line; mid-line bare stays byte-exact |
| Shell token rename | `ReplaceOptions.command_position` / `ContentEdit::Replace` (#1666) |
| Scoped symbol replace (literal/regex) | `ast_replace_in_symbol` + `AstReplaceInSymbolOptions.regex` (#1658) |
| Project symbol discovery + multi-file rename | `find_files_with_symbol` then `ast_rename_batch` (#1664); one-shot `ast_rename_project` (#1689) |
| Match honesty (fuzzy confidence) | `EditResult` / `ContentEditsResult` `match_mode` / `match_score` (#1662); CLI/MCP JSON (#1669); plan/tx `TxChange` + aggregate mode/score/`match_count` from engine meta (#1674) |
| Reject weak fuzzy matches | CLI `--min-fuzzy-score` / `ReplaceOptions.min_fuzzy_score` / plan `min_fuzzy_score` / MCP `min_fuzzy_score` (#1687); range `0.0..=1.0` |
| Apply session id for surgical undo | `EditResult.backup_session` after Apply (#1686); pair with `restore_path_from_session` |
| Session id on fail-restore / FormatFailed | `api::backup_session_from_error(&err)` (#2127); also `format_failed_backup_session` / `MutationAfterBackupError` |
| Alternate plan op after fail-closed write-nav | `api::suggested_op_from_error(&err)` → plan serde name (`doc.update`, `doc.delete_where`) when a predicate/wildcard hit `doc.set`/`ensure`/`delete` (#2133); CLI/tx/MCP JSON field `suggested_op` (same values); keep `error_kind: invalid_input` |
| Nested monorepo backup listing | `backup::list_sessions_under` + `ListSessionsOptions` (#1688) |
| Ancestor backup root discovery | `backup::find_backup_roots(path)` walks parents for `.patchloom/backups` (#1934) |
| File op structured kinds | `file_create` / `file_delete` / `file_rename` / `file_append`: dest-exists without force → `AlreadyExists` (#1947); missing path → `NotFound`; dir/empty path → `InvalidInput`; append/prepend on binary → `Binary` / invalid UTF-8 → `InvalidEncoding` (#1963); **path-only** `file_rename` / `file_delete` succeed on binary and invalid UTF-8 with byte backup (#2031); force create overwrites non-text prior (#1962); PathGuard → `GuardRejected` (#1935) |
| Byte span replace | `file_replace_bytes` (#2890), same Apply path as `file_create_bytes`, `file_append_bytes`, and `file_prepend_bytes`. A NUL or non-UTF-8 file is not `Binary` or `InvalidEncoding`. Zero matches is `NoMatch` and does not write. `unique: true` with more than one match is `Ambiguous` and does not write. An identical replacement does not write. `unique: false` replaces every non-overlapping match. `word_boundary` and `command_position` stay on `replace_text`. |
| AST signature rewrite kinds | `ast_rewrite_signature`: missing fn → `NoMatch`; binary → `Binary` (#1963); guard → `GuardRejected` (#1936) |
| In-memory multi-op with real diff headers | `apply_content_edits_with_label` (#1665) |
| Surgical undo one path | `backup::restore_path_from_session(root, ts, path)` (#1660) |
| Post-Apply format/lint + optional revert | `run_post_write_validation` / `PostWriteHooks` (#1663); also `ReplaceOptions.post_write`, `WritePolicyOptions.post_write`, `AstRenameBatchOptions.post_write` (#1690). Revert uses the file parent as backup root even when hooks cwd differs |
| Signature rewrite complete in one write | `ast_rewrite_signature` body-gap invariant (#1661) |

### Backup store

Sessions live in the store root (`<store>/<timestamp>`), and a pre-existing `.patchloom/backups` inside that store does not hide them. The store is visible to Apply on every thread while the guard is alive.

### Shell command-position for embedders

When rewriting package managers or CLI tools in scripts (`pip` → `uv`, `wget` → `curl`), set `command_position: true` so only invocable tokens change:

```text
# before
sudo pip install foo
cmd /c pip install foo
pwsh -Command pip list
uv pip list
pipenv run test

# after (command_position)
sudo uv install foo
cmd /c uv install foo
pwsh -Command uv list
uv pip list          # argument pip kept
pipenv run test      # longer token kept
```

Cannot combine with `regex`, `whole_line`, `multiline`, `nth`, insert-before/after, `fuzzy`, or context anchors (typed `InvalidInput`). Prefer this over `word_boundary` for shell files.
