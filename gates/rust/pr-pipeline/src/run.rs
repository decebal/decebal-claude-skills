//! Runs a child process under one deadline. The caller's thread owns the
//! child and kills and reaps it on timeout; reader threads own only the pipes,
//! so a large `gh` payload cannot fill a pipe and stall the child.

use std::fmt;
use std::io::Read;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// The 5-minute ceiling. A longer deadline is clamped to it.
pub const MAX_DEADLINE: Duration = Duration::from_secs(300);
const POLL: Duration = Duration::from_millis(20);

#[derive(Debug)]
pub struct Output {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

#[derive(Debug)]
pub enum RunError {
    Spawn { program: String, reason: String },
    Timeout { program: String, after: Duration },
    Wait { program: String, reason: String },
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::Spawn { program, reason } => {
                write!(f, "{program}: could not start: {reason}")
            }
            RunError::Timeout { program, after } => {
                write!(f, "{program}: killed after {}s", after.as_secs())
            }
            RunError::Wait { program, reason } => write!(f, "{program}: {reason}"),
        }
    }
}

pub fn run(cmd: &mut Command, deadline: Duration) -> Result<Output, RunError> {
    let deadline = deadline.min(MAX_DEADLINE);
    let program = cmd.get_program().to_string_lossy().into_owned();
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| RunError::Spawn {
            program: program.clone(),
            reason: e.to_string(),
        })?;
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());
    let started = Instant::now();

    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() >= deadline => {
                kill_and_reap(&mut child);
                join(stdout);
                join(stderr);
                return Err(RunError::Timeout {
                    program,
                    after: deadline,
                });
            }
            Ok(None) => thread::sleep(POLL),
            Err(e) => {
                kill_and_reap(&mut child);
                return Err(RunError::Wait {
                    program,
                    reason: e.to_string(),
                });
            }
        }
    };
    Ok(Output {
        status,
        stdout: join(stdout),
        stderr: join(stderr),
    })
}

fn drain<R: Read + Send + 'static>(pipe: Option<R>) -> Option<JoinHandle<Vec<u8>>> {
    pipe.map(|mut p| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = p.read_to_end(&mut buf);
            buf
        })
    })
}

fn join(handle: Option<JoinHandle<Vec<u8>>>) -> Vec<u8> {
    handle.and_then(|h| h.join().ok()).unwrap_or_default()
}

fn kill_and_reap(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}
