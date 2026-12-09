use std::io::Read;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use owned_process::process_wrap::std::CommandWrap;
use owned_process::{
    group_alive, start_deadline_owned_wrapped, DeadlineOwnedProcessTree, DeadlinePoll,
};
use process_wrap::std::ProcessSession;

use crate::interrupt::{self, Forwarding};

/// A grandchild that inherited the pipes (rustc under cargo, a backgrounded
/// server) can hold them open after the check exits; reading stops here.
const DRAIN_GRACE: Duration = Duration::from_secs(2);

/// How long a check gets to clean up after the signal that interrupted
/// task-gates before its group is killed.
const INTERRUPT_GRACE: Duration = Duration::from_secs(3);

/// Only the tail is ever printed, so a check that writes megabytes costs this much.
pub const MAX_KEPT: usize = 64 * 1024;

pub struct Outcome {
    /// `None` when the check was killed at the timeout.
    pub status: Option<ExitStatus>,
    pub output: Vec<u8>,
}

/// Runs `cmd` with stdout and stderr read into one buffer while it runs. A
/// check whose output outgrows the pipe buffer would otherwise block on write
/// and sit there until the timeout killed it. At the timeout the check and
/// everything it spawned are killed as one process group.
///
/// The check leads its own session with stdin from /dev/null: it has no
/// controlling terminal, so it cannot be stopped for touching one, and a
/// prompt fails at once instead of waiting out the timeout. If task-gates is
/// interrupted, the check gets the same signal, then its group is killed and
/// reaped, then task-gates ends with that signal; this function never returns.
pub fn run(mut cmd: Command, timeout: Duration) -> Result<Outcome, String> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut wrapped = CommandWrap::from(cmd);
    wrapped.wrap(ProcessSession);
    let mut tree = start_deadline_owned_wrapped(wrapped, Instant::now() + timeout)
        .map_err(|e| format!("failed to spawn check: {e}"))?;
    let forwarding = interrupt::forward_to(tree.group_id());

    let (tx, rx) = mpsc::channel();
    if let Some(stdout) = tree.take_stdout() {
        drain(stdout, tx.clone());
    }
    if let Some(stderr) = tree.take_stderr() {
        drain(stderr, tx.clone());
    }
    drop(tx);

    let mut output = Vec::new();
    let status = loop {
        end_if_interrupted(&mut tree, &forwarding);
        match tree.poll() {
            Ok(DeadlinePoll::Exited(status)) => break Some(status),
            Ok(DeadlinePoll::DeadlinePassed) => break None,
            Ok(DeadlinePoll::Running) => {}
            Err(e) => return Err(format!("wait failed: {e}")),
        }
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(chunk) => keep(&mut output, &chunk),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => thread::sleep(Duration::from_millis(100)),
        }
    };

    let deadline = Instant::now() + DRAIN_GRACE;
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        end_if_interrupted(&mut tree, &forwarding);
        match rx.recv_timeout(left.min(Duration::from_millis(100))) {
            Ok(chunk) => keep(&mut output, &chunk),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    end_if_interrupted(&mut tree, &forwarding);

    Ok(Outcome { status, output })
}

fn end_if_interrupted(tree: &mut DeadlineOwnedProcessTree, forwarding: &Forwarding) {
    let Some(signal) = forwarding.pending() else {
        return;
    };
    let group = tree.group_id();
    interrupt::signal_group(group, signal);
    let until = Instant::now() + INTERRUPT_GRACE;
    while Instant::now() < until {
        let _ = tree.poll();
        if !group_alive(group) {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    tree.kill_group();
    interrupt::end_with(signal);
}

/// The last `lines` lines of `output`, each indented under the check's verdict.
pub fn tail(output: &[u8], lines: usize) -> String {
    let text = String::from_utf8_lossy(output);
    let all: Vec<&str> = text.lines().collect();
    let from = all.len().saturating_sub(lines);
    all[from..]
        .iter()
        .map(|line| format!("  {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn drain(mut pipe: impl Read + Send + 'static, tx: Sender<Vec<u8>>) {
    thread::spawn(move || {
        let mut buf = [0u8; 8192];
        loop {
            match pipe.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if tx.send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
            }
        }
    });
}

fn keep(output: &mut Vec<u8>, chunk: &[u8]) {
    output.extend_from_slice(chunk);
    if output.len() > MAX_KEPT {
        let excess = output.len() - MAX_KEPT;
        output.drain(..excess);
    }
}

#[cfg(test)]
#[path = "capture_tests.rs"]
mod tests;
