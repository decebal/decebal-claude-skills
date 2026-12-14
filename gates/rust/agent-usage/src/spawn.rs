//! Runs a short external command under a deadline and returns its stdout.

use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use owned_process::{start_deadline_owned, DeadlinePoll};

pub fn stdout_of(program: &str, args: &[&str], timeout: Duration) -> Result<String, String> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = start_deadline_owned(&mut command, Instant::now() + timeout)
        .map_err(|e| format!("{program}: {e}"))?;
    let mut pipe = child.take_stdout().ok_or("no stdout pipe")?;
    // The reader thread ends when the pipe closes, which a kill guarantees.
    let reader = thread::spawn(move || {
        let mut text = String::new();
        pipe.read_to_string(&mut text).map(|_| text)
    });
    loop {
        match child.poll().map_err(|e| format!("{program}: {e}"))? {
            DeadlinePoll::Running => thread::sleep(Duration::from_millis(20)),
            DeadlinePoll::DeadlinePassed => {
                return Err(format!("{program}: no exit within {timeout:?}"))
            }
            DeadlinePoll::Exited(status) => {
                let text = reader
                    .join()
                    .map_err(|_| "reader thread panicked")?
                    .map_err(|e| format!("{program}: {e}"))?;
                return if status.success() {
                    Ok(text)
                } else {
                    Err(format!("{program} {}: {status}", args.join(" ")))
                };
            }
        }
    }
}
