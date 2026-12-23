//! Running external tools: one place for timeouts, environment and output limits.

use std::ffi::OsString;
use std::fs::File;
use std::future::Future;
use std::io::Read;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use nix::fcntl::{FcntlArg, FdFlag, fcntl};
use nix::pty::{Winsize, openpty};
use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;
use tokio::process::{Child, Command};
use tokio::sync::{OnceCell, mpsc, oneshot};
use tokio_util::sync::CancellationToken;

/// Only the end of a tool's output is kept; it is what explains a failure.
pub const OUTPUT_LIMIT: usize = 64 * 1024;

/// How long a cancelled tool may take to stop after SIGTERM before SIGKILL.
pub const TERMINATE_GRACE: Duration = Duration::from_secs(5);

/// Width of the terminal [`ProcessRunner::run_in_terminal`] offers, wide
/// enough that tools do not shorten names.
pub const TERMINAL_COLUMNS: u16 = 200;
const TERMINAL_ROWS: u16 = 50;

/// How long to wait for the rest of the output after a tool in a terminal
/// ended; a process it left behind can keep the terminal open.
const DRAIN_GRACE: Duration = Duration::from_secs(1);

/// What to run. Arguments are passed as a list and never through a shell.
#[derive(Debug, Clone)]
pub struct ProcessSpec {
    /// Program name or path.
    pub program: String,
    /// Arguments.
    pub args: Vec<String>,
    /// Working directory.
    pub cwd: Option<PathBuf>,
    /// Extra environment variables.
    pub env: Vec<(String, String)>,
    /// Upper bound for the run time.
    pub timeout: Duration,
}

impl ProcessSpec {
    /// A spec without working directory or extra environment.
    #[must_use]
    pub fn new(program: impl Into<String>, args: &[&str], timeout: Duration) -> Self {
        Self {
            program: program.into(),
            args: args.iter().map(ToString::to_string).collect(),
            cwd: None,
            env: Vec::new(),
            timeout,
        }
    }
}

/// Result of a finished process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessOutput {
    /// Exit code; `None` if the process was killed by a signal.
    pub code: Option<i32>,
    /// Standard output, at most [`OUTPUT_LIMIT`] bytes from the end.
    pub stdout: String,
    /// Standard error, at most [`OUTPUT_LIMIT`] bytes from the end.
    pub stderr: String,
}

/// Why a process could not deliver output.
#[derive(Debug, thiserror::Error)]
pub enum ProcessError {
    /// The program does not exist or is not executable.
    #[error("{program} not found")]
    NotFound {
        /// Program name.
        program: String,
    },
    /// The process did not finish in time and was killed.
    #[error("{program} timed out after {seconds} s")]
    TimedOut {
        /// Program name.
        program: String,
        /// Timeout in seconds.
        seconds: u64,
    },
    /// hud is quitting and stopped the process (SIGTERM, then SIGKILL).
    #[error("{program} was cancelled")]
    Cancelled {
        /// Program name.
        program: String,
    },
    /// Spawning or waiting failed.
    #[error("{program} could not be run")]
    Io {
        /// Program name.
        program: String,
        /// Underlying error.
        #[source]
        source: std::io::Error,
    },
}

/// Runs external processes. A trait so adapters can be tested without real tools.
pub trait ProcessRunner: Send + Sync {
    /// Runs the process to completion.
    fn run(
        &self,
        spec: ProcessSpec,
    ) -> impl Future<Output = Result<ProcessOutput, ProcessError>> + Send;

    /// Runs the process with a terminal as its output, so tools draw their
    /// progress. Everything it prints, control sequences included, goes to
    /// `output` as it appears; the result is the exit code.
    ///
    /// stdin stays closed: the terminal is for output only. Dropping the
    /// future kills the process and its children.
    fn run_in_terminal(
        &self,
        spec: ProcessSpec,
        output: mpsc::Sender<Vec<u8>>,
    ) -> impl Future<Output = Result<Option<i32>, ProcessError>> + Send;
}

/// Runs processes with Tokio, using the PATH of the login shell.
///
/// The PATH is resolved at most once and lazily: the first process waits for
/// it, later ones reuse it. Clones share the same resolution.
#[derive(Debug, Clone)]
pub struct TokioProcessRunner {
    path: Arc<OnceCell<OsString>>,
    login_shell: Option<Arc<LoginShell>>,
    stop: Stop,
}

/// When and how gently running processes are stopped.
#[derive(Debug, Clone, Default)]
struct Stop {
    cancel: CancellationToken,
    grace: Duration,
}

#[derive(Debug)]
struct LoginShell {
    shell: String,
    fallback: OsString,
}

impl TokioProcessRunner {
    /// A runner whose children see exactly `path` as `PATH`.
    #[must_use]
    pub fn new(path: OsString) -> Self {
        Self {
            path: Arc::new(OnceCell::new_with(Some(path))),
            login_shell: None,
            stop: Stop::default(),
        }
    }

    /// A runner that resolves `PATH` from `shell` as an interactive login
    /// shell on first use, falling back to `fallback`.
    #[must_use]
    pub fn with_login_path(shell: impl Into<String>, fallback: OsString) -> Self {
        Self {
            path: Arc::new(OnceCell::new()),
            login_shell: Some(Arc::new(LoginShell {
                shell: shell.into(),
                fallback,
            })),
            stop: Stop::default(),
        }
    }

    /// Once `cancel` fires, running processes get SIGTERM and, if they are
    /// still alive after `grace`, SIGKILL; new ones are stopped the same way.
    #[must_use]
    pub fn with_cancel(mut self, cancel: CancellationToken, grace: Duration) -> Self {
        self.stop = Stop { cancel, grace };
        self
    }

    /// The `PATH` children see; resolves it on the first call.
    pub async fn path(&self) -> OsString {
        self.path
            .get_or_init(|| async {
                match &self.login_shell {
                    Some(login) => {
                        let probe = FixedPathRunner(login.fallback.clone());
                        let path = login_path(&probe, &login.shell, login.fallback.clone()).await;
                        tracing::info!(
                            entries = std::env::split_paths(&path).count(),
                            "resolved login PATH"
                        );
                        path
                    }
                    None => OsString::new(),
                }
            })
            .await
            .clone()
    }
}

impl ProcessRunner for TokioProcessRunner {
    async fn run(&self, spec: ProcessSpec) -> Result<ProcessOutput, ProcessError> {
        run_with_path(spec, &self.path().await, &self.stop).await
    }

    async fn run_in_terminal(
        &self,
        spec: ProcessSpec,
        output: mpsc::Sender<Vec<u8>>,
    ) -> Result<Option<i32>, ProcessError> {
        run_in_terminal_with_path(spec, &self.path().await, &self.stop, output).await
    }
}

/// Runner with a fixed `PATH`; resolves the login shell without recursion.
struct FixedPathRunner(OsString);

impl ProcessRunner for FixedPathRunner {
    async fn run(&self, spec: ProcessSpec) -> Result<ProcessOutput, ProcessError> {
        run_with_path(spec, &self.0, &Stop::default()).await
    }

    async fn run_in_terminal(
        &self,
        spec: ProcessSpec,
        output: mpsc::Sender<Vec<u8>>,
    ) -> Result<Option<i32>, ProcessError> {
        run_in_terminal_with_path(spec, &self.0, &Stop::default(), output).await
    }
}

async fn run_with_path(
    spec: ProcessSpec,
    path: &OsString,
    stop: &Stop,
) -> Result<ProcessOutput, ProcessError> {
    let mut command = command(&spec, path);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let child = command
        .spawn()
        .map_err(|source| spawn_error(&spec.program, source))?;
    let group = process_group(&child);
    let output = supervise(&spec, group, stop, child.wait_with_output()).await?;
    Ok(ProcessOutput {
        code: output.status.code(),
        stdout: tail(&output.stdout),
        stderr: tail(&output.stderr),
    })
}

async fn run_in_terminal_with_path(
    spec: ProcessSpec,
    path: &OsString,
    stop: &Stop,
    output: mpsc::Sender<Vec<u8>>,
) -> Result<Option<i32>, ProcessError> {
    let io_error = |source| ProcessError::Io {
        program: spec.program.clone(),
        source,
    };
    let (screen, stdout, stderr) = terminal().map_err(io_error)?;
    let mut command = command(&spec, path);
    command.stdout(stdout).stderr(stderr);
    let mut child = command
        .spawn()
        .map_err(|source| spawn_error(&spec.program, source))?;
    // It holds our copies of the terminal; the output only ends once they are closed.
    drop(command);
    let group = process_group(&child);
    let mut abandoned = KillOnDrop(group);
    let drained = forward(screen, output).map_err(io_error)?;
    supervise(&spec, group, stop, async {
        let status = child.wait().await?;
        // From here on the id may belong to another process.
        abandoned.0 = None;
        let _ = tokio::time::timeout(DRAIN_GRACE, drained).await;
        Ok(status.code())
    })
    .await
}

/// Kills the process group unless it was cleared before.
struct KillOnDrop(Option<Pid>);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        if self.0.is_some() {
            signal(self.0, Signal::SIGKILL);
        }
    }
}

/// A new terminal: the side to read from and the tool's stdout and stderr.
fn terminal() -> std::io::Result<(File, Stdio, Stdio)> {
    let size = Winsize {
        ws_row: TERMINAL_ROWS,
        ws_col: TERMINAL_COLUMNS,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    let pty = openpty(&size, None)?;
    // Without this, tools started meanwhile would inherit both sides and keep them open.
    fcntl(&pty.master, FcntlArg::F_SETFD(FdFlag::FD_CLOEXEC))?;
    fcntl(&pty.slave, FcntlArg::F_SETFD(FdFlag::FD_CLOEXEC))?;
    let stderr = pty.slave.try_clone()?;
    Ok((File::from(pty.master), pty.slave.into(), stderr.into()))
}

/// Sends what appears on `screen` to `output`; the receiver resolves once
/// the terminal is closed.
///
/// A plain thread instead of `spawn_blocking`: a process that outlives the
/// tool can keep the terminal open, and the runtime would wait for the
/// blocked read when hud quits.
fn forward(
    mut screen: File,
    output: mpsc::Sender<Vec<u8>>,
) -> std::io::Result<oneshot::Receiver<()>> {
    let (done, drained) = oneshot::channel();
    std::thread::Builder::new()
        .name("tool-output".to_owned())
        .spawn(move || {
            let mut buffer = [0; 4096];
            // Linux reports a closed terminal as an error, macOS as end of file.
            while let Ok(read @ 1..) = screen.read(&mut buffer) {
                // Keeps reading without a receiver, so the tool never blocks on a full terminal.
                let _ = output.blocking_send(buffer[..read].to_vec());
            }
            let _ = done.send(());
        })?;
    Ok(drained)
}

fn command(spec: &ProcessSpec, path: &OsString) -> Command {
    let mut command = Command::new(&spec.program);
    command
        .args(&spec.args)
        .env("PATH", path)
        .envs(spec.env.iter().map(|(key, value)| (key, value)))
        .stdin(Stdio::null())
        // Its own process group: no tool can take over the terminal, and a
        // signal to the group also reaches the tool's own children.
        .process_group(0)
        // A child whose run is abandoned is killed when its handle is dropped.
        .kill_on_drop(true);
    if let Some(cwd) = &spec.cwd {
        command.current_dir(cwd);
    }
    command
}

fn process_group(child: &Child) -> Option<Pid> {
    child
        .id()
        .and_then(|id| i32::try_from(id).ok())
        .map(Pid::from_raw)
}

/// Waits for a started process within its timeout and stops it when hud quits.
async fn supervise<T>(
    spec: &ProcessSpec,
    group: Option<Pid>,
    stop: &Stop,
    wait: impl Future<Output = std::io::Result<T>>,
) -> Result<T, ProcessError> {
    tokio::pin!(wait);
    let finished = tokio::select! {
        finished = tokio::time::timeout(spec.timeout, &mut wait) => finished,
        () = stop.cancel.cancelled() => {
            signal(group, Signal::SIGTERM);
            if tokio::time::timeout(stop.grace, &mut wait).await.is_err() {
                signal(group, Signal::SIGKILL);
            }
            return Err(ProcessError::Cancelled { program: spec.program.clone() });
        }
    };
    let Ok(waited) = finished else {
        signal(group, Signal::SIGKILL);
        return Err(ProcessError::TimedOut {
            program: spec.program.clone(),
            seconds: spec.timeout.as_secs(),
        });
    };
    waited.map_err(|source| ProcessError::Io {
        program: spec.program.clone(),
        source,
    })
}

/// Signals the whole process group; a group that is already gone is fine.
fn signal(group: Option<Pid>, signal: Signal) {
    if let Some(group) = group
        && let Err(error) = killpg(group, signal)
    {
        tracing::debug!(%error, ?signal, "process group already gone");
    }
}

fn spawn_error(program: &str, source: std::io::Error) -> ProcessError {
    if source.kind() == std::io::ErrorKind::NotFound {
        ProcessError::NotFound {
            program: program.to_owned(),
        }
    } else {
        ProcessError::Io {
            program: program.to_owned(),
            source,
        }
    }
}

/// Last [`OUTPUT_LIMIT`] bytes as text, cut at a character boundary.
fn tail(bytes: &[u8]) -> String {
    let start = bytes.len().saturating_sub(OUTPUT_LIMIT);
    let text = String::from_utf8_lossy(&bytes[start..]);
    // A cut in the middle of a multi-byte character becomes U+FFFD; drop it.
    text.trim_start_matches('\u{fffd}').to_owned()
}

const VALUES_START: &str = "__HUD_VALUES_START__";
const VALUES_END: &str = "__HUD_VALUES_END__";
/// Interactive login shells can be slow to start (version managers, prompts).
const LOGIN_SHELL_TIMEOUT: Duration = Duration::from_secs(3);

/// PATH as an interactive login shell sees it, so tools from version managers
/// such as nvm are found. Falls back to `fallback` if the shell fails.
pub async fn login_path(runner: &impl ProcessRunner, shell: &str, fallback: OsString) -> OsString {
    let [path] = login_variables(runner, shell, ["PATH"]).await;
    path.unwrap_or(fallback)
}

/// Environment variables as an interactive login shell sees them; `None` for
/// each one that is unset or empty, and for all of them if the shell fails.
///
/// The values are framed by markers because interactive shells may print
/// greetings or prompt fragments to stdout.
pub async fn login_variables<const N: usize>(
    runner: &impl ProcessRunner,
    shell: &str,
    names: [&'static str; N],
) -> [Option<OsString>; N] {
    let values = names.map(|name| format!(r#""${name}""#)).join(" ");
    let script = format!(
        r"printf '%s' '{VALUES_START}'; printf '%s\n' {values}; printf '%s' '{VALUES_END}'"
    );
    let spec = ProcessSpec::new(shell, &login_shell_args(&script), LOGIN_SHELL_TIMEOUT);
    let output = match runner.run(spec).await {
        Ok(output) => output,
        Err(error) => {
            tracing::warn!(%error, "login shell failed, using inherited environment");
            return names.map(|_| None);
        }
    };
    let Some(values) = extract_values(&output.stdout) else {
        tracing::warn!("login shell printed no values, using inherited environment");
        return names.map(|_| None);
    };
    let mut lines = values.lines();
    names.map(|_| {
        lines
            .next()
            .filter(|value| !value.is_empty())
            .map(OsString::from)
    })
}

/// `-i` loads interactive start-up files such as `.zshrc`, where version
/// managers extend PATH. `+m` turns job control off: otherwise the interactive
/// shell makes itself the terminal's foreground process group and the running
/// TUI is stopped when it next reads input.
fn login_shell_args(script: &str) -> [&str; 5] {
    ["-l", "-i", "+m", "-c", script]
}

fn extract_values(stdout: &str) -> Option<&str> {
    let start = stdout.find(VALUES_START)? + VALUES_START.len();
    let end = start + stdout[start..].find(VALUES_END)?;
    Some(&stdout[start..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_values_ignores_shell_noise() {
        let stdout = "Welcome!\n__HUD_VALUES_START__/opt/homebrew/bin:/usr/bin__HUD_VALUES_END__";
        assert_eq!(extract_values(stdout), Some("/opt/homebrew/bin:/usr/bin"));
    }

    #[tokio::test]
    async fn login_variables_come_in_order_with_unset_ones_empty() {
        let dir = tempfile::tempdir().expect("BUG");
        let shell = dir.path().join("fake-shell");
        // Runs the script it gets after `-l -i +m -c`, as a login shell would.
        std::fs::write(
            &shell,
            "#!/bin/sh\necho Welcome\nHUD_TEST_A='/with space'\nHUD_TEST_C=/c\neval \"$5\"\n",
        )
        .expect("BUG");
        std::fs::set_permissions(&shell, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .expect("BUG");
        let values = login_variables(
            &runner(),
            &shell.display().to_string(),
            ["HUD_TEST_A", "HUD_TEST_B", "HUD_TEST_C"],
        )
        .await;
        assert_eq!(
            values,
            [Some("/with space".into()), None, Some("/c".into())]
        );
    }

    #[test]
    fn login_shell_runs_without_job_control() {
        assert!(login_shell_args("true").contains(&"+m"));
    }

    #[test]
    fn extract_values_requires_both_markers() {
        assert_eq!(extract_values("__HUD_VALUES_START__/usr/bin"), None);
    }

    #[test]
    fn tail_keeps_the_end_of_long_output() {
        let long = "a".repeat(OUTPUT_LIMIT) + "end";
        let kept = tail(long.as_bytes());
        assert_eq!(kept.len(), OUTPUT_LIMIT);
        assert!(kept.ends_with("end"));
    }

    #[test]
    fn tail_drops_a_cut_multibyte_character() {
        let long = "ä".repeat(OUTPUT_LIMIT);
        assert!(!tail(long.as_bytes()).starts_with('\u{fffd}'));
    }

    fn runner() -> TokioProcessRunner {
        TokioProcessRunner::new(std::env::var_os("PATH").unwrap_or_default())
    }

    #[tokio::test]
    async fn run_captures_output_and_exit_code() {
        let spec = ProcessSpec::new(
            "sh",
            &["-c", "echo out; echo err >&2; exit 3"],
            Duration::from_secs(5),
        );
        let output = runner().run(spec).await.expect("BUG: sh must run");
        assert_eq!(output.code, Some(3));
        assert_eq!(output.stdout, "out\n");
        assert_eq!(output.stderr, "err\n");
    }

    #[tokio::test]
    async fn run_reports_missing_program() {
        let spec = ProcessSpec::new("hud-no-such-program", &[], Duration::from_secs(5));
        let error = runner().run(spec).await.unwrap_err();
        assert!(matches!(error, ProcessError::NotFound { .. }), "{error}");
    }

    #[tokio::test]
    async fn run_times_out() {
        let spec = ProcessSpec::new("sleep", &["5"], Duration::from_millis(100));
        let error = runner().run(spec).await.unwrap_err();
        assert!(matches!(error, ProcessError::TimedOut { .. }), "{error}");
    }

    async fn in_terminal(script: &str) -> (Option<i32>, String) {
        let (sender, mut receiver) = mpsc::channel(1);
        let spec = ProcessSpec::new("sh", &["-c", script], Duration::from_secs(5));
        let collect = async {
            let mut screen = Vec::new();
            while let Some(chunk) = receiver.recv().await {
                screen.extend(chunk);
            }
            String::from_utf8(screen).expect("BUG: utf-8")
        };
        let runner = runner();
        let (code, screen) = tokio::join!(runner.run_in_terminal(spec, sender), collect);
        (code.expect("BUG: sh must run"), screen)
    }

    #[tokio::test]
    async fn a_tool_in_a_terminal_sees_one_for_its_output_but_not_for_its_input() {
        let (code, screen) = in_terminal(
            "test -t 1 && echo out; test -t 2 && echo err >&2; test -t 0 || echo closed; exit 3",
        )
        .await;
        assert_eq!(code, Some(3));
        assert_eq!(screen, "out\r\nerr\r\nclosed\r\n");
    }

    #[tokio::test]
    async fn a_process_left_behind_does_not_keep_the_terminal_run_open() {
        let started = std::time::Instant::now();
        let (sender, _receiver) = mpsc::channel(8);
        let spec = ProcessSpec::new("sh", &["-c", "sleep 4 &"], Duration::from_secs(10));
        let code = runner().run_in_terminal(spec, sender).await.expect("BUG");
        assert_eq!(code, Some(0));
        assert!(started.elapsed() < Duration::from_secs(3));
    }

    #[tokio::test]
    async fn dropping_a_run_in_a_terminal_kills_the_children_too() {
        let dir = tempfile::tempdir().expect("BUG");
        let mark = dir.path().join("mark");
        let script = format!("(sleep 1; touch '{}') & wait", mark.display());
        let (sender, _receiver) = mpsc::channel(8);
        let runner = runner();
        let spec = ProcessSpec::new("sh", &["-c", &script], Duration::from_secs(10));
        let run = runner.run_in_terminal(spec, sender);
        assert!(
            tokio::time::timeout(Duration::from_millis(300), run)
                .await
                .is_err()
        );
        tokio::time::sleep(Duration::from_millis(1200)).await;
        assert!(!mark.exists(), "the child outlived the run");
    }

    #[tokio::test]
    async fn cancel_stops_a_tool_in_a_terminal() {
        let (runner, cancel) = cancellable(Duration::from_secs(5));
        let (sender, _receiver) = mpsc::channel(8);
        let run = tokio::spawn(async move {
            runner
                .run_in_terminal(
                    ProcessSpec::new("sleep", &["30"], Duration::from_secs(60)),
                    sender,
                )
                .await
        });
        tokio::time::sleep(Duration::from_millis(100)).await;
        cancel.cancel();
        let error = run.await.expect("BUG: task").unwrap_err();
        assert!(matches!(error, ProcessError::Cancelled { .. }), "{error}");
    }

    fn cancellable(grace: Duration) -> (TokioProcessRunner, CancellationToken) {
        let cancel = CancellationToken::new();
        (runner().with_cancel(cancel.clone(), grace), cancel)
    }

    #[tokio::test]
    async fn cancel_stops_a_running_process_with_sigterm() {
        let (runner, cancel) = cancellable(Duration::from_secs(5));
        let started = std::time::Instant::now();
        let run = tokio::spawn(async move {
            runner
                .run(ProcessSpec::new("sleep", &["30"], Duration::from_secs(60)))
                .await
        });
        tokio::time::sleep(Duration::from_millis(100)).await;
        cancel.cancel();
        let error = run.await.expect("BUG: task").unwrap_err();
        assert!(matches!(error, ProcessError::Cancelled { .. }), "{error}");
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "SIGTERM ends sleep at once"
        );
    }

    #[tokio::test]
    async fn a_process_ignoring_sigterm_is_killed_after_the_grace_period() {
        let (runner, cancel) = cancellable(Duration::from_millis(300));
        let started = std::time::Instant::now();
        // The ignored signal is inherited by sleep, so the whole group ignores SIGTERM.
        let spec = ProcessSpec::new(
            "sh",
            &["-c", "trap '' TERM; sleep 30"],
            Duration::from_secs(60),
        );
        let run = tokio::spawn(async move { runner.run(spec).await });
        tokio::time::sleep(Duration::from_millis(100)).await;
        cancel.cancel();
        let error = run.await.expect("BUG: task").unwrap_err();
        assert!(matches!(error, ProcessError::Cancelled { .. }), "{error}");
        let elapsed = started.elapsed();
        assert!(
            elapsed >= Duration::from_millis(400),
            "waited for the grace period"
        );
        assert!(elapsed < Duration::from_secs(3), "SIGKILL ended it");
    }

    #[tokio::test]
    async fn run_closes_stdin() {
        let spec = ProcessSpec::new("cat", &[], Duration::from_secs(5));
        let output = runner().run(spec).await.expect("BUG: cat must run");
        assert_eq!(output.stdout, "");
    }

    #[tokio::test]
    async fn login_path_is_resolved_once_for_concurrent_runs() {
        let dir = tempfile::tempdir().expect("BUG");
        let counter = dir.path().join("calls");
        let shell = dir.path().join("fake-shell");
        std::fs::write(
            &shell,
            format!(
                "#!/bin/sh\necho call >> '{}'\nprintf '__HUD_VALUES_START__/usr/bin:/bin__HUD_VALUES_END__'\n",
                counter.display()
            ),
        )
        .expect("BUG");
        std::os::unix::fs::PermissionsExt::set_mode(
            &mut std::fs::metadata(&shell).expect("BUG").permissions(),
            0o755,
        );
        std::fs::set_permissions(&shell, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .expect("BUG");

        let runner = TokioProcessRunner::with_login_path(
            shell.display().to_string(),
            OsString::from("/usr/bin:/bin"),
        );
        let spec = || ProcessSpec::new("true", &[], Duration::from_secs(5));
        let clone = runner.clone();
        let (a, b, c) = tokio::join!(runner.run(spec()), clone.run(spec()), runner.run(spec()));
        assert!(a.is_ok() && b.is_ok() && c.is_ok());
        assert_eq!(runner.path().await, OsString::from("/usr/bin:/bin"));
        let calls = std::fs::read_to_string(&counter).expect("BUG");
        assert_eq!(calls.lines().count(), 1);
    }
}
