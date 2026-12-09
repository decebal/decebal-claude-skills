//! Signals to a process group by its id, and whether a recorded pid still
//! exists. A pid written to a journal or a lock file can outlive the process it
//! named, so both answer only for the moment they run.

#[cfg(unix)]
use nix::errno::Errno;
#[cfg(unix)]
use nix::sys::signal::{kill, killpg, Signal};
#[cfg(unix)]
use nix::unistd::Pid;

/// Whether a process with this pid exists. `EPERM` means it exists under another user.
#[cfg(unix)]
pub fn process_alive(pid: u32) -> bool {
    let Some(pid) = positive_pid(pid) else {
        return false;
    };
    matches!(kill(pid, None), Ok(()) | Err(Errno::EPERM))
}

/// Whether any process still belongs to the group `pgid`.
#[cfg(unix)]
pub fn group_alive(pgid: u32) -> bool {
    let Some(pgid) = positive_pid(pgid) else {
        return false;
    };
    matches!(killpg(pgid, None), Ok(()) | Err(Errno::EPERM))
}

/// Kills every process in the group `pgid`. Returns whether the group existed.
#[cfg(unix)]
pub fn kill_group(pgid: u32) -> bool {
    let Some(pgid) = positive_pid(pgid) else {
        return false;
    };
    killpg(pgid, Signal::SIGKILL).is_ok()
}

/// A pid of 0 or above `i32::MAX` names a process group or nothing at all.
#[cfg(unix)]
fn positive_pid(pid: u32) -> Option<Pid> {
    i32::try_from(pid)
        .ok()
        .filter(|raw| *raw > 0)
        .map(Pid::from_raw)
}

#[cfg(not(unix))]
pub fn process_alive(_pid: u32) -> bool {
    false
}

#[cfg(not(unix))]
pub fn group_alive(_pgid: u32) -> bool {
    false
}

#[cfg(not(unix))]
pub fn kill_group(_pgid: u32) -> bool {
    false
}

#[cfg(all(test, unix))]
#[path = "group_tests.rs"]
mod tests;
