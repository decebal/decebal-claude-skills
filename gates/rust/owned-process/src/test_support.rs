//! `kill -0` still succeeds on a zombie, so its failure proves a process was
//! reaped as well as killed.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub(crate) fn pid_alive(pid: u32) -> bool {
    Command::new("/bin/kill")
        .args(["-0", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

pub(crate) fn force_kill(pid: u32) {
    let _ = Command::new("/bin/kill")
        .args(["-9", &pid.to_string()])
        .stderr(Stdio::null())
        .status();
}

/// Each probe forks, so the loop paces itself without a sleep.
pub(crate) fn pid_gone_blocking(pid: u32, limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    while Instant::now() < deadline {
        if !pid_alive(pid) {
            return true;
        }
    }
    !pid_alive(pid)
}
