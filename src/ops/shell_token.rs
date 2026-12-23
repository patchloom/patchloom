//! Shell command-position token matching for agent hosts (#1494).
//!
//! size-waiver: accepted single-domain bulk (policy #1408). One module owns
//! transparent wrapper peeling, duration/flag grammar, and co-located unit
//! coverage for agent install-script rewrites; do not split for LOC alone.
//!
//! A token is in **command position** when it is the invocable command of a
//! simple shell fragment: start of line (after whitespace), after `&&` `|` `;`,
//! or after transparent prefixes (`sudo`, `env KEY=val`…, `timeout`, `nice`, `setsid`,
//! `unshare` / `nsenter` / `taskset`, `chpst` / `softlimit`, `flock` / `chroot` /
//! `envdir` / `setlock` + path, `xargs`, `eval`, and common option flags like `-E` / `-p`).
//! Windows re-parsers are a separate pair, not entries in that prefix list:
//! `cmd` / `cmd.exe` with `/c` or `/k`, and `powershell` / `pwsh` (optional `.exe`)
//! with `-Command`, `-c`, `/Command`, or `/c`. One adjacent command-string quote
//! is skipped for that pair. `bash -c`, `sh -c`, `zsh -c`, and `fish -c` peel
//! one command string. `zsh -o NO_NOMATCH -c` skips that option pair. dash,
//! ash, ksh, mksh, and yash use the same peel. `--noprofile` and `--norc`
//! before `-c` are bash and sh. `-lc` is that `-c` only when `l` is in the
//! row's short slice (not dash or yash). An unquoted script is one word
//! (`bash -c python` rewrites `python`; `bash -c sudo python` does not). A
//! `"` or `'` is skipped only when horizontal whitespace separates it from
//! the command flag. `echo` inside that string stays the command.
//! It is **not** command position when it is an argument (`uv pip`, `cmd /c echo python`)
//! or inside a longer word (`pipenv`).
//!
//! Known false positives:
//! - `command -v pip` may treat `pip` as command position because `-v` is peeled
//!   as a flag after the transparent `command` prefix.
//! - `sudo -u pip install` peels `pip` as the `-u` username argument, then rewrites
//!   it when searching for the token `pip`. Prefer `sudo -u deploy pip` (real user
//!   name) so the invocable token is not also the username.
//!
//! Known limitations:
//! - `cmd /c echo python` does not rewrite `python`. The invocable token is `echo`.
//! - Quotes are not peeled for `eval` (`eval "pip"` stays a non-match). The quote
//!   skip applies after a Windows command flag or any command-string row
//!   (bash, sh, zsh, fish, dash, ash, ksh, mksh, and yash).
//! - `--noprofile` and `--norc` before `-c` are peeled for bash and sh.
//!   `-lc` is `-c` only on rows whose short slice includes `l`. A long option
//!   that takes the next word (`--rcfile FILE`) still stops the walk. A
//!   boolean long after `-c` (`bash -c --noprofile`) is not an option.
//! - Attached zsh `-oVALUE` (`zsh -oNO_NOMATCH -c`) is one token and does not
//!   peel. mksh `-T` is not a boolean and not a value letter (`mksh -T -c`,
//!   `mksh -Tc`). `zsh -b` and `zsh -bc` do not peel: `b` is outside the zsh
//!   short slice, including inside a cluster.
//! - A man-page letter or `--help` / `--version` is not skipped unless that
//!   binary still runs `-c`. `dash -q`, `dash -hc`, `dash --help`, `fish -v`,
//!   `fish --version`, `yash -V`, `yash --help`, `zsh --version`,
//!   `mksh --version`, and `ksh93 --version` do not peel. Fish `+o` and
//!   `fish -cl` do not peel. `fish -lc` does. Fish `--debug` and
//!   `--init-command` consume the next word and are not reparsed.
//!   `fish --command=python` is one token.

/// Transparent prefixes that may appear before a command without making the
/// next token an argument.
const TRANSPARENT_PREFIXES: &[&str] = &[
    "sudo",
    "doas",
    "env",
    "command",
    "builtin",
    "exec",
    "time",
    "nice",
    "nohup",
    // Agent scripts often wrap installs: `timeout 30 pip install`, `stdbuf -oL …`.
    "timeout",
    "stdbuf",
    "ionice",
    // Isolation / privilege wrappers used by agent and CI scripts.
    "setsid",
    "runuser",
    // systemd-run0 alternative to sudo (flags like -u / --user peel as arg-taking).
    "run0",
    // Container entrypoint / drop-privilege wrappers (Docker/K8s agent scripts).
    "gosu",
    "su-exec",
    "tini",
    "dumb-init",
    // s6 / packaging wrappers common in CI and container entrypoints.
    "eatmydata",
    // Namespace / CPU affinity / resource-limit wrappers (CI and sandbox scripts).
    "unshare",
    "nsenter",
    "taskset",
    "prlimit",
    "numactl",
    // Priority / privilege wrappers: `chrt -f 10 cmd`, `setpriv --reuid=… cmd`.
    "chrt",
    "setpriv",
    // Unit / sandbox / session wrappers used in CI and agent install scripts.
    "systemd-run",
    "firejail",
    "dbus-run-session",
    // moreutils: suppress success output, keep failures.
    "chronic",
    // Multicall binary: next token is the applet (busybox wget / busybox sh).
    "busybox", // Invokers that take a command as their first non-option arg.
    "xargs",
    "watch",
    "strace",
    // Shell builtins that re-parse a command string / file.
    "eval",
    "source",
    ".",
    // runit / daemontools process supervisors (flags peel; path-taking below).
    // `chpst -u app pip`, `softlimit -m 1000000 pip`, `s6-softlimit -m N pip`.
    "chpst",
    "softlimit",
    "s6-softlimit",
    // s6-overlay: inject container env then run command.
    "with-contenv",
    // s6 helpers used in service run scripts.
    "s6-sudo",
    "s6-applyuidgid",
];

/// Wrappers whose next non-option argument is a path or user (not the command):
/// `flock /tmp/l pip`, `flock -n /var/lock/x pip`, `chroot /jail pip`,
/// `gosu app pip`, `su-exec nobody pip`, `s6-setuidgid app pip`,
/// `envdir /env pip`, `setlock /tmp/l pip`, `envuidgid app pip`.
const PATH_TAKING_PREFIXES: &[&str] = &[
    "flock",
    "chroot",
    "gosu",
    "su-exec",
    "s6-setuidgid",
    "setuidgid",
    // daemontools / s6: env dir then command; setlock like flock.
    "envdir",
    "s6-envdir",
    "setlock",
    // user then command (daemontools / s6).
    "envuidgid",
    "s6-envuidgid",
];

/// Return true if `token` at byte range `[start, end)` is in shell command position.
pub fn is_command_position(content: &str, start: usize, end: usize) -> bool {
    if start > content.len() || end > content.len() || start >= end {
        return false;
    }
    // Fuzz start/end can land mid-codepoint (`BҸ` + start=2). Slicing
    // `&content[..start]` panics if this is not a char boundary (#2489).
    if !content.is_char_boundary(start) || !content.is_char_boundary(end) {
        return false;
    }
    // Must be a standalone token (word boundary).
    let bytes = content.as_bytes();
    if start > 0 && is_token_char(bytes[start - 1]) {
        return false;
    }
    if end < bytes.len() && is_token_char(bytes[end]) {
        return false;
    }

    let before = &content[..start];
    // Walk backward over whitespace and transparent prefixes on this command fragment.
    let mut rest = before;
    loop {
        // Trim only horizontal whitespace. Newlines are command separators and
        // must not be stripped (multi-line `timeout 30 pip` after a prior line
        // would otherwise peel into the previous command's tokens).
        rest = rest.trim_end_matches([' ', '\t']);
        if rest.is_empty() {
            return true;
        }
        let last = rest.as_bytes()[rest.len() - 1];
        // Command separator → command position. A backslash-newline
        // continuation is not a separator (#2508).
        if matches!(last, b'\n' | b'\r') {
            if let Some(stripped) = strip_trailing_escaped_newline(rest) {
                rest = stripped;
                continue;
            }
            return true;
        }
        if matches!(last, b'|' | b';') {
            return true;
        }
        // `&&` or `||`
        if rest.ends_with("&&") || rest.ends_with("||") {
            return true;
        }
        // After `$(` or an opening backtick is still a subshell command
        // position. A closing backtick is even-count on the line (#2508).
        if last == b'(' || (last == b'`' && odd_unescaped_backticks_on_line(rest)) {
            return true;
        }

        // Before generic `-` flags. `-c` / `-Command` are option flags for every
        // program; peeling them first would forget which shell owned the flag.
        // Cmd, PowerShell, and command-string shells stay off
        // `TRANSPARENT_PREFIXES`: `cmd python` and `sh script` are arguments.
        // Only the command flag peels. An unquoted command string is one word.
        // If that word is already in `rest`, the candidate is a positional
        // (`bash -c sudo python`, `zsh -o NO_NOMATCH -c sudo python`,
        // `fish -c -x python`). Do not peel the word, or a later shell, and
        // then the outer `-c`.
        if unquoted_bash_c_hides_candidate(rest) {
            return false;
        }
        if let Some(peeled) = try_peel_windows_command_reparser(rest) {
            // Equal length would spin the lookback.
            debug_assert!(peeled.len() < rest.len());
            rest = peeled;
            continue;
        }
        if let Some(peeled) = try_peel_command_string_c(rest) {
            debug_assert!(peeled.len() < rest.len());
            rest = peeled;
            continue;
        }

        // Peel one transparent prefix token (or env assignment) from the end.
        let Some((prefix_start, token)) = last_shell_token(rest) else {
            return false;
        };
        if is_env_assignment(token) {
            rest = &rest[..prefix_start];
            continue;
        }
        // Duration / niceness after wrappers only: `timeout 30 pip`, or value after
        // an arg-taking / option flag (`nice -n 10`). Bare `5 pip` stays non-command.
        // Also peel stacked durations: `timeout --kill-after 5 30 pip` (kill-after
        // value then command duration).
        if is_duration_or_number(token) {
            let mut left = trim_hws(&rest[..prefix_start]);
            loop {
                let Some((prev_start, prev)) = last_shell_token(left) else {
                    return false;
                };
                if is_duration_or_number(prev) {
                    left = trim_hws(&left[..prev_start]);
                    continue;
                }
                if TRANSPARENT_PREFIXES.contains(&prev)
                    || is_option_flag(prev)
                    || is_arg_taking_flag(prev)
                {
                    rest = &rest[..prefix_start];
                    break;
                }
                return false;
            }
            continue;
        }
        // Option flags after sudo/time/env (`sudo -E pip`, `time -p pip`).
        // Known false positive: `command -v pip` treats `pip` as command position.
        if is_option_flag(token) {
            rest = &rest[..prefix_start];
            continue;
        }
        // End-of-options marker: `dbus-run-session -- pip`, `systemd-run -- pip`.
        if token == "--" {
            rest = &rest[..prefix_start];
            continue;
        }
        if TRANSPARENT_PREFIXES.contains(&token) {
            rest = &rest[..prefix_start];
            continue;
        }
        // Path-taking wrappers themselves: `flock …`, `chroot …`.
        if PATH_TAKING_PREFIXES.contains(&token) {
            rest = &rest[..prefix_start];
            continue;
        }
        // Value for an arg-taking flag: `sudo -u root pip` → peel `root` when
        // the token before it is `-u` / `--user` / `-g` / `--group`.
        let left = trim_hws(&rest[..prefix_start]);
        if let Some((flag_start, flag)) = last_shell_token(left)
            && is_arg_taking_flag(flag)
        {
            rest = &left[..flag_start];
            continue;
        }
        // Lock/jail path after path-taking wrapper (options may sit between):
        // `flock /tmp/l pip`, `flock -n /tmp/l pip`, `chroot /jail pip`.
        if path_taking_wrapper_active(left) {
            rest = &rest[..prefix_start];
            continue;
        }
        // Preceded by a real word → argument position (e.g. `uv pip`, `python -m pip`).
        return false;
    }
}

/// True when `left` ends with a path-taking wrapper (`flock`/`chroot`),
/// optionally with option flags and/or duration-like values between the wrapper
/// and the current token (so the current token is the lock/jail path).
fn path_taking_wrapper_active(left: &str) -> bool {
    let mut r = left.trim_end_matches([' ', '\t']);
    loop {
        if r.is_empty() {
            return false;
        }
        let Some((start, token)) = last_shell_token(r) else {
            return false;
        };
        if PATH_TAKING_PREFIXES.contains(&token) {
            return true;
        }
        // Peel options and numeric args walking left toward the wrapper.
        if is_option_flag(token) || is_duration_or_number(token) {
            r = r[..start].trim_end_matches([' ', '\t']);
            continue;
        }
        return false;
    }
}

/// Collect all non-overlapping command-position matches of `token` (literal).
pub fn find_command_position_matches(content: &str, token: &str) -> Vec<(usize, usize)> {
    if token.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut search_from = 0;
    while let Some(rel) = content[search_from..].find(token) {
        let start = search_from + rel;
        let end = start + token.len();
        if is_command_position(content, start, end) {
            out.push((start, end));
        }
        search_from = start + token.len().max(1);
    }
    out
}

/// Replace all command-position occurrences of `from` with `to`.
/// Returns (new_content, match_count).
pub fn replace_command_position(content: &str, from: &str, to: &str) -> (String, usize) {
    let matches = find_command_position_matches(content, from);
    if matches.is_empty() {
        return (content.to_string(), 0);
    }
    let mut out = String::with_capacity(content.len());
    let mut last = 0;
    for (start, end) in &matches {
        out.push_str(&content[last..*start]);
        out.push_str(to);
        last = *end;
    }
    out.push_str(&content[last..]);
    (out, matches.len())
}

/// Flags that cannot be combined with `command_position` matching.
///
/// Shared by the library API, CLI, and tx paths so conflict messages stay
/// consistent (avoids the prior three-copy drift, including the tx message
/// that had a broken `"nth,              case_insensitive"` spacing).
#[derive(Debug, Clone, Copy, Default)]
pub struct CommandPositionIncompat {
    pub regex: bool,
    pub case_insensitive: bool,
    pub word_boundary: bool,
    pub whole_line: bool,
    pub multiline: bool,
    pub nth: bool,
    pub insert_before: bool,
    pub insert_after: bool,
    pub before_context: bool,
    pub after_context: bool,
    pub fuzzy: bool,
}

impl CommandPositionIncompat {
    /// True when any incompatible flag is set.
    pub fn any(self) -> bool {
        self.regex
            || self.case_insensitive
            || self.word_boundary
            || self.whole_line
            || self.multiline
            || self.nth
            || self.insert_before
            || self.insert_after
            || self.before_context
            || self.after_context
            || self.fuzzy
    }
}

/// Canonical error text when `command_position` is combined with other modes.
pub const COMMAND_POSITION_COMBO_MSG: &str = "command_position cannot be combined with regex, whole_line, multiline, nth, \
     case_insensitive, word_boundary, fuzzy, insert_before/after, or context anchors";

/// Return [`COMMAND_POSITION_COMBO_MSG`] when any incompatible option is set.
///
/// Call only when the caller has already decided `command_position` is true.
pub fn command_position_combo_error(c: CommandPositionIncompat) -> Option<&'static str> {
    if c.any() {
        Some(COMMAND_POSITION_COMBO_MSG)
    } else {
        None
    }
}

fn is_token_char(b: u8) -> bool {
    // Include `,` so CPU lists / resource lists stay one token (`taskset -c 0,1`).
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.' || b == b'/' || b == b','
}

fn is_env_assignment(token: &str) -> bool {
    // KEY=value form used after `env`.
    if let Some((k, _)) = token.split_once('=') {
        !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    } else {
        false
    }
}

/// Shell option flag (`-E`, `-p`, `--preserve-env`, `--user=root`), not a command name.
fn is_option_flag(token: &str) -> bool {
    if token.len() < 2 || !token.starts_with('-') {
        return false;
    }
    // Reject bare `-` / `--` and numeric tokens like `-1` used as args.
    // GNU long options may use `--name=value` (equals-attached value).
    let body = token.trim_start_matches('-');
    let name = body.split_once('=').map(|(n, _)| n).unwrap_or(body);
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && name.chars().any(|c| c.is_ascii_alphabetic())
}

/// Flags whose next token is an argument (`sudo -u root`, `sudo --user root`).
fn is_arg_taking_flag(token: &str) -> bool {
    matches!(
        token,
        // sudo / doas / env (`-u` covers both sudo -u USER and env -u VAR)
        "-u" | "--user"
            | "-g"
            | "--group"
            | "-C"
            | "--close-from"
            | "-p"
            | "--prompt"
            | "--unset" // env --unset VAR
            | "--chdir" // env --chdir DIR (env -C already listed above as -C)
            // nice / ionice niceness
            | "-n"
            | "--adjustment"
            // ionice class
            | "-c"
            | "--class"
            // stdbuf
            | "-o"
            | "--output"
            | "-e"
            | "--error"
            | "-i"
            | "--input"
            // timeout
            | "-s"
            | "--signal"
            | "-k"
            | "--kill-after"
            // nsenter (target PID / root / workdir / uid)
            | "-t"
            | "--target"
            | "--setuid"
            | "--setgid"
            | "--root"
            | "--wd"
            // taskset CPU list (`-c` already covered via ionice)
            | "--cpu-list"
            // prlimit / numactl PID (when not equals-attached)
            | "--pid"
    )
}

/// Bare duration / niceness token: `30`, `5s`, `1.5m` (GNU timeout style).
fn is_duration_or_number(token: &str) -> bool {
    if token.is_empty() {
        return false;
    }
    let bytes = token.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 {
        return false;
    }
    // Optional fractional part.
    if i < bytes.len() && bytes[i] == b'.' {
        let frac_start = i + 1;
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == frac_start {
            return false; // bare trailing dot
        }
    }
    if i == bytes.len() {
        return true; // pure number
    }
    // Optional unit suffix used by timeout(1).
    matches!(&token[i..], "s" | "m" | "h" | "d" | "ms")
}

/// Horizontal whitespace only. Newlines stay so lookback cannot walk
/// into the previous command (#2507).
fn trim_hws(s: &str) -> &str {
    s.trim_end_matches([' ', '\t'])
}

/// Drop a trailing unescaped `\` + newline run. `None` if the newline
/// is a real command separator.
fn strip_trailing_escaped_newline(s: &str) -> Option<&str> {
    let bytes = s.as_bytes();
    let mut i = bytes.len();
    while i > 0 && (bytes[i - 1] == b'\n' || bytes[i - 1] == b'\r') {
        i -= 1;
    }
    if i == bytes.len() || i == 0 || bytes[i - 1] != b'\\' {
        return None;
    }
    let mut bs = 0;
    let mut j = i;
    while j > 0 && bytes[j - 1] == b'\\' {
        bs += 1;
        j -= 1;
    }
    if bs % 2 == 1 { Some(&s[..i - 1]) } else { None }
}

/// Odd unescaped backticks on the current line means we are still inside
/// an opening backtick (command position). Even means the last `` ` ``
/// closed the substitution (#2508).
fn odd_unescaped_backticks_on_line(s: &str) -> bool {
    let line = match s.rfind(['\n', '\r']) {
        Some(i) => &s[i + 1..],
        None => s,
    };
    let bytes = line.as_bytes();
    let mut i = 0;
    let mut n = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i = i.saturating_add(2);
            continue;
        }
        if bytes[i] == b'`' {
            n += 1;
        }
        i += 1;
    }
    n % 2 == 1
}

/// Last shell token in `s` (no leading/trailing horizontal ws). Returns (byte start, token).
fn last_shell_token(s: &str) -> Option<(usize, &str)> {
    let s = trim_hws(s);
    if s.is_empty() {
        return None;
    }
    let bytes = s.as_bytes();
    let end = s.len();
    // Include KEY=val as one token.
    let mut i = end;
    while i > 0 {
        let b = bytes[i - 1];
        if is_token_char(b) || b == b'=' {
            i -= 1;
        } else {
            break;
        }
    }
    if i == end {
        return None;
    }
    Some((i, &s[i..end]))
}

/// Which Windows shells a command flag can introduce. `/c` starts in both
/// sets; the basename or a one-family startup switch narrows it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum WindowsShell {
    Cmd,
    PowerShell,
}

#[derive(Clone, Copy)]
struct FlagOwners {
    cmd: bool,
    powershell: bool,
}

impl FlagOwners {
    fn any(self) -> bool {
        self.cmd || self.powershell
    }

    fn allows(self, shell: WindowsShell) -> bool {
        match shell {
            WindowsShell::Cmd => self.cmd,
            WindowsShell::PowerShell => self.powershell,
        }
    }

    fn narrow_to(&mut self, shell: WindowsShell) {
        match shell {
            WindowsShell::Cmd => self.powershell = false,
            WindowsShell::PowerShell => self.cmd = false,
        }
    }
}

/// Exact command-flag spellings. Not a prefix match. Case-insensitive.
fn flag_owners(token: &str) -> FlagOwners {
    let cmd = token.eq_ignore_ascii_case("/c") || token.eq_ignore_ascii_case("/k");
    let powershell = token.eq_ignore_ascii_case("-c")
        || token.eq_ignore_ascii_case("-command")
        || token.eq_ignore_ascii_case("/c")
        || token.eq_ignore_ascii_case("/command");
    FlagOwners { cmd, powershell }
}

fn basename_shell(token: &str) -> Option<WindowsShell> {
    let base = token.rsplit(['/', '\\']).next().unwrap_or(token);
    if base.eq_ignore_ascii_case("cmd") || base.eq_ignore_ascii_case("cmd.exe") {
        Some(WindowsShell::Cmd)
    } else if base.eq_ignore_ascii_case("powershell")
        || base.eq_ignore_ascii_case("powershell.exe")
        || base.eq_ignore_ascii_case("pwsh")
        || base.eq_ignore_ascii_case("pwsh.exe")
    {
        Some(WindowsShell::PowerShell)
    } else {
        None
    }
}

fn eq_any_ignore_ascii(token: &str, names: &[&str]) -> bool {
    names.iter().any(|name| token.eq_ignore_ascii_case(name))
}

fn is_cmd_novalue_switch(token: &str) -> bool {
    eq_any_ignore_ascii(token, &["/d", "/q", "/a", "/u", "/s", "/x", "/y"])
}

fn is_cmd_value_switch(token: &str) -> bool {
    eq_any_ignore_ascii(token, &["/e", "/f", "/v", "/t"])
}

fn is_cmd_switch(token: &str) -> bool {
    is_cmd_novalue_switch(token) || is_cmd_value_switch(token)
}

/// Body of a single `-` or `/` flag. `--foo` is not a PowerShell boolean.
fn ps_flag_body(token: &str) -> Option<&str> {
    if let Some(body) = token.strip_prefix('-') {
        if body.is_empty() || body.starts_with('-') {
            return None;
        }
        return Some(body);
    }
    let body = token.strip_prefix('/')?;
    if body.is_empty() { None } else { Some(body) }
}

fn ps_body_is(token: &str, names: &[&str]) -> bool {
    let Some(body) = ps_flag_body(token) else {
        return false;
    };
    names.iter().any(|name| body.eq_ignore_ascii_case(name))
}

fn is_powershell_boolean(token: &str) -> bool {
    ps_body_is(
        token,
        &[
            "noprofile",
            "nop",
            "nologo",
            "nol",
            "noninteractive",
            "noni",
            "noexit",
            "noe",
            "sta",
            "mta",
            "login",
        ],
    )
}

fn is_ps_value_switch(token: &str) -> bool {
    ps_body_is(
        token,
        &[
            "executionpolicy",
            "ep",
            "inputformat",
            "outputformat",
            "windowstyle",
            "version",
            "configurationname",
            "psconsolefile",
            "workingdirectory",
        ],
    )
}

fn value_switch_family(token: &str) -> Option<WindowsShell> {
    if is_cmd_value_switch(token) {
        Some(WindowsShell::Cmd)
    } else if is_ps_value_switch(token) {
        Some(WindowsShell::PowerShell)
    } else {
        None
    }
}

fn strip_ascii_suffix(s: &str, byte: u8) -> Option<&str> {
    if s.as_bytes().last() == Some(&byte) {
        Some(&s[..s.len() - 1])
    } else {
        None
    }
}

/// Peel one Windows `shell + command flag` pair from the end of `rest`.
///
/// Returns a strict prefix. Quote characters are classified, not deleted
/// from the caller's output: only the matched command span is rewritten.
fn try_peel_windows_command_reparser(rest: &str) -> Option<&str> {
    let rest = trim_hws(rest);
    if let Some(peeled) = peel_after_flag(rest, None)
        && peeled.len() < rest.len()
    {
        return Some(peeled);
    }
    // One adjacent command-string opener. Do not scan for a matching closer:
    // that would rewrite `python` inside `cmd /c "echo python"`.
    if let Some(stripped) = strip_ascii_suffix(rest, b'"')
        && let Some(peeled) = peel_after_flag(stripped, Some('"'))
        && peeled.len() < rest.len()
    {
        return Some(peeled);
    }
    // Cmd.exe does not treat `'` or `{` as quoting.
    if let Some(stripped) = strip_ascii_suffix(rest, b'\'')
        && let Some(peeled) = peel_after_flag(stripped, Some('\''))
        && peeled.len() < rest.len()
    {
        return Some(peeled);
    }
    if let Some(stripped) = strip_ascii_suffix(rest, b'{')
        && let Some(peeled) = peel_after_flag(stripped, Some('{'))
        && peeled.len() < rest.len()
    {
        return Some(peeled);
    }
    None
}

/// How `-c` binds the command string.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CommandStringBind {
    /// Options first. The command string is the first operand after that
    /// scan. A `c` cluster is `-c` only when every other letter is in
    /// `boolean_shorts` (`-xc` peels, `-bc` does not).
    FirstOperand,
    /// The word after `-c` or `--command` is the command, even if it looks
    /// like a flag. A cluster counts only when `c` is the last letter.
    ImmediateNextWord,
}

struct ShellC {
    names: &'static [&'static str],
    bind: CommandStringBind,
    /// `+letter` is the off-form of the same short. False for fish.
    plus_form: bool,
    /// Short letters, other than `c`, that consume the next word.
    value_letters: &'static [u8],
    /// Long options that consume the next word and are not command strings.
    value_long: &'static [&'static str],
    /// Boolean longs that may sit before `-c`. Anything else stops
    /// (`--rcfile FILE` included).
    boolean_long: &'static [&'static str],
    /// Command flags besides `-c` and a qualifying `c` cluster.
    command_long: &'static [&'static str],
    /// No-value shorts this shell accepts before `-c`. Not inherited.
    boolean_shorts: &'static [u8],
}

/// Bash and the token `sh` only. Other rows must not use this alphabet.
const BASH_BOOLEAN_SHORTS: &[u8] = b"abefhkmnptuvxBCEHPTilrsDc";

const BASH_BOOLEAN_LONG: &[&str] = &[
    "--noprofile",
    "--norc",
    "--login",
    "--posix",
    "--restricted",
    "--verbose",
    "--noediting",
    "--debugger",
    "--help",
    "--version",
    "--dump-po-strings",
    "--dump-strings",
];

const COMMAND_STRING_SHELLS: &[ShellC] = &[
    ShellC {
        names: &["bash"],
        bind: CommandStringBind::FirstOperand,
        plus_form: true,
        value_letters: b"oO",
        value_long: &[],
        boolean_long: BASH_BOOLEAN_LONG,
        command_long: &[],
        boolean_shorts: BASH_BOOLEAN_SHORTS,
    },
    ShellC {
        names: &["sh"],
        bind: CommandStringBind::FirstOperand,
        plus_form: true,
        value_letters: b"oO",
        value_long: &[],
        boolean_long: BASH_BOOLEAN_LONG,
        command_long: &[],
        boolean_shorts: BASH_BOOLEAN_SHORTS,
    },
    ShellC {
        names: &["dash"],
        bind: CommandStringBind::FirstOperand,
        plus_form: true,
        value_letters: b"o",
        value_long: &[],
        boolean_long: &[],
        command_long: &[],
        boolean_shorts: b"aCefnuvxIimVEbp",
    },
    ShellC {
        names: &["ash"],
        bind: CommandStringBind::FirstOperand,
        plus_form: true,
        value_letters: b"o",
        value_long: &[],
        boolean_long: &["--version"],
        command_long: &[],
        boolean_shorts: b"ilCabefmnuvxs",
    },
    ShellC {
        names: &["ksh", "ksh93"],
        bind: CommandStringBind::FirstOperand,
        plus_form: true,
        value_letters: b"o",
        value_long: &[],
        boolean_long: &[],
        command_long: &[],
        boolean_shorts: b"abefhiklmnprstuvxBCDEGH",
    },
    ShellC {
        names: &["rksh", "rksh93"],
        bind: CommandStringBind::FirstOperand,
        plus_form: true,
        value_letters: b"o",
        value_long: &[],
        boolean_long: &[],
        command_long: &[],
        boolean_shorts: b"abefhiklmnpstuvxBCDEGH",
    },
    ShellC {
        names: &["mksh", "lksh"],
        bind: CommandStringBind::FirstOperand,
        plus_form: true,
        value_letters: b"o",
        value_long: &[],
        boolean_long: &[],
        command_long: &[],
        boolean_shorts: b"abCefhiklmnprUuvXx",
    },
    ShellC {
        names: &["oksh", "pdksh"],
        bind: CommandStringBind::FirstOperand,
        plus_form: true,
        value_letters: b"o",
        value_long: &[],
        boolean_long: &[],
        command_long: &[],
        boolean_shorts: b"abCefhkmnpsuvXx",
    },
    ShellC {
        names: &["yash"],
        bind: CommandStringBind::FirstOperand,
        plus_form: true,
        value_letters: b"o",
        value_long: &[],
        boolean_long: &[],
        command_long: &["--cmdline"],
        boolean_shorts: b"abCefmnsuvx",
    },
    ShellC {
        names: &["zsh"],
        bind: CommandStringBind::FirstOperand,
        plus_form: true,
        value_letters: b"o",
        value_long: &[],
        boolean_long: &[],
        command_long: &[],
        boolean_shorts: b"0123456789BCDEFGIilsx",
    },
    ShellC {
        names: &["fish"],
        bind: CommandStringBind::ImmediateNextWord,
        plus_form: false,
        value_letters: b"Cdop",
        value_long: &["--debug", "--debug-output", "--profile", "--init-command"],
        boolean_long: &[
            "--help",
            "--interactive",
            "--login",
            "--no-config",
            "--no-execute",
            "--private",
        ],
        command_long: &["--command"],
        boolean_shorts: b"hilnNP",
    },
];

fn command_string_shell(token: &str) -> Option<&'static ShellC> {
    let base = token.rsplit(['/', '\\']).next().unwrap_or(token);
    let base = base.strip_suffix(".exe").unwrap_or(base);
    COMMAND_STRING_SHELLS
        .iter()
        .find(|row| row.names.contains(&base))
}

fn row_uses_bash_shorts(row: &ShellC) -> bool {
    row.names.contains(&"bash") || row.names.contains(&"sh")
}

/// Peel one command-string shell from the end of `rest`.
///
/// Separate from the Windows walker: `-c` is case-sensitive, and `{` is not a
/// quote. A spaced `"` or `'` is a command-string opener (`bash -c "python"`,
/// `fish -c "python"`). A quote glued to a flag is one shell word. The closer
/// of a quoted option value (`"pipefail"`) still drops.
fn try_peel_command_string_c(rest: &str) -> Option<&str> {
    let rest = trim_hws(rest);
    let mut rest = strip_trailing_shell_quote(rest).unwrap_or(rest);
    rest = trim_hws(rest);
    let toks = tokenize_command_string(rest)?;
    for i in (0..toks.len()).rev() {
        let Some(row) = command_string_shell(toks[i].text) else {
            continue;
        };
        if !row_consumes_through_end(row, &toks[i + 1..]) {
            continue;
        }
        let Some(path_start) = bash_or_sh_path_start(rest, toks[i].start) else {
            continue;
        };
        if path_start >= rest.len() {
            continue;
        }
        return Some(&rest[..path_start]);
    }
    None
}

struct CToken<'a> {
    start: usize,
    text: &'a str,
}

/// Tokens of `rest`, quote wrappers removed. `None` when a quote is glued to
/// a flag (`bash -c"python"`), which is one shell word.
fn tokenize_command_string(rest: &str) -> Option<Vec<CToken<'_>>> {
    let mut toks = Vec::new();
    let mut cur = rest;
    loop {
        cur = trim_hws(cur);
        if cur.is_empty() {
            break;
        }
        if let Some(stripped) = strip_spaced_shell_quote(cur) {
            cur = stripped;
            continue;
        }
        if let Some(stripped) = strip_trailing_shell_quote(cur) {
            cur = stripped;
            continue;
        }
        // `C:\Git\bin\sh` ends the token walk at `\`. The basename is already
        // collected; `bash_or_sh_path_start` owns the prefix.
        let Some((start, text)) = last_c_shell_token(cur) else {
            break;
        };
        if text.is_empty() || start >= cur.len() {
            return None;
        }
        toks.push(CToken { start, text });
        cur = &cur[..start];
    }
    toks.reverse();
    Some(toks)
}

/// `last_shell_token`, plus a leading `+` so `+o` stays one flag.
/// `+` is not a generic token character.
fn last_c_shell_token(s: &str) -> Option<(usize, &str)> {
    let (start, token) = last_shell_token(s)?;
    if start > 0 && s.as_bytes()[start - 1] == b'+' {
        let plus_at = start - 1;
        let boundary = plus_at == 0 || !is_token_char(s.as_bytes()[plus_at - 1]);
        if boundary {
            return Some((plus_at, &s[plus_at..start + token.len()]));
        }
    }
    Some((start, token))
}

fn row_consumes_through_end(row: &ShellC, after: &[CToken<'_>]) -> bool {
    let mut i = 0;
    let mut saw_command = false;
    while i < after.len() {
        let tok = after[i].text;
        if !saw_command {
            if is_command_flag(row, tok) {
                saw_command = true;
                i += 1;
                if row.bind == CommandStringBind::ImmediateNextWord {
                    return i == after.len();
                }
                continue;
            }
            if is_value_flag(row, tok) {
                if i + 1 >= after.len() {
                    return false;
                }
                i += 2;
                continue;
            }
            if is_boolean_flag(row, tok) {
                i += 1;
                continue;
            }
            return false;
        }
        if tok == "--" {
            return i + 1 == after.len();
        }
        if is_value_flag(row, tok) {
            if i + 1 >= after.len() {
                return false;
            }
            i += 2;
            continue;
        }
        // Boolean longs are options only before the command flag.
        // `bash -c --noprofile` does not run the next word.
        if is_boolean_short(row, tok) {
            i += 1;
            continue;
        }
        return false;
    }
    saw_command
}

fn is_command_flag(row: &ShellC, token: &str) -> bool {
    if token == "-c" || row.command_long.contains(&token) {
        return true;
    }
    if row_uses_bash_shorts(row) {
        return is_bash_c_cluster(token);
    }
    is_row_c_cluster(row, token)
}

fn is_row_c_cluster(row: &ShellC, token: &str) -> bool {
    let Some((is_plus, body)) = short_body(token) else {
        return false;
    };
    if is_plus || body.len() < 2 || !body.contains('c') {
        return false;
    }
    if body.bytes().any(|b| row.value_letters.contains(&b)) {
        return false;
    }
    match row.bind {
        CommandStringBind::FirstOperand => body
            .bytes()
            .all(|b| b == b'c' || row.boolean_shorts.contains(&b)),
        CommandStringBind::ImmediateNextWord => {
            body.as_bytes().last() == Some(&b'c')
                && body.as_bytes()[..body.len() - 1]
                    .iter()
                    .all(|b| row.boolean_shorts.contains(b))
        }
    }
}

fn is_boolean_long(row: &ShellC, token: &str) -> bool {
    if row_uses_bash_shorts(row) {
        return is_bash_long_flag_without_value(token);
    }
    row.boolean_long.contains(&token)
}

fn is_boolean_flag(row: &ShellC, token: &str) -> bool {
    is_boolean_long(row, token) || is_boolean_short(row, token)
}

/// No-value short, including a `plus_form` off-flag. Not a boolean long.
fn is_boolean_short(row: &ShellC, token: &str) -> bool {
    let Some((is_plus, body)) = short_body(token) else {
        return false;
    };
    if is_plus && !row.plus_form {
        return false;
    }
    if row_uses_bash_shorts(row) {
        if is_plus {
            return bash_body_is_known_short(body) && !bash_body_takes_value(body);
        }
        return is_bash_short_option(token) && !bash_short_takes_value(token);
    }
    body.bytes().all(|b| row.boolean_shorts.contains(&b))
}

fn is_value_flag(row: &ShellC, token: &str) -> bool {
    if row.value_long.contains(&token) {
        return true;
    }
    let Some((is_plus, body)) = short_body(token) else {
        return false;
    };
    if is_plus && !row.plus_form {
        return false;
    }
    if row_uses_bash_shorts(row) {
        if is_plus {
            return bash_body_is_known_short(body) && bash_body_takes_value(body);
        }
        return is_bash_short_option(token) && bash_short_takes_value(token);
    }
    let has_value = body.bytes().any(|b| row.value_letters.contains(&b));
    has_value
        && body
            .bytes()
            .all(|b| row.value_letters.contains(&b) || row.boolean_shorts.contains(&b))
}

fn short_body(token: &str) -> Option<(bool, &str)> {
    let (is_plus, body) = if let Some(body) = token.strip_prefix('+') {
        (true, body)
    } else {
        let body = token.strip_prefix('-')?;
        (false, body)
    };
    if body.is_empty() || body.starts_with('-') || body.starts_with('+') {
        return None;
    }
    Some((is_plus, body))
}

/// Drop one trailing `"` or `'`.
///
/// Space or tab is a command-string opener (`bash -c "python"`). A quote
/// glued to a flag stays (`-c"`, `-lc"`, `-x"`). Any other glued quote is
/// the closer of a quoted word (`"pipefail"`).
fn strip_trailing_shell_quote(rest: &str) -> Option<&str> {
    let bytes = rest.as_bytes();
    let b = *bytes.last()?;
    if b != b'"' && b != b'\'' {
        return None;
    }
    if bytes.len() < 2 {
        return None;
    }
    let prev = bytes[bytes.len() - 2];
    if prev == b' ' || prev == b'\t' {
        return Some(&rest[..rest.len() - 1]);
    }
    let without = &rest[..rest.len() - 1];
    let (_, token) = last_shell_token(without)?;
    if token.starts_with('-') {
        return None;
    }
    Some(without)
}

/// Drop one trailing `"` or `'` when the byte before it is a space or tab.
fn strip_spaced_shell_quote(rest: &str) -> Option<&str> {
    let bytes = rest.as_bytes();
    let b = *bytes.last()?;
    if b != b'"' && b != b'\'' {
        return None;
    }
    if bytes.len() < 2 {
        return None;
    }
    let prev = bytes[bytes.len() - 2];
    if prev != b' ' && prev != b'\t' {
        return None;
    }
    Some(&rest[..rest.len() - 1])
}

/// `-lc` is `-l` and `-c` in one word. `o` and `O` take the next word,
/// so a cluster that contains them is not this flag.
///
/// Bash and `sh` only. Other rows use [`is_row_c_cluster`].
fn is_bash_c_cluster(token: &str) -> bool {
    let Some(body) = token.strip_prefix('-') else {
        return false;
    };
    if body.len() < 2 || body.starts_with('-') || !body.contains('c') {
        return false;
    }
    if bash_short_takes_value(token) {
        return false;
    }
    is_bash_short_option(token)
}

fn is_bash_long_flag_without_value(token: &str) -> bool {
    BASH_BOOLEAN_LONG.contains(&token)
}

/// Byte index where an unquoted shell path starts (`bash`, `sh`, `cmd.exe`).
///
/// `None` when a `:` glues this token to the previous field (`foo:sh`,
/// `foo:cmd`, `PATH=/usr/bin:/bin/sh`, `PATH=C:\Windows\System32\cmd.exe`).
/// `:` is not a field separator. A single drive-letter prefix
/// (`C:\Git\bin\sh`, `C:\Windows\System32\cmd.exe`) is still part of the path.
fn bash_or_sh_path_start(left: &str, tok_start: usize) -> Option<usize> {
    if tok_start > left.len() {
        return None;
    }
    let bytes = left.as_bytes();
    let mut i = tok_start;
    while i > 0 {
        let b = bytes[i - 1];
        if !b.is_ascii() {
            return None;
        }
        if is_token_char(b) || b == b'\\' || b == b'/' {
            i -= 1;
            continue;
        }
        if b == b':' {
            if !is_drive_letter_colon(bytes, i) {
                return None;
            }
            // `?` is not a path byte. Take `\\?\` / `//?/` with the drive
            // or the walk stops between `?` and the letter.
            if let Some(start) = extended_drive_prefix_start(bytes, i - 2) {
                i = start;
            } else {
                i -= 1;
            }
            continue;
        }
        break;
    }
    Some(i)
}

/// `colon_idx` is the index just after `:`. A drive prefix is one letter,
/// not after `=`, and the next byte is a path separator (`C:\sh`, `C:/sh`,
/// `\\?\C:\sh`, `\\.\C:\sh`, `//?/C:/sh`, `//./C:/sh`).
/// `C:sh`, `PATH=C:\sh`, and `foo:cmd` are not shells.
fn is_drive_letter_colon(bytes: &[u8], colon_idx: usize) -> bool {
    if colon_idx < 2 || colon_idx >= bytes.len() {
        return false;
    }
    let next = bytes[colon_idx];
    if next != b'\\' && next != b'/' {
        return false;
    }
    let letter_idx = colon_idx - 2;
    if !bytes[letter_idx].is_ascii_alphabetic() {
        return false;
    }
    if letter_idx == 0 || extended_drive_prefix_start(bytes, letter_idx).is_some() {
        return true;
    }
    let before = bytes[letter_idx - 1];
    before != b'=' && !is_token_char(before) && before != b'\\' && before != b'/' && before != b':'
}

/// Start of `\\?\`, `\\.\`, `//?/`, or `//./` immediately before a drive letter.
///
/// `None` when that prefix is glued on (`PATH=\\?\C:\`, `foo\\?\C:\`).
fn extended_drive_prefix_start(bytes: &[u8], letter_idx: usize) -> Option<usize> {
    const PREFIXES: [&[u8]; 4] = [br"\\?\", br"\\.\", b"//?/", b"//./"];
    for prefix in PREFIXES {
        let Some(start) = letter_idx.checked_sub(prefix.len()) else {
            continue;
        };
        if bytes.get(start..letter_idx) != Some(prefix) {
            continue;
        }
        if start == 0 || extended_prefix_boundary(bytes[start - 1]) {
            return Some(start);
        }
    }
    None
}

fn extended_prefix_boundary(b: u8) -> bool {
    matches!(
        b,
        b' ' | b'\t' | b'\n' | b'\r' | b'|' | b';' | b'&' | b'(' | b')' | b'`'
    )
}

/// True when an unquoted command string already has its command word in
/// `rest`, so the candidate is only a positional or an option value.
///
/// The shell row is the same table as the peel. Otherwise
/// `zsh -o NO_NOMATCH -c sudo python` would peel `sudo` and rewrite `python`.
fn unquoted_bash_c_hides_candidate(rest: &str) -> bool {
    let frag = current_command_fragment(rest);
    let words: Vec<&str> = frag.split([' ', '\t']).filter(|w| !w.is_empty()).collect();
    let mut i = 0;
    while i + 1 < words.len() {
        if let Some(row) = command_string_word(words[i])
            && let Some(after) = words_after_command_flag(row, &words[i + 1..])
            && unquoted_gap_hides(row, after)
        {
            return true;
        }
        i += 1;
    }
    false
}

/// Suffix of `rest` after the last command separator. The separator itself is
/// not included.
fn current_command_fragment(rest: &str) -> &str {
    let bytes = rest.as_bytes();
    let mut i = bytes.len();
    while i > 0 {
        if matches!(
            bytes[i - 1],
            b'\n' | b'\r' | b'|' | b';' | b'(' | b'`' | b'&'
        ) {
            return &rest[i..];
        }
        i -= 1;
    }
    rest
}

/// Words that follow the command flag, after flags and value pairs before it.
fn words_after_command_flag<'a>(row: &ShellC, words: &'a [&'a str]) -> Option<&'a [&'a str]> {
    let mut i = 0;
    while i < words.len() {
        let word = words[i];
        if is_command_flag(row, word) {
            return Some(&words[i + 1..]);
        }
        if is_value_flag(row, word) {
            if i + 1 >= words.len() {
                return None;
            }
            i += 2;
            continue;
        }
        if is_boolean_flag(row, word) {
            i += 1;
            continue;
        }
        return None;
    }
    None
}

/// `after` is the words that follow the command flag.
///
/// For [`CommandStringBind::FirstOperand`], boolean shorts and value pairs
/// are still shell options. Boolean longs are not. The first other word is
/// the script. For [`CommandStringBind::ImmediateNextWord`], an unquoted
/// first word is the whole script (`fish -c sudo python`, `fish -c -x python`).
/// A word that contains a quote is inside the command string, so the peel
/// can enter it (`fish -c "sudo python"`).
fn unquoted_gap_hides(row: &ShellC, after: &[&str]) -> bool {
    if row.bind == CommandStringBind::ImmediateNextWord {
        let Some(word) = after.first() else {
            return false;
        };
        if !word_has_shell_quote(word) {
            return true;
        }
        if let Some(inner) = command_string_word(word) {
            return quoted_shell_hides(inner, &after[1..]);
        }
        return false;
    }
    let mut i = 0;
    while i < after.len() {
        let word = after[i];
        // `"sh` is still `sh`. A quoted non-shell (`"sudo`) is the script.
        if let Some(inner) = command_string_word(word) {
            // A leading quote means this shell is inside the script. An
            // unquoted shell word is the whole command string, so later words
            // are positionals (`bash -c sh -c python`).
            if word_has_shell_quote(word) {
                return quoted_shell_hides(inner, &after[i + 1..]);
            }
            return true;
        }
        if word_has_shell_quote(word) {
            return false;
        }
        if word == "--" {
            // `--` ends options. The next word is the command string.
            return i + 1 < after.len() && !word_has_shell_quote(after[i + 1]);
        }
        if is_value_flag(row, word) {
            if i + 1 >= after.len() {
                return true;
            }
            if word_has_shell_quote(after[i + 1]) {
                return false;
            }
            i += 2;
            continue;
        }
        if is_boolean_short(row, word) {
            i += 1;
            continue;
        }
        return true;
    }
    false
}

/// Quoted shell word inside a command string. Skip that row's flags and
/// value pairs, then hide from the words after its command flag.
///
/// No command flag means the shell word is the script (`bash -c "sh python"`).
fn quoted_shell_hides(inner: &ShellC, after_shell: &[&str]) -> bool {
    match words_after_command_flag(inner, after_shell) {
        Some(after_flag) => unquoted_gap_hides(inner, after_flag),
        None => true,
    }
}

fn word_has_shell_quote(word: &str) -> bool {
    word.as_bytes().contains(&b'"') || word.as_bytes().contains(&b'\'')
}

/// Invocation cluster bash and `sh` accept (`-x`, `-xe`, `-c`). Not `--` and
/// not `-z`. Other command-string rows must not call this.
///
/// `c` stays in the set because `bash -c -c` / `bash -c -xc` still run the
/// following word. `o` and `O` take that word as an option value instead.
fn is_bash_short_option(token: &str) -> bool {
    let Some(body) = token.strip_prefix('-') else {
        return false;
    };
    bash_body_is_known_short(body)
}

fn bash_body_is_known_short(body: &str) -> bool {
    !body.is_empty()
        && !body.starts_with('-')
        && body
            .bytes()
            .all(|b| BASH_BOOLEAN_SHORTS.contains(&b) || b == b'o' || b == b'O')
}

/// `-o`, `-O`, and a cluster with `o` or `O` anywhere (`-ox`, `-Ox`) take
/// the next word. The value letter does not have to be last.
fn bash_short_takes_value(token: &str) -> bool {
    let Some(body) = token.strip_prefix('-') else {
        return false;
    };
    !body.starts_with('-') && bash_body_takes_value(body)
}

fn bash_body_takes_value(body: &str) -> bool {
    body.bytes().any(|b| b == b'o' || b == b'O')
}

/// Shell basename, after one leading quote so `"sh` still matches `sh`.
fn command_string_word(word: &str) -> Option<&'static ShellC> {
    let word = word
        .strip_prefix('"')
        .or_else(|| word.strip_prefix('\''))
        .unwrap_or(word);
    let word = word
        .strip_suffix('"')
        .or_else(|| word.strip_suffix('\''))
        .unwrap_or(word);
    command_string_shell(word)
}

fn peel_after_flag(rest: &str, opener: Option<char>) -> Option<&str> {
    let (flag_start, flag) = last_shell_token(rest)?;
    let mut possible = flag_owners(flag);
    if !possible.any() {
        return None;
    }
    if matches!(opener, Some('\'' | '{')) {
        possible.cmd = false;
        if !possible.any() {
            return None;
        }
    }
    // `left` always starts at byte 0 of `rest` (end-trim and prefix slices only).
    let mut left = &rest[..flag_start];
    loop {
        left = trim_hws(left);
        if left.is_empty() {
            return None;
        }
        debug_assert!(std::ptr::eq(rest.as_ptr(), left.as_ptr()));
        let last = *left.as_bytes().last()?;
        if last == b'"' || last == b'\'' {
            return quoted_program_prefix(rest, left, possible);
        }
        let (tok_start, token) = last_shell_token(left)?;
        if let Some(shell) = basename_shell(token)
            && possible.allows(shell)
        {
            let path_start = unquoted_path_start(left, tok_start)?;
            if path_start >= rest.len() {
                return None;
            }
            return Some(&rest[..path_start]);
        }
        if is_cmd_novalue_switch(token) && possible.cmd {
            if !is_powershell_boolean(token) {
                possible.powershell = false;
            }
            if !possible.any() {
                return None;
            }
            left = &left[..tok_start];
            continue;
        }
        if (token == "--" || is_powershell_boolean(token)) && possible.powershell {
            if !is_cmd_switch(token) {
                possible.cmd = false;
            }
            if !possible.any() {
                return None;
            }
            left = &left[..tok_start];
            continue;
        }
        if let Some(next) = peel_value_switch(left, tok_start, &mut possible) {
            left = next;
            continue;
        }
        return None;
    }
}

/// Drop the closer that sits after a quoted exe, then scan back to its opener.
///
/// The closer is the last byte of `left` (`pwsh.exe"`), not the byte before
/// the basename. `Program Files` is one argv word only inside that pair.
/// The basename is that whole word split on `\` and `/` only, so
/// `"note pwsh.exe"` is not `pwsh.exe`.
fn quoted_program_prefix<'a>(
    rest: &'a str,
    left: &'a str,
    possible: FlagOwners,
) -> Option<&'a str> {
    let closer = *left.as_bytes().last()?;
    if left.len() < 2 {
        return None;
    }
    let inner = &left[..left.len() - 1];
    // Start at the last token so a trailing non-token still fails closed.
    // The exe check uses the quoted word, not this token: a space inside
    // the quotes is part of one argv word.
    let (tok_start, _) = last_shell_token(inner)?;
    if tok_start == 0 {
        return None;
    }
    let bytes = inner.as_bytes();
    let mut i = tok_start;
    while i > 0 {
        let b = bytes[i - 1];
        if b == closer {
            let word = &inner[i..];
            let shell = basename_shell(word)?;
            if !possible.allows(shell) {
                return None;
            }
            return Some(&rest[..i - 1]);
        }
        if matches!(b, b'\n' | b'\r' | b'|' | b';' | b'&') || !b.is_ascii() {
            return None;
        }
        if b == b' ' || b == b'\t' || b == b'\\' || b == b'/' || b == b':' || is_token_char(b) {
            i -= 1;
            continue;
        }
        return None;
    }
    None
}

/// Byte index where an unquoted exe path starts.
///
/// `\` is not a token character, so `C:\Windows\System32\cmd.exe` tokenizes
/// as `cmd.exe`. Only a drive-letter colon is part of that path. Any other
/// `:` glues the name (`foo:cmd`) and is not a shell.
fn unquoted_path_start(left: &str, tok_start: usize) -> Option<usize> {
    bash_or_sh_path_start(left, tok_start)
}

/// Skip one value word and the switch that owns it. One trailing `:` only.
fn peel_value_switch<'a>(
    left: &'a str,
    tok_start: usize,
    possible: &mut FlagOwners,
) -> Option<&'a str> {
    let before = trim_hws(&left[..tok_start]);
    if let Some((switch_start, switch)) = last_shell_token(before) {
        return accept_value_switch(left, switch_start, switch, possible);
    }
    let bytes = before.as_bytes();
    if bytes.last() != Some(&b':') {
        return None;
    }
    let without = &before[..before.len() - 1];
    let (switch_start, switch) = last_shell_token(without)?;
    accept_value_switch(left, switch_start, switch, possible)
}

fn accept_value_switch<'a>(
    left: &'a str,
    switch_start: usize,
    switch: &str,
    possible: &mut FlagOwners,
) -> Option<&'a str> {
    let family = value_switch_family(switch)?;
    if !possible.allows(family) {
        return None;
    }
    possible.narrow_to(family);
    if switch_start >= left.len() {
        return None;
    }
    Some(&left[..switch_start])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pip_install_is_command() {
        let c = "pip install x\n";
        assert!(is_command_position(c, 0, 3));
        let (out, n) = replace_command_position(c, "pip", "uv");
        assert_eq!(n, 1);
        assert_eq!(out, "uv install x\n");
    }

    #[test]
    fn mid_codepoint_range_is_not_command_position() {
        // fuzz_shell_token: ("BҸ+B\u{2}B~BB", 2, 3) — start is inside 'Ҹ'.
        let c = "BҸ+B\u{2}B~BB";
        assert!(!c.is_char_boundary(2));
        assert!(!is_command_position(c, 2, 3));
        assert!(!is_command_position(c, 1, 2));
    }

    #[test]
    fn pipenv_not_command_for_pip() {
        let c = "pipenv install\n";
        assert!(find_command_position_matches(c, "pip").is_empty());
        let (_, n) = replace_command_position(c, "pip", "uv");
        assert_eq!(n, 0);
    }

    #[test]
    fn uv_pip_argument_not_command() {
        let c = "uv pip install\n";
        assert!(find_command_position_matches(c, "pip").is_empty());
    }

    #[test]
    fn previous_line_wrapper_does_not_flip_argument() {
        // #2507: lookback must not trim the newline and treat `flock` as
        // wrapping `uv pip` on the next line.
        let c = "apt-get install -y flock\nuv pip install x\n";
        assert!(find_command_position_matches(c, "pip").is_empty());
        let (out, n) = replace_command_position(c, "pip", "uv");
        assert_eq!(n, 0);
        assert_eq!(out, c);
    }

    #[test]
    fn backslash_newline_continuation_is_not_command_separator() {
        // #2508: `python -m \` + newline + `pip` is still argument position.
        let c = "python -m \\\n  pip install x\n";
        assert!(find_command_position_matches(c, "pip").is_empty());
        let (_, n) = replace_command_position(c, "pip", "uv");
        assert_eq!(n, 0);
    }

    #[test]
    fn closing_backtick_is_not_command_opener() {
        // #2508: `echo `hostname` pip` must not treat `pip` as command position.
        let c = "echo `hostname` pip install\n";
        assert!(find_command_position_matches(c, "pip").is_empty());
        let (_, n) = replace_command_position(c, "pip", "uv");
        assert_eq!(n, 0);
    }

    #[test]
    fn python_m_pip_not_command() {
        let c = "python -m pip install\n";
        assert!(find_command_position_matches(c, "pip").is_empty());
    }

    #[test]
    fn sudo_and_env_allow_command() {
        assert_eq!(
            replace_command_position("sudo pip install\n", "pip", "uv").0,
            "sudo uv install\n"
        );
        assert_eq!(
            replace_command_position("env FOO=1 pip install\n", "pip", "uv").0,
            "env FOO=1 uv install\n"
        );
    }

    #[test]
    fn sudo_and_time_option_flags_allow_command() {
        assert_eq!(
            replace_command_position("sudo -E pip install\n", "pip", "uv").0,
            "sudo -E uv install\n"
        );
        assert_eq!(
            replace_command_position("time -p pip install\n", "pip", "uv").0,
            "time -p uv install\n"
        );
    }

    #[test]
    fn sudo_user_flag_allows_command() {
        assert_eq!(
            replace_command_position("sudo -u root pip install\n", "pip", "uv").0,
            "sudo -u root uv install\n"
        );
        assert_eq!(
            replace_command_position("sudo --user alice pip install\n", "pip", "uv").0,
            "sudo --user alice uv install\n"
        );
        // Combined: user flag value then no-arg flags.
        assert_eq!(
            replace_command_position("sudo -u root -E pip install\n", "pip", "uv").0,
            "sudo -u root -E uv install\n"
        );
        assert_eq!(
            replace_command_position("sudo -g wheel pip install\n", "pip", "uv").0,
            "sudo -g wheel uv install\n"
        );
        // Still do not rewrite argument-position pip.
        assert_eq!(
            replace_command_position("echo -u pip\n", "pip", "uv").1,
            0,
            "echo -u pip is not command-position for pip"
        );
    }

    #[test]
    fn nice_timeout_stdbuf_wrappers_allow_command() {
        assert_eq!(
            replace_command_position("nice -n 10 pip install\n", "pip", "uv").0,
            "nice -n 10 uv install\n"
        );
        // Attached form is already an option flag.
        assert_eq!(
            replace_command_position("nice -n10 pip install\n", "pip", "uv").0,
            "nice -n10 uv install\n"
        );
        assert_eq!(
            replace_command_position("timeout 30 pip install\n", "pip", "uv").0,
            "timeout 30 uv install\n"
        );
        assert_eq!(
            replace_command_position("timeout 5s pip install\n", "pip", "uv").0,
            "timeout 5s uv install\n"
        );
        assert_eq!(
            replace_command_position("stdbuf -oL pip install\n", "pip", "uv").0,
            "stdbuf -oL uv install\n"
        );
        assert_eq!(
            replace_command_position("ionice -c 3 pip install\n", "pip", "uv").0,
            "ionice -c 3 uv install\n"
        );
        assert_eq!(
            replace_command_position("ionice -c3 pip install\n", "pip", "uv").0,
            "ionice -c3 uv install\n"
        );
        // Non-wrapper still does not rewrite argument-position tokens after numbers.
        assert_eq!(
            replace_command_position("echo 30 pip\n", "pip", "uv").1,
            0,
            "echo 30 pip is not command-position for pip"
        );
        assert_eq!(
            replace_command_position("5 pip install\n", "pip", "uv").1,
            0,
            "bare number is not a transparent wrapper"
        );
    }

    #[test]
    fn separators_allow_command() {
        for sep in ["&&", "|", ";"] {
            let c = format!("cmd1 {sep} pip install\n");
            let (out, n) = replace_command_position(&c, "pip", "uv");
            assert_eq!(n, 1, "sep={sep}");
            assert!(out.contains("uv install"), "sep={sep}: {out}");
        }
    }

    #[test]
    fn hyphenated_token() {
        let c = "my-tool run\n";
        let (out, n) = replace_command_position(c, "my-tool", "other");
        assert_eq!(n, 1);
        assert_eq!(out, "other run\n");
    }

    #[test]
    fn empty_token_is_noop() {
        let (out, n) = replace_command_position("pip install\n", "", "x");
        assert_eq!(n, 0);
        assert_eq!(out, "pip install\n");
    }

    #[test]
    fn multiple_command_positions_on_line() {
        // Second command after semicolon is rewritten; first too.
        let (out, n) = replace_command_position("pip install; pip list\n", "pip", "uv");
        assert_eq!(n, 2);
        assert_eq!(out, "uv install; uv list\n");
    }

    #[test]
    fn quoted_path_not_command_when_after_word() {
        // `echo pip` should not rewrite pip as command.
        let (_, n) = replace_command_position("echo pip\n", "pip", "uv");
        assert_eq!(n, 0);
    }

    #[test]
    fn multiline_wrapper_after_prior_line() {
        // Newlines must remain separators; do not peel into the previous line.
        let content = "echo hello\ntimeout 30 pip install\nnice -n 10 pip list\n";
        let (out, n) = replace_command_position(content, "pip", "uv");
        assert_eq!(n, 2, "out={out}");
        assert_eq!(
            out,
            "echo hello\ntimeout 30 uv install\nnice -n 10 uv list\n"
        );
    }
    #[test]
    fn crlf_multiline_wrapper() {
        let content = "echo hello\r\ntimeout 30 pip install\r\n";
        let (out, n) = replace_command_position(content, "pip", "uv");
        assert_eq!(n, 1, "out={out:?}");
        assert!(out.contains("uv install"), "{out:?}");
    }

    #[test]
    fn setsid_allows_command() {
        assert_eq!(
            replace_command_position("setsid pip install\n", "pip", "uv").0,
            "setsid uv install\n"
        );
        assert_eq!(
            replace_command_position("setsid -f pip install\n", "pip", "uv").0,
            "setsid -f uv install\n"
        );
        // Argument-position after a real command stays untouched.
        assert_eq!(
            replace_command_position("echo setsid pip\n", "pip", "uv").1,
            0
        );
    }

    #[test]
    fn isolation_wrappers_allow_command() {
        // unshare boolean flags then command.
        assert_eq!(
            replace_command_position(
                "unshare -n pip install
",
                "pip",
                "uv"
            )
            .0,
            "unshare -n uv install
"
        );
        assert_eq!(
            replace_command_position(
                "unshare -m -u pip install
",
                "pip",
                "uv"
            )
            .0,
            "unshare -m -u uv install
"
        );
        // nsenter target PID + boolean namespaces.
        assert_eq!(
            replace_command_position(
                "nsenter -t 1 -m pip install
",
                "pip",
                "uv"
            )
            .0,
            "nsenter -t 1 -m uv install
"
        );
        assert_eq!(
            replace_command_position(
                "nsenter --target=1 -n pip install
",
                "pip",
                "uv"
            )
            .0,
            "nsenter --target=1 -n uv install
"
        );
        // taskset CPU affinity.
        assert_eq!(
            replace_command_position(
                "taskset -c 0 pip install
",
                "pip",
                "uv"
            )
            .0,
            "taskset -c 0 uv install
"
        );
        assert_eq!(
            replace_command_position(
                "taskset --cpu-list 0,1 pip install
",
                "pip",
                "uv"
            )
            .0,
            "taskset --cpu-list 0,1 uv install
"
        );
        // prlimit / numactl equals-attached resource limits.
        assert_eq!(
            replace_command_position(
                "prlimit --as=1000000 pip install
",
                "pip",
                "uv"
            )
            .0,
            "prlimit --as=1000000 uv install
"
        );
        assert_eq!(
            replace_command_position(
                "numactl --cpunodebind=0 pip install
",
                "pip",
                "uv"
            )
            .0,
            "numactl --cpunodebind=0 uv install
"
        );
        // Priority / privilege wrappers.
        assert_eq!(
            replace_command_position(
                "chrt -f 10 pip install
",
                "pip",
                "uv"
            )
            .0,
            "chrt -f 10 uv install
"
        );
        assert_eq!(
            replace_command_position(
                "setpriv --reuid=1000 --regid=1000 --clear-groups pip install
",
                "pip",
                "uv"
            )
            .0,
            "setpriv --reuid=1000 --regid=1000 --clear-groups uv install
"
        );
        // Argument-position stays non-command.
        assert_eq!(
            replace_command_position(
                "echo unshare -n pip
",
                "pip",
                "uv"
            )
            .1,
            0
        );
    }

    #[test]
    fn systemd_firejail_dbus_chronic_allow_command() {
        assert_eq!(
            replace_command_position(
                "systemd-run --scope pip install
",
                "pip",
                "uv"
            )
            .0,
            "systemd-run --scope uv install
"
        );
        assert_eq!(
            replace_command_position(
                "systemd-run -p MemoryMax=1G --wait --collect pip install
",
                "pip",
                "uv"
            )
            .0,
            "systemd-run -p MemoryMax=1G --wait --collect uv install
"
        );
        assert_eq!(
            replace_command_position(
                "firejail --net=none pip install
",
                "pip",
                "uv"
            )
            .0,
            "firejail --net=none uv install
"
        );
        assert_eq!(
            replace_command_position(
                "dbus-run-session -- pip install
",
                "pip",
                "uv"
            )
            .0,
            "dbus-run-session -- uv install
"
        );
        assert_eq!(
            replace_command_position(
                "chronic pip install
",
                "pip",
                "uv"
            )
            .0,
            "chronic uv install
"
        );
        assert_eq!(
            replace_command_position(
                "echo firejail --net=none pip
",
                "pip",
                "uv"
            )
            .1,
            0
        );
    }

    #[test]
    fn flock_and_chroot_path_taking_allow_command() {
        assert_eq!(
            replace_command_position("flock /tmp/l pip install\n", "pip", "uv").0,
            "flock /tmp/l uv install\n"
        );
        assert_eq!(
            replace_command_position("flock -n /var/lock/x pip install\n", "pip", "uv").0,
            "flock -n /var/lock/x uv install\n"
        );
        assert_eq!(
            replace_command_position("chroot /jail pip install\n", "pip", "uv").0,
            "chroot /jail uv install\n"
        );
        // Argument form stays non-command.
        assert_eq!(
            replace_command_position("echo flock /tmp/l pip\n", "pip", "uv").1,
            0
        );
    }

    #[test]
    fn timeout_kill_after_stacked_duration() {
        assert_eq!(
            replace_command_position("timeout --kill-after 5 30 pip install\n", "pip", "uv").0,
            "timeout --kill-after 5 30 uv install\n"
        );
        assert_eq!(
            replace_command_position("timeout --kill-after=5 30 pip install\n", "pip", "uv").0,
            "timeout --kill-after=5 30 uv install\n"
        );
        // Bare stacked numbers without a wrapper stay non-command.
        assert_eq!(
            replace_command_position("5 30 pip install\n", "pip", "uv").1,
            0
        );
    }

    #[test]
    fn env_chdir_space_form_allows_command() {
        assert_eq!(
            replace_command_position("env --chdir /tmp pip install\n", "pip", "uv").0,
            "env --chdir /tmp uv install\n"
        );
        assert_eq!(
            replace_command_position("env --chdir=/var/tmp pip install\n", "pip", "uv").0,
            "env --chdir=/var/tmp uv install\n"
        );
    }

    #[test]
    fn env_unset_space_form_allows_command() {
        assert_eq!(
            replace_command_position("env --unset PATH pip install\n", "pip", "uv").0,
            "env --unset PATH uv install\n"
        );
        assert_eq!(
            replace_command_position("env -u PATH pip install\n", "pip", "uv").0,
            "env -u PATH uv install\n"
        );
    }

    #[test]
    fn gnu_long_option_equals_value_peels() {
        assert_eq!(
            replace_command_position("nice --adjustment=10 pip list\n", "pip", "uv").0,
            "nice --adjustment=10 uv list\n"
        );
        assert_eq!(
            replace_command_position("timeout --signal=TERM 30 pip install\n", "pip", "uv").0,
            "timeout --signal=TERM 30 uv install\n"
        );
        assert_eq!(
            replace_command_position("sudo --user=root pip install\n", "pip", "uv").0,
            "sudo --user=root uv install\n"
        );
    }

    #[test]
    fn sudo_u_username_false_positive_when_token_is_user() {
        // Documented known false positive: -u peels the next token as username.
        // When the token equals the search string, it is rewritten as if command.
        let (out, n) = replace_command_position("sudo -u pip install\n", "pip", "uv");
        assert_eq!(n, 1);
        assert_eq!(out, "sudo -u uv install\n");
        // Real username before command: only the invocable token rewrites.
        assert_eq!(
            replace_command_position("sudo -u deploy pip install\n", "pip", "uv").0,
            "sudo -u deploy uv install\n"
        );
    }

    #[test]
    fn compound_wrappers_chain() {
        // Nested isolation wrappers agents use in CI scripts.
        assert_eq!(
            replace_command_position("sudo busybox wget http://x\n", "wget", "curl").0,
            "sudo busybox curl http://x\n"
        );
        assert_eq!(
            replace_command_position("runuser -u app setsid pip install\n", "pip", "uv").0,
            "runuser -u app setsid uv install\n"
        );
        assert_eq!(
            replace_command_position("flock -n /tmp/l busybox sh -c true\n", "sh", "ash").0,
            "flock -n /tmp/l busybox ash -c true\n"
        );
    }

    #[test]
    fn busybox_allows_applet_command() {
        assert_eq!(
            replace_command_position("busybox wget http://x\n", "wget", "curl").0,
            "busybox curl http://x\n"
        );
        assert_eq!(
            replace_command_position("busybox sh -c true\n", "sh", "ash").0,
            "busybox ash -c true\n"
        );
        assert_eq!(
            replace_command_position("echo busybox wget\n", "wget", "curl").1,
            0
        );
    }

    #[test]
    fn runuser_allows_command() {
        assert_eq!(
            replace_command_position("runuser -u app pip install\n", "pip", "uv").0,
            "runuser -u app uv install\n"
        );
        assert_eq!(
            replace_command_position("runuser --user app pip install\n", "pip", "uv").0,
            "runuser --user app uv install\n"
        );
        assert_eq!(
            replace_command_position("echo runuser pip\n", "pip", "uv").1,
            0
        );
    }

    #[test]
    fn run0_allows_command() {
        assert_eq!(
            replace_command_position("run0 pip install\n", "pip", "uv").0,
            "run0 uv install\n"
        );
        assert_eq!(
            replace_command_position("run0 -u root pip install\n", "pip", "uv").0,
            "run0 -u root uv install\n"
        );
        assert_eq!(
            replace_command_position("echo run0 pip\n", "pip", "uv").1,
            0
        );
    }

    #[test]
    fn container_entrypoint_wrappers_allow_command() {
        assert_eq!(
            replace_command_position("gosu app pip install\n", "pip", "uv").0,
            "gosu app uv install\n"
        );
        assert_eq!(
            replace_command_position("su-exec nobody pip install\n", "pip", "uv").0,
            "su-exec nobody uv install\n"
        );
        assert_eq!(
            replace_command_position("tini -- pip install\n", "pip", "uv").0,
            "tini -- uv install\n"
        );
        assert_eq!(
            replace_command_position("tini -g -- pip install\n", "pip", "uv").0,
            "tini -g -- uv install\n"
        );
        assert_eq!(
            replace_command_position("dumb-init -- pip install\n", "pip", "uv").0,
            "dumb-init -- uv install\n"
        );
        assert_eq!(
            replace_command_position("eatmydata apt-get install -y foo\n", "apt-get", "apt").0,
            "eatmydata apt install -y foo\n"
        );
        assert_eq!(
            replace_command_position("s6-setuidgid app pip install\n", "pip", "uv").0,
            "s6-setuidgid app uv install\n"
        );
        assert_eq!(
            replace_command_position("setuidgid app pip install\n", "pip", "uv").0,
            "setuidgid app uv install\n"
        );
        assert_eq!(
            replace_command_position("echo gosu pip\n", "pip", "uv").1,
            0
        );
    }

    #[test]
    fn runit_daemontools_wrappers_allow_command() {
        // runit process supervisor: flags then invocable command.
        assert_eq!(
            replace_command_position("chpst -u app pip install\n", "pip", "uv").0,
            "chpst -u app uv install\n"
        );
        // daemontools resource limits: flag + number then command.
        assert_eq!(
            replace_command_position("softlimit -m 1000000 pip install\n", "pip", "uv").0,
            "softlimit -m 1000000 uv install\n"
        );
        // envdir / s6-envdir: path then command.
        assert_eq!(
            replace_command_position("envdir /env pip install\n", "pip", "uv").0,
            "envdir /env uv install\n"
        );
        assert_eq!(
            replace_command_position("s6-envdir /env pip install\n", "pip", "uv").0,
            "s6-envdir /env uv install\n"
        );
        // setlock like flock: path then command.
        assert_eq!(
            replace_command_position("setlock /tmp/l pip install\n", "pip", "uv").0,
            "setlock /tmp/l uv install\n"
        );
        // s6-overlay / s6 resource limit + envuidgid.
        assert_eq!(
            replace_command_position("with-contenv pip install\n", "pip", "uv").0,
            "with-contenv uv install\n"
        );
        assert_eq!(
            replace_command_position("s6-softlimit -m 1000 pip install\n", "pip", "uv").0,
            "s6-softlimit -m 1000 uv install\n"
        );
        assert_eq!(
            replace_command_position("s6-envuidgid app pip install\n", "pip", "uv").0,
            "s6-envuidgid app uv install\n"
        );
        assert_eq!(
            replace_command_position("envuidgid app pip install\n", "pip", "uv").0,
            "envuidgid app uv install\n"
        );
        assert_eq!(
            replace_command_position("s6-sudo -u app pip install\n", "pip", "uv").0,
            "s6-sudo -u app uv install\n"
        );
        assert_eq!(
            replace_command_position("s6-applyuidgid -u 1000 -g 1000 pip install\n", "pip", "uv").0,
            "s6-applyuidgid -u 1000 -g 1000 uv install\n"
        );
        // Still argument-position when after a real word.
        assert_eq!(
            replace_command_position("echo chpst pip\n", "pip", "uv").1,
            0
        );
    }

    #[test]
    fn xargs_watch_strace_allow_command() {
        assert_eq!(
            replace_command_position("xargs pip install\n", "pip", "uv").0,
            "xargs uv install\n"
        );
        assert_eq!(
            replace_command_position("xargs -n1 pip install\n", "pip", "uv").0,
            "xargs -n1 uv install\n"
        );
        assert_eq!(
            replace_command_position("watch pip list\n", "pip", "uv").0,
            "watch uv list\n"
        );
        assert_eq!(
            replace_command_position("strace -f pip install\n", "pip", "uv").0,
            "strace -f uv install\n"
        );
        // Argument-position still safe.
        assert_eq!(
            replace_command_position("echo xargs pip\n", "pip", "uv").1,
            0
        );
    }

    #[test]
    fn command_position_is_case_sensitive_literal() {
        let (_, n) = replace_command_position("PIP install\n", "pip", "uv");
        assert_eq!(n, 0, "literal match only");
    }
    #[test]
    fn eval_source_allow_command() {
        assert_eq!(
            replace_command_position("eval pip install\n", "pip", "uv").0,
            "eval uv install\n"
        );
        assert_eq!(
            replace_command_position("source pip\n", "pip", "uv").0,
            "source uv\n"
        );
        // Bare `.` is a transparent source alias in shells.
        assert_eq!(
            replace_command_position(". pip install\n", "pip", "uv").0,
            ". uv install\n"
        );
        // Do not rewrite argument-position after a real command named eval as arg.
        assert_eq!(
            replace_command_position("echo eval pip\n", "pip", "uv").1,
            0
        );
    }

    fn rewrite_python(input: &str) -> (String, usize) {
        replace_command_position(input, "python", "python3")
    }

    #[test]
    fn windows_command_reparser_rewrites_inner_command() {
        let cases = [
            ("cmd /c python script.py\n", "cmd /c python3 script.py\n"),
            ("cmd.exe /c python\n", "cmd.exe /c python3\n"),
            ("CMD /C python\n", "CMD /C python3\n"),
            ("CmD.eXe /k python\n", "CmD.eXe /k python3\n"),
            (
                "cmd /c \"python script.py\"\n",
                "cmd /c \"python3 script.py\"\n",
            ),
            ("cmd /c\"python\"\n", "cmd /c\"python3\"\n"),
            ("cmd /d /c python\n", "cmd /d /c python3\n"),
            (
                "cmd /s /c \"python script.py\"\n",
                "cmd /s /c \"python3 script.py\"\n",
            ),
            ("cmd /e:on /c python\n", "cmd /e:on /c python3\n"),
            (
                "powershell -ExecutionPolicy:Bypass -c python\n",
                "powershell -ExecutionPolicy:Bypass -c python3\n",
            ),
            (
                "pwsh -NoProfile /c python\n",
                "pwsh -NoProfile /c python3\n",
            ),
            (
                "powershell.exe -NoProfile /Command python\n",
                "powershell.exe -NoProfile /Command python3\n",
            ),
            (
                "powershell /NoProfile /c python\n",
                "powershell /NoProfile /c python3\n",
            ),
            ("cmd /q /a /c python\n", "cmd /q /a /c python3\n"),
            (
                "C:\\Windows\\System32\\cmd.exe /c python\n",
                "C:\\Windows\\System32\\cmd.exe /c python3\n",
            ),
            (
                "\\\\?\\C:\\Windows\\System32\\cmd.exe /c python\n",
                "\\\\?\\C:\\Windows\\System32\\cmd.exe /c python3\n",
            ),
            (
                "\\\\.\\C:\\Windows\\System32\\cmd.exe /c python\n",
                "\\\\.\\C:\\Windows\\System32\\cmd.exe /c python3\n",
            ),
            (
                "//?/C:/Windows/System32/cmd.exe /c python\n",
                "//?/C:/Windows/System32/cmd.exe /c python3\n",
            ),
            (
                "//./C:/Windows/System32/cmd.exe /c python\n",
                "//./C:/Windows/System32/cmd.exe /c python3\n",
            ),
            (
                "C:/Windows/System32/cmd.exe /c python\n",
                "C:/Windows/System32/cmd.exe /c python3\n",
            ),
            (
                "\"C:\\Program Files\\PowerShell\\7\\pwsh.exe\" -Command python\n",
                "\"C:\\Program Files\\PowerShell\\7\\pwsh.exe\" -Command python3\n",
            ),
            (
                "powershell -Command python script.py\n",
                "powershell -Command python3 script.py\n",
            ),
            ("powershell -c python\n", "powershell -c python3\n"),
            (
                "powershell.exe -NoProfile -Command python\n",
                "powershell.exe -NoProfile -Command python3\n",
            ),
            (
                "pwsh -c \"python script.py\"\n",
                "pwsh -c \"python3 script.py\"\n",
            ),
            (
                "pwsh -Command 'python script.py'\n",
                "pwsh -Command 'python3 script.py'\n",
            ),
            ("pwsh -Command {python}\n", "pwsh -Command {python3}\n"),
            (
                "powershell -ExecutionPolicy Bypass -c python\n",
                "powershell -ExecutionPolicy Bypass -c python3\n",
            ),
            (
                "powershell -ep Bypass -NoProfile -c python\n",
                "powershell -ep Bypass -NoProfile -c python3\n",
            ),
            ("sudo cmd /c python\n", "sudo cmd /c python3\n"),
            ("timeout 30 cmd /c python\n", "timeout 30 cmd /c python3\n"),
            (
                "nice -n 10 pwsh -c python\n",
                "nice -n 10 pwsh -c python3\n",
            ),
            ("FOO=1 cmd /c python\n", "FOO=1 cmd /c python3\n"),
            ("cmd /c python && python\n", "cmd /c python3 && python3\n"),
            ("cmd\t/c\tpython\n", "cmd\t/c\tpython3\n"),
            ("cmd /c python\r\n", "cmd /c python3\r\n"),
        ];
        for (input, expected) in cases {
            let (out, n) = rewrite_python(input);
            let want = if input.contains("&&") { 2 } else { 1 };
            assert_eq!(n, want, "count input={input:?} out={out:?}");
            assert_eq!(out, expected, "text input={input:?}");
        }
        let (out, n) = rewrite_python("python ; cmd /c echo python\n");
        assert_eq!(n, 1, "out={out:?}");
        assert_eq!(out, "python3 ; cmd /c echo python\n");
    }

    #[test]
    fn bash_c_and_sh_c_rewrite_the_inner_program() {
        let cases = [
            ("bash -c python script.py\n", "bash -c python3 script.py\n"),
            ("sh -c python script.py\n", "sh -c python3 script.py\n"),
            ("sh -c python\n", "sh -c python3\n"),
            ("cmd /c python script.py\n", "cmd /c python3 script.py\n"),
            (
                "bash -c \"python script.py\"\n",
                "bash -c \"python3 script.py\"\n",
            ),
            ("sh -c 'python script.py'\n", "sh -c 'python3 script.py'\n"),
            ("bash -c\t\"python\"\n", "bash -c\t\"python3\"\n"),
            ("/bin/sh -c python\n", "/bin/sh -c python3\n"),
            (
                "C:\\Git\\bin\\sh -c python\n",
                "C:\\Git\\bin\\sh -c python3\n",
            ),
            (
                "bash.exe -c python script.py\n",
                "bash.exe -c python3 script.py\n",
            ),
            ("busybox sh -c python\n", "busybox sh -c python3\n"),
            ("sudo bash -c python\n", "sudo bash -c python3\n"),
            ("bash -c \"sudo python\"\n", "bash -c \"sudo python3\"\n"),
            ("bash -c \"sh -c python\"\n", "bash -c \"sh -c python3\"\n"),
            ("bash -c -x python\n", "bash -c -x python3\n"),
            ("bash -c -e python\n", "bash -c -e python3\n"),
            ("sh -c -x python\n", "sh -c -x python3\n"),
            ("bash -c -- python\n", "bash -c -- python3\n"),
            (
                "bash -c -o pipefail python\n",
                "bash -c -o pipefail python3\n",
            ),
            (
                "bash -c -x \"python script.py\"\n",
                "bash -c -x \"python3 script.py\"\n",
            ),
            ("bash -c -- \"python\"\n", "bash -c -- \"python3\"\n"),
            (
                "bash -c -o pipefail \"python\"\n",
                "bash -c -o pipefail \"python3\"\n",
            ),
            (
                "bash -c -o \"pipefail\" python\n",
                "bash -c -o \"pipefail\" python3\n",
            ),
            (
                "bash -c -ox pipefail python\n",
                "bash -c -ox pipefail python3\n",
            ),
            (
                "bash -c -O extglob python\n",
                "bash -c -O extglob python3\n",
            ),
            ("bash -c -xe python\n", "bash -c -xe python3\n"),
            (
                "bash -c -xo pipefail python\n",
                "bash -c -xo pipefail python3\n",
            ),
            (
                "bash -c -Ox extglob python\n",
                "bash -c -Ox extglob python3\n",
            ),
            ("bash -c -xc python\n", "bash -c -xc python3\n"),
            ("C:/Git/bin/sh -c python\n", "C:/Git/bin/sh -c python3\n"),
            (
                "bash --noprofile --norc -c python script.py\n",
                "bash --noprofile --norc -c python3 script.py\n",
            ),
            (
                "bash --noprofile --norc -c 'python script.py'\n",
                "bash --noprofile --norc -c 'python3 script.py'\n",
            ),
            (
                "bash -l -c python script.py\n",
                "bash -l -c python3 script.py\n",
            ),
            (
                "bash -lc 'python script.py'\n",
                "bash -lc 'python3 script.py'\n",
            ),
        ];
        for (input, expected) in cases {
            let (out, n) = rewrite_python(input);
            assert_eq!(n, 1, "count input={input:?} out={out:?}");
            assert_eq!(out, expected, "text input={input:?}");
        }
        let (out, n) = rewrite_python("bash -c python && python\n");
        assert_eq!(n, 2, "out={out:?}");
        assert_eq!(out, "bash -c python3 && python3\n");
        let (out, n) = rewrite_python("bash -c sudo && sudo python\n");
        assert_eq!(n, 1, "out={out:?}");
        assert_eq!(out, "bash -c sudo && sudo python3\n");
        let (out, n) = replace_command_position("bash -c -x \"echo python\"\n", "echo", "ECHO");
        assert_eq!(n, 1, "out={out:?}");
        assert_eq!(out, "bash -c -x \"ECHO python\"\n");
        for input in [
            "bash -c \"echo python\"\n",
            "sh -c 'echo python'\n",
            "echo bash -c python\n",
            "echo sh -c python\n",
            "sh python\n",
            "bash python\n",
            "ssh -c python\n",
            "sh -C python\n",
            "eval \"python\"\n",
            // Glued quote is one word, not a flag plus a script.
            "bash -c\"python\"\n",
            "sh -c'python'\n",
            "bash -lc\"python\"\n",
            "bash -c -x\"python\"\n",
            // Unquoted script is one word. Later words are positionals.
            "bash -c sudo python\n",
            "sh -c sudo python\n",
            "sh -c exec python\n",
            "sh -c command python\n",
            "sh -c timeout 30 python\n",
            "sh -c env python\n",
            "sh -c nice -n 10 python\n",
            "sh -c eval python\n",
            "bash -c sh -c python\n",
            "foo:sh -c python\n",
            "PATH=/usr/bin:/bin/sh -c python\n",
            // `{` is not a quote. Basename is case-sensitive. A quoted
            // program name is not `bash`.
            "bash -c {python}\n",
            "BASH -c python\n",
            "bash.EXE -c python\n",
            "\"bash\" -c python\n",
            "bash --noprofile --norc -c 'echo python'\n",
            "bash --noprofile --norc -c sudo python\n",
            // `-o` takes the next word. `--` ends options, so `-x` is the script.
            "bash -c -o python\n",
            "bash -c -- -x python\n",
            "bash -c -x \"echo python\"\n",
            "bash -c -ox python\n",
            "bash -c -O python\n",
            "bash -c -xo python\n",
            "bash -c -x sudo python\n",
            "bash -c -z python\n",
            "C:sh -c python\n",
            "a:sh -c python\n",
            "PATH=C:\\sh -c python\n",
            "bash -c \"sh -c sudo python\"\n",
            "bash -c 'sh -c exec python'\n",
        ] {
            let (out, n) = rewrite_python(input);
            assert_eq!(n, 0, "rewrote {input:?} -> {out:?}");
            assert_eq!(out, input, "bytes changed for {input:?}");
        }
    }

    fn assert_python_cases(rewrites: &[(&str, &str)], unchanged: &[&str]) {
        for (input, expected) in rewrites {
            let (out, n) = rewrite_python(input);
            assert_eq!(n, 1, "count input={input:?} out={out:?}");
            assert_eq!(out, *expected, "text input={input:?}");
        }
        for input in unchanged {
            let (out, n) = rewrite_python(input);
            assert_eq!(n, 0, "rewrote {input:?} -> {out:?}");
            assert_eq!(out, *input, "bytes changed for {input:?}");
        }
    }

    #[test]
    fn zsh_and_fish_c_rewrite_the_inner_program() {
        assert_python_cases(
            &[
                ("zsh -c python script.py\n", "zsh -c python3 script.py\n"),
                (
                    "zsh -o NO_NOMATCH -c python script.py\n",
                    "zsh -o NO_NOMATCH -c python3 script.py\n",
                ),
                (
                    "/bin/zsh -o NO_NOMATCH -c python script.py\n",
                    "/bin/zsh -o NO_NOMATCH -c python3 script.py\n",
                ),
                ("fish -c python script.py\n", "fish -c python3 script.py\n"),
                (
                    "fish -c \"python script.py\"\n",
                    "fish -c \"python3 script.py\"\n",
                ),
            ],
            &[
                "zsh -c \"echo python\"\n",
                "fish -c \"echo python\"\n",
                "zsh python\n",
                "zsh -o NO_NOMATCH -c sudo python\n",
            ],
        );
    }

    #[test]
    fn posix_c_shells_rewrite_the_inner_program() {
        assert_python_cases(
            &[
                ("dash -c python\n", "dash -c python3\n"),
                ("ash -c python\n", "ash -c python3\n"),
                ("busybox ash -c python\n", "busybox ash -c python3\n"),
                ("ksh -c python\n", "ksh -c python3\n"),
                ("ksh93 -c python\n", "ksh93 -c python3\n"),
                ("rksh -c python\n", "rksh -c python3\n"),
                ("rksh93 -c python\n", "rksh93 -c python3\n"),
                ("mksh -c python\n", "mksh -c python3\n"),
                ("lksh -c python\n", "lksh -c python3\n"),
                ("oksh -c python\n", "oksh -c python3\n"),
                ("pdksh -c python\n", "pdksh -c python3\n"),
                ("yash -c python\n", "yash -c python3\n"),
                ("yash --cmdline python\n", "yash --cmdline python3\n"),
                ("zsh.exe -c python\n", "zsh.exe -c python3\n"),
                (
                    "C:\\Git\\bin\\zsh.exe -o NO_NOMATCH -c python\n",
                    "C:\\Git\\bin\\zsh.exe -o NO_NOMATCH -c python3\n",
                ),
                ("fish.exe -c python\n", "fish.exe -c python3\n"),
                ("/usr/bin/fish -c python\n", "/usr/bin/fish -c python3\n"),
                (
                    "bash -o pipefail -c python\n",
                    "bash -o pipefail -c python3\n",
                ),
                (
                    "bash +o errexit -c python\n",
                    "bash +o errexit -c python3\n",
                ),
                (
                    "dash -o errexit -c python\n",
                    "dash -o errexit -c python3\n",
                ),
                ("zsh +o NOMATCH -c python\n", "zsh +o NOMATCH -c python3\n"),
                (
                    "zsh -xo NO_NOMATCH -c python\n",
                    "zsh -xo NO_NOMATCH -c python3\n",
                ),
                ("zsh -xc python\n", "zsh -xc python3\n"),
                (
                    "fish -o /tmp/log -c python\n",
                    "fish -o /tmp/log -c python3\n",
                ),
                ("fish -d cats -c python\n", "fish -d cats -c python3\n"),
                (
                    "fish --debug cats -c python\n",
                    "fish --debug cats -c python3\n",
                ),
                ("fish --command python\n", "fish --command python3\n"),
                ("fish -l -c python\n", "fish -l -c python3\n"),
                ("fish -lc python\n", "fish -lc python3\n"),
                ("fish -h -c python\n", "fish -h -c python3\n"),
                ("fish --help -c python\n", "fish --help -c python3\n"),
                ("zsh -c -x python\n", "zsh -c -x python3\n"),
                ("zsh -c \"sudo python\"\n", "zsh -c \"sudo python3\"\n"),
                ("fish -c \"sudo python\"\n", "fish -c \"sudo python3\"\n"),
                (
                    "fish --command \"sudo python\"\n",
                    "fish --command \"sudo python3\"\n",
                ),
                (
                    "bash -c \"zsh -o NO_NOMATCH -c python\"\n",
                    "bash -c \"zsh -o NO_NOMATCH -c python3\"\n",
                ),
                (
                    "bash -c \"fish -l -c python\"\n",
                    "bash -c \"fish -l -c python3\"\n",
                ),
                ("fish -c \"sh -c python\"\n", "fish -c \"sh -c python3\"\n"),
            ],
            &[
                "bash -c --noprofile python\n",
                "sh -c --version python\n",
                "ash -c --version python\n",
                "fish -c \"sh -c sudo python\"\n",
                "bash -c \"sh -c sudo python\"\n",
                "zsh -b -c python\n",
                "zsh -bc python\n",
                "dash -h -c python\n",
                "dash -hc python\n",
                "dash -q -c python\n",
                "dash --help -c python\n",
                "busybox ash -h -c python\n",
                "mksh -T -c python\n",
                "mksh -Tc python\n",
                "mksh -T /dev/tty -c python\n",
                "mksh --version -c python\n",
                "ksh93 -T -c python\n",
                "ksh93 --version -c python\n",
                "ksh -R xref -c python\n",
                "ksh93 -R xref -c python\n",
                "yash -k -c python\n",
                "yash -V -c python\n",
                "yash --help -c python\n",
                "zsh --version -c python\n",
                "fish -v -c python\n",
                "fish --version -c python\n",
                "fish +o /tmp/log -c python\n",
                "fish -cl python\n",
                "zsh -oNO_NOMATCH -c python\n",
                "zsh -O extglob -c python\n",
                "fish -c -x python\n",
                "fish -c sudo python\n",
                "fish -C \"echo python\" -c true\n",
                "fish --command=python\n",
                "bash --rcfile /tmp/rc -c python\n",
                "\"zsh\" -c python\n",
                "ZSH -c python\n",
                "foo:zsh -c python\n",
                "yash python\n",
            ],
        );
    }

    #[test]
    fn non_posix_c_shells_stay_unpeeled() {
        assert_python_cases(
            &[],
            &[
                "csh -c python\n",
                "tcsh -c python\n",
                "nu -c python\n",
                "elvish -c python\n",
                "rc -c python\n",
                "ion -c python\n",
                "xonsh -c python\n",
                "hush -c python\n",
            ],
        );
    }

    #[test]
    fn windows_command_reparser_refusals() {
        let refused = [
            "cmd /c echo python\n",
            "cmd /c \"echo python\"\n",
            "echo cmd /c python\n",
            "echo \"cmd /c python\"\n",
            "cmd python\n",
            "cmd /c /d python\n",
            "/c python\n",
            "powershell -File python\n",
            "pwsh -File \"python\"\n",
            "powershell -EncodedCommand QUJD python\n",
            "pwsh -File script.ps1 -c python\n",
            "pwsh -Command --% python\n",
            "powershell -Command echo python\n",
            "C:\\python\\script.py\n",
            "cmd /c python3\n",
            "cmd /c python.exe\n",
            "CMD /C Python\n",
            "eval \"python\"\n",
            "eval \"pip install\"\n",
            "cmd -c python\n",
            "cmd /c 'python'\n",
            "cmd /c {python}\n",
            "pwsh /k python\n",
            "powershell /k python\n",
            "echo \"C:\\Program Files\\PowerShell\\7\\pwsh.exe\" -Command python\n",
            "\"C:\\Program Files\\pwsh.exe -Command python\n",
            "\"note pwsh.exe\" -Command python\n",
            "sudo \"note pwsh.exe\" -Command python\n",
            "cmd /c /c python\n",
            "echo \"python\"\n",
            // `:` glues the command name. Not `cmd /c`, and not a drive path.
            "foo:cmd /c python\n",
            "PATH=C:\\Windows\\System32\\cmd.exe /c python\n",
        ];
        for input in refused {
            let (out, n) = rewrite_python(input);
            assert_eq!(n, 0, "rewrote {input:?} -> {out:?}");
            assert_eq!(out, input, "bytes changed for {input:?}");
        }
        assert!(
            !TRANSPARENT_PREFIXES.iter().any(|prefix| {
                prefix.eq_ignore_ascii_case("cmd")
                    || prefix.eq_ignore_ascii_case("powershell")
                    || prefix.eq_ignore_ascii_case("pwsh")
            }),
            "windows shells are a flag pair, not transparent prefixes"
        );
    }

    #[test]
    fn windows_reparser_keeps_unix_peels() {
        assert_eq!(
            replace_command_position("eval pip install\n", "pip", "uv").0,
            "eval uv install\n"
        );
        assert_eq!(
            replace_command_position("eval \"pip install\"\n", "pip", "uv").1,
            0
        );
        assert_eq!(
            replace_command_position("echo eval pip\n", "pip", "uv").1,
            0
        );
        assert_eq!(
            replace_command_position("sudo pip install\n", "pip", "uv").0,
            "sudo uv install\n"
        );
        assert_eq!(
            replace_command_position("timeout 30 pip install\n", "pip", "uv").0,
            "timeout 30 uv install\n"
        );
        assert_eq!(
            replace_command_position("nice -n 10 pip install\n", "pip", "uv").0,
            "nice -n 10 uv install\n"
        );
        assert_eq!(
            replace_command_position("ionice -c 3 pip install\n", "pip", "uv").0,
            "ionice -c 3 uv install\n"
        );
        assert_eq!(
            replace_command_position("busybox wget http://x\n", "wget", "curl").0,
            "busybox curl http://x\n"
        );
        assert_eq!(
            replace_command_position("sudo -u pip install\n", "pip", "uv").0,
            "sudo -u uv install\n"
        );
        assert_eq!(
            replace_command_position("sh -c python\n", "python", "python3").0,
            "sh -c python3\n"
        );
        assert_eq!(
            replace_command_position("busybox sh -c python\n", "python", "python3").0,
            "busybox sh -c python3\n"
        );
    }

    #[test]
    fn windows_reparser_mid_codepoint_does_not_panic() {
        assert!(!is_command_position("", 0, 1));
        let (out, n) = replace_command_position("", "python", "python3");
        assert_eq!(n, 0);
        assert_eq!(out, "");
        let open = "cmd /c \"";
        assert!(!is_command_position(open, 0, 1));
        let (out, n) = replace_command_position(open, "python", "python3");
        assert_eq!(n, 0);
        assert_eq!(out, open);
        let prefix = "BҸ+B";
        assert!(!prefix.is_char_boundary(2));
        assert!(!is_command_position(prefix, 2, 3));
        let (out, n) = replace_command_position(prefix, "python", "python3");
        assert_eq!(n, 0);
        assert_eq!(out, prefix);
        let quoted = "cmd /c \"Ҹpython\"";
        let idx = quoted.find('Ҹ').expect("fixture");
        assert!(!quoted.is_char_boundary(idx + 1));
        assert!(!is_command_position(quoted, idx + 1, idx + 2));
        let (out, n) = replace_command_position(quoted, "python", "python3");
        assert_eq!(n, 0);
        assert_eq!(out, quoted);
    }

    #[test]
    fn bare_env_assignment_allows_command() {
        // `FOO=1 pip` without the `env` wrapper is still command position.
        assert_eq!(
            replace_command_position("FOO=1 pip install\n", "pip", "uv").0,
            "FOO=1 uv install\n"
        );
        assert_eq!(
            replace_command_position("A=1 B=2 pip install\n", "pip", "uv").0,
            "A=1 B=2 uv install\n"
        );
    }

    #[test]
    fn subshell_and_backtick_are_command_position() {
        assert_eq!(
            replace_command_position("$(pip list)\n", "pip", "uv").0,
            "$(uv list)\n"
        );
        assert_eq!(
            replace_command_position("`pip version`\n", "pip", "uv").0,
            "`uv version`\n"
        );
        // Parenthesized groups after a separator.
        assert_eq!(
            replace_command_position("true && (pip install)\n", "pip", "uv").0,
            "true && (uv install)\n"
        );
    }

    #[test]
    fn empty_replacement_removes_token() {
        assert_eq!(
            replace_command_position("sudo pip install\n", "pip", "").0,
            "sudo  install\n"
        );
    }

    #[test]
    fn command_position_combo_clean_is_ok() {
        assert!(command_position_combo_error(CommandPositionIncompat::default()).is_none());
    }

    #[test]
    fn command_position_combo_rejects_any_flag() {
        let cases = [
            CommandPositionIncompat {
                regex: true,
                ..Default::default()
            },
            CommandPositionIncompat {
                fuzzy: true,
                ..Default::default()
            },
            CommandPositionIncompat {
                insert_before: true,
                ..Default::default()
            },
            CommandPositionIncompat {
                nth: true,
                before_context: true,
                ..Default::default()
            },
        ];
        for c in cases {
            let msg = command_position_combo_error(c).expect("should reject");
            assert_eq!(msg, COMMAND_POSITION_COMBO_MSG);
            assert!(msg.contains("command_position cannot be combined"));
        }
    }
}
