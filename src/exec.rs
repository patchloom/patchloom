//! Shell command execution with proper process tree management.
//!
//! Provides platform-correct process spawning and cleanup:
//!
//! - **Unix**: spawns in a dedicated process group via `process_group(0)`,
//!   kills with `killpg(PGID, SIGKILL)` to catch compound commands.
//! - **Windows**: uses `taskkill /F /T /PID` to kill the entire process tree.
//!
//! The [`kill_process_tree`] function is the key correctness primitive: bare
//! `child.kill()` only terminates the shell process, leaving grandchildren
//! (pipelines, `&&` chains) alive as orphans. The tree signal for a raw pid
//! is [`kill_process_tree_pid`], which does not wait.

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// Maximum bytes of stderr captured from a shell command.
pub const STDERR_CAPTURE_MAX: usize = 512;

/// Build a platform-appropriate shell command.
///
/// - **Unix**: `sh -c <cmd>` with `process_group(0)` for clean signal delivery.
/// - **Windows**: `cmd /C <cmd>` with `raw_arg` for correct escaping.
pub fn shell_command(cmd: &str, cwd: &Path) -> std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut command = std::process::Command::new("cmd");
        // Use raw_arg so cmd.exe receives the command string without Rust's
        // MSVC-style argument quoting. Rust's .arg() wraps in double quotes
        // and escapes inner quotes with backslash, which cmd.exe does not
        // understand. raw_arg passes the string verbatim, letting cmd's /C
        // handler parse redirects (>), pipes (|), and inner quotes correctly.
        command.arg("/C").raw_arg(cmd).current_dir(cwd);
        command
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::process::CommandExt;
        let mut command = std::process::Command::new("sh");
        command.arg("-c").arg(cmd).current_dir(cwd);
        // Spawn the child in its own process group so that
        // kill_process_tree can kill the entire group.
        command.process_group(0);
        command
    }
}

/// Result of a shell command execution with captured stderr.
#[derive(Debug)]
pub struct ShellResult {
    /// Exit status of the process.
    pub status: std::process::ExitStatus,
    /// First [`STDERR_CAPTURE_MAX`] bytes of stderr output (truncated for safety).
    pub stderr_head: String,
}

/// Run a shell command with a timeout (seconds).
///
/// Captures up to [`STDERR_CAPTURE_MAX`] bytes of stderr. Stdout is
/// discarded. Kills the process tree on timeout.
pub fn run_with_timeout(cmd: &str, timeout_secs: u64, cwd: &Path) -> anyhow::Result<ShellResult> {
    let mut child = shell_command(cmd, cwd)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()?;

    // Read stderr on another thread so a full pipe cannot stall the child.
    // The result arrives on a channel so the caller can stop waiting at the
    // deadline instead of joining forever when a descendant still holds the
    // write end (`sleep 30 >&2 &`).
    let stderr_handle = child.stderr.take().expect("stderr piped");
    let (stderr_tx, stderr_rx) = mpsc::channel();
    std::thread::spawn(move || {
        use std::io::Read;
        let mut buf = vec![0u8; STDERR_CAPTURE_MAX + 1];
        let mut reader = stderr_handle;
        let mut total = 0;
        loop {
            match reader.read(&mut buf[total..]) {
                Ok(0) => break,
                Ok(n) => {
                    total += n;
                    if total > STDERR_CAPTURE_MAX {
                        // Drain remaining stderr so the child is not blocked.
                        let mut discard = [0u8; 4096];
                        while reader.read(&mut discard).unwrap_or(0) > 0 {}
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        let cap = total.min(STDERR_CAPTURE_MAX);
        let text = String::from_utf8_lossy(&buf[..cap]).to_string();
        let text = if total > STDERR_CAPTURE_MAX {
            format!("{text}... (truncated)")
        } else {
            text
        };
        let _ = stderr_tx.send(text);
    });

    let deadline = std::time::Instant::now() + Duration::from_secs(timeout_secs);
    let mut status = None;
    // Stderr EOF is not process exit. A command can close fd 2 and keep
    // running (`exec python3 -c 'os.close(2); sleep'`). Waiting here would
    // drop the deadline.
    let mut stderr_head: Option<String> = None;
    loop {
        if std::time::Instant::now() >= deadline {
            kill_process_tree(&mut child);
            let stderr_head = stderr_head.unwrap_or_else(|| {
                stderr_rx
                    .recv_timeout(Duration::from_millis(500))
                    .unwrap_or_default()
            });
            anyhow::bail!("timed out after {timeout_secs}s: {stderr_head}");
        }
        if status.is_none() {
            status = child.try_wait()?;
        }
        // Both must be done. A shell can exit while a grandchild still
        // holds stderr, and a process can close stderr and keep running.
        if status.is_some() && stderr_head.is_some() {
            let status = status.take().expect("checked is_some");
            let stderr_head = stderr_head.take().expect("checked is_some");
            return Ok(ShellResult {
                status,
                stderr_head,
            });
        }
        if stderr_head.is_none() {
            match stderr_rx.recv_timeout(POLL_INTERVAL) {
                Ok(text) => stderr_head = Some(text),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    stderr_head = Some(String::new());
                }
            }
        } else {
            std::thread::sleep(POLL_INTERVAL);
        }
    }
}

/// Kill a child process and all its descendants, then wait.
///
/// The tree signal lives in [`kill_process_tree_pid`]. This function calls
/// that and then `wait`s. A host with a tokio child calls
/// [`kill_process_tree_pid`] and then waits on its own handle.
///
/// On Unix, the child is spawned in its own process group (via
/// `process_group(0)`), so the pid function sends SIGKILL to the entire
/// group with `libc::killpg`. Compound commands (pipelines, `&&` chains)
/// die with the shell, not only the immediate `sh` process.
///
/// On Windows, `child.kill()` calls `TerminateProcess` which only kills
/// the immediate `cmd.exe` process, leaving grandchildren running as
/// orphans. The pid function uses `taskkill /F /T /PID`.
pub fn kill_process_tree(child: &mut std::process::Child) {
    kill_process_tree_pid(child.id());
    let _ = child.wait();
}

/// Signal the process tree for `pid` and return. Does not wait.
///
/// Pid 0 returns immediately on every platform. `killpg(0, SIGKILL)`
/// would signal this process's own group. `taskkill /PID 0` is not run.
///
/// On Unix, the pid is signaled with `killpg` only when it fits in a
/// positive `pid_t` (`1..=i32::MAX`). A larger value returns without
/// calling `killpg`. `killpg(-1, SIGKILL)` would signal every process
/// the caller may signal, so this function does not cast with `as i32`.
/// The pid must be a process-group leader. `shell_command` sets that
/// with `process_group(0)`.
///
/// On Windows, any non-zero pid is passed to `taskkill /F /T /PID`.
/// A missing process is a non-zero status and is ignored, same as
/// today's already-exited child.
///
/// A host that owns a `tokio::process::Child` calls this with the
/// `u32` from `child.id()`, then waits or `kill()`s on that handle.
/// This crate does not depend on tokio and does not take that type.
pub fn kill_process_tree_pid(pid: u32) {
    if pid == 0 {
        return;
    }
    #[cfg(windows)]
    {
        #[cfg(test)]
        note_tree_kill_attempt();
        let _ = std::process::Command::new("taskkill")
            .args(["/F", "/T", "/PID", &pid.to_string()])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
    #[cfg(not(windows))]
    {
        // `as i32` would turn `u32::MAX` into `-1`.
        let Ok(raw) = i32::try_from(pid) else {
            return;
        };
        if raw <= 0 {
            return;
        }
        #[cfg(test)]
        note_tree_kill_attempt();
        // SAFETY: killpg sends a signal to a process group. The pid is a
        // positive pgid (`shell_command` uses `process_group(0)`). SIGKILL
        // is 9.
        #[expect(unsafe_code)]
        unsafe {
            libc::killpg(raw, libc::SIGKILL);
        }
    }
}

#[cfg(test)]
thread_local! {
    static TREE_KILL_ATTEMPTS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
fn note_tree_kill_attempt() {
    TREE_KILL_ATTEMPTS.with(|cell| cell.set(cell.get().saturating_add(1)));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shell_command_sets_cwd() {
        let dir = tempfile::TempDir::new().unwrap();
        let cmd = shell_command("echo hello", dir.path());
        assert_eq!(cmd.get_current_dir(), Some(dir.path()));
    }

    #[test]
    fn run_with_timeout_captures_exit_status() {
        let dir = tempfile::TempDir::new().unwrap();
        let result = run_with_timeout("exit 0", 5, dir.path()).unwrap();
        assert!(result.status.success());
    }

    #[test]
    fn run_with_timeout_captures_nonzero_exit() {
        let dir = tempfile::TempDir::new().unwrap();
        let result = run_with_timeout("exit 42", 5, dir.path()).unwrap();
        assert!(!result.status.success());
    }

    #[test]
    fn run_with_timeout_captures_stderr() {
        let dir = tempfile::TempDir::new().unwrap();
        let result = run_with_timeout("echo oops >&2", 5, dir.path()).unwrap();
        assert!(result.stderr_head.contains("oops"));
    }

    #[test]
    #[cfg(not(windows))]
    fn run_with_timeout_does_not_hang_when_background_child_holds_stderr() {
        let dir = tempfile::TempDir::new().unwrap();
        let started = std::time::Instant::now();
        let result = run_with_timeout("sleep 30 >&2 &", 1, dir.path());
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "background stderr holder hung the timeout"
        );
        let err = result.unwrap_err().to_string();
        assert!(
            err.contains("timed out"),
            "expected timeout error, got: {err}"
        );
    }

    #[test]
    #[cfg(not(windows))]
    fn run_with_timeout_kills_process_that_closes_stderr() {
        let dir = tempfile::TempDir::new().unwrap();
        let started = std::time::Instant::now();
        let result = run_with_timeout(
            "exec python3 -c 'import os,time; os.close(2); time.sleep(30)'",
            1,
            dir.path(),
        );
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "closing stderr must not disable the timeout"
        );
        let err = result.unwrap_err().to_string();
        assert!(err.contains("timed out"), "expected timeout, got: {err}");
    }

    #[test]
    fn run_with_timeout_kills_on_timeout() {
        let dir = tempfile::TempDir::new().unwrap();
        let result = run_with_timeout("sleep 60", 1, dir.path());
        let err = result.unwrap_err().to_string();
        assert!(
            err.contains("timed out"),
            "expected timeout error, got: {err}"
        );
    }

    #[test]
    fn kill_process_tree_handles_already_exited_child() {
        let dir = tempfile::TempDir::new().unwrap();
        let mut child = shell_command("exit 0", dir.path()).spawn().unwrap();
        // Wait for the child to exit naturally.
        let _ = child.wait();
        // Calling kill_process_tree on an already-exited child should not panic.
        kill_process_tree(&mut child);
    }

    #[test]
    fn shell_result_is_send_and_sync() {
        const _: () = {
            fn _assert<T: Send + Sync>() {}
            let _ = _assert::<ShellResult>;
        };
    }

    #[test]
    fn run_with_timeout_truncates_large_stderr() {
        let dir = tempfile::TempDir::new().unwrap();
        // Generate stderr output much larger than STDERR_CAPTURE_MAX (512 bytes).
        // Use printf to emit 800 'X' characters to stderr.
        let result = run_with_timeout("printf '%0800d' 0 >&2", 5, dir.path()).unwrap();
        // The captured stderr should be at most STDERR_CAPTURE_MAX bytes
        // plus the "... (truncated)" suffix.
        assert!(
            result.stderr_head.len() <= STDERR_CAPTURE_MAX + 20,
            "stderr should be truncated, got {} bytes",
            result.stderr_head.len()
        );
        assert!(
            result.stderr_head.contains("(truncated)"),
            "expected truncation marker, got: {}",
            &result.stderr_head[..result.stderr_head.len().min(100)]
        );
    }

    fn tree_kill_attempts() -> u32 {
        super::TREE_KILL_ATTEMPTS.with(std::cell::Cell::get)
    }

    fn reset_tree_kill_attempts() {
        super::TREE_KILL_ATTEMPTS.with(|cell| cell.set(0));
    }

    #[test]
    fn kill_process_tree_pid_refuses_zero() {
        let before = std::process::id();
        reset_tree_kill_attempts();
        kill_process_tree_pid(0);
        assert_eq!(tree_kill_attempts(), 0);
        assert_eq!(std::process::id(), before);
        #[cfg(not(windows))]
        {
            kill_process_tree_pid(u32::MAX);
            assert_eq!(tree_kill_attempts(), 0);
            assert_eq!(std::process::id(), before);
        }
    }

    #[test]
    fn kill_process_tree_pid_stops_a_grandchild() {
        let dir = tempfile::TempDir::new().unwrap();
        #[cfg(windows)]
        {
            let mut child = ReapOnDrop(
                shell_command("ping -n 40 127.0.0.1 >NUL", dir.path())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                    .unwrap(),
            );
            let parent = child.0.id();
            let sleeper = wait_for_windows_ping(parent, hang_deadline());
            kill_process_tree_pid(parent);
            let gone = wait_until(hang_deadline(), || !windows_pid_listed(sleeper));
            let _ = child.0.try_wait();
            assert!(gone, "deadline fired: parent={parent} sleeper={sleeper}");
        }
        #[cfg(not(windows))]
        {
            let mut child = ReapOnDrop(
                shell_command("sleep 120 & echo $!; wait", dir.path())
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                    .unwrap(),
            );
            let parent = child.0.id();
            let stdout = child.0.stdout.take().unwrap();
            let sleeper_line = read_sleeper_line(stdout, hang_deadline());
            let sleeper: u32 = sleeper_line.trim().parse().unwrap_or(0);
            assert!(
                sleeper > 0,
                "deadline fired: parent={parent} sleeper_line={sleeper_line:?}"
            );
            kill_process_tree_pid(parent);
            let gone = wait_until(hang_deadline(), || !unix_pid_alive(sleeper));
            let _ = child.0.try_wait();
            assert!(gone, "deadline fired: parent={parent} sleeper={sleeper}");
        }
    }

    /// Reap the shell if the grandchild assertion panics mid-poll.
    struct ReapOnDrop(std::process::Child);

    impl Drop for ReapOnDrop {
        fn drop(&mut self) {
            kill_process_tree(&mut self.0);
        }
    }

    fn hang_deadline() -> std::time::Instant {
        std::time::Instant::now() + std::time::Duration::from_secs(5)
    }

    fn wait_until(deadline: std::time::Instant, mut pred: impl FnMut() -> bool) -> bool {
        while std::time::Instant::now() < deadline {
            if pred() {
                return true;
            }
            std::thread::sleep(super::POLL_INTERVAL);
        }
        pred()
    }

    #[cfg(windows)]
    fn wait_for_windows_ping(parent: u32, deadline: std::time::Instant) -> u32 {
        while std::time::Instant::now() < deadline {
            if let Some(pid) = windows_ping_child(parent) {
                return pid;
            }
            std::thread::sleep(super::POLL_INTERVAL);
        }
        panic!("deadline fired: parent={parent} sleeper=none");
    }

    #[cfg(windows)]
    fn windows_ping_child(parent: u32) -> Option<u32> {
        let script = format!(
            "$p = Get-CimInstance Win32_Process -Filter \"Name = 'ping.exe' AND ParentProcessId = {parent}\"; if ($null -ne $p) {{ $p | Select-Object -ExpandProperty ProcessId }}"
        );
        let out = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", &script])
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        text.split_whitespace().next()?.parse().ok()
    }

    #[cfg(windows)]
    fn windows_pid_listed(pid: u32) -> bool {
        let out = std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
            .output();
        match out {
            Ok(out) => String::from_utf8_lossy(&out.stdout).contains(&pid.to_string()),
            Err(_) => true,
        }
    }

    #[cfg(not(windows))]
    fn read_sleeper_line(
        mut stdout: std::process::ChildStdout,
        deadline: std::time::Instant,
    ) -> String {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            use std::io::Read;
            let mut line = Vec::new();
            let mut byte = [0u8; 1];
            loop {
                match stdout.read(&mut byte) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if byte[0] == b'\n' || byte[0] == b'\r' {
                            break;
                        }
                        line.push(byte[0]);
                    }
                }
            }
            let _ = tx.send(String::from_utf8_lossy(&line).into_owned());
        });
        while std::time::Instant::now() < deadline {
            match rx.recv_timeout(super::POLL_INTERVAL) {
                Ok(line) => return line,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        String::new()
    }

    #[cfg(not(windows))]
    fn unix_pid_alive(pid: u32) -> bool {
        std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .status()
            .is_ok_and(|status| status.success())
    }
}
