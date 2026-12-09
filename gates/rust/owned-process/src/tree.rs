//! A child and everything it starts, owned as one unit.
//!
//! A launcher such as `cargo` or `npx` starts the real program as its own
//! child, so killing the launcher's pid alone leaves that program running. The
//! command is started as the leader of its own process group (unix) or inside
//! a job object (windows) so a kill reaches the whole tree.
//!
//! In its own group the tree no longer receives the terminal's Ctrl-C: the
//! owner has to forward it, or the tree outlives an interrupted owner.

use std::io::Result;
use std::process::{ChildStderr, ChildStdout, Command};
use std::time::Instant;

use process_wrap::std::{ChildWrapper, CommandWrap};

use crate::deadline::DeadlinePoll;

/// A process tree that carries its own deadline. A tree that exits on its own
/// is left alone, so whatever it left running in the background survives; only
/// a tree still running at the deadline or when the handle drops is killed.
pub struct DeadlineOwnedProcessTree {
    child: Box<dyn ChildWrapper>,
    deadline: Instant,
    reaped: bool,
}

pub fn start_deadline_owned_process_tree(
    command: Command,
    deadline: Instant,
) -> Result<DeadlineOwnedProcessTree> {
    let mut wrapped = CommandWrap::from(command);
    #[cfg(unix)]
    wrapped.wrap(process_wrap::std::ProcessGroup::leader());
    // process-wrap's std job object does not set
    // JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, so the tree outlives an owner that
    // crashes. A caller that needs that brings its own wrapper through
    // `start_deadline_owned_wrapped`.
    #[cfg(windows)]
    wrapped.wrap(process_wrap::std::JobObject);
    start_deadline_owned_wrapped(wrapped, deadline)
}

/// Starts a command the caller already wrapped, for a tree boundary this crate
/// does not provide. The wrapper decides what `kill_group` reaches.
pub fn start_deadline_owned_wrapped(
    mut wrapped: CommandWrap,
    deadline: Instant,
) -> Result<DeadlineOwnedProcessTree> {
    wrapped.spawn().map(|child| DeadlineOwnedProcessTree {
        child,
        deadline,
        reaped: false,
    })
}

impl DeadlineOwnedProcessTree {
    pub fn take_stdout(&mut self) -> Option<ChildStdout> {
        self.child.stdout().take()
    }

    pub fn take_stderr(&mut self) -> Option<ChildStderr> {
        self.child.stderr().take()
    }

    pub fn poll(&mut self) -> Result<DeadlinePoll> {
        if let Some(status) = self.child.try_wait()? {
            self.reaped = true;
            return Ok(DeadlinePoll::Exited(status));
        }
        if Instant::now() < self.deadline {
            return Ok(DeadlinePoll::Running);
        }
        self.kill_then_wait();
        Ok(DeadlinePoll::DeadlinePassed)
    }

    pub fn kill_then_wait(&mut self) {
        if self.reaped {
            return;
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.reaped = true;
    }

    /// The leader's pid, which is also the process group id.
    pub fn group_id(&self) -> u32 {
        self.child.id()
    }

    /// Kills every member of the group, including one that outlived a leader
    /// which had already exited. Signals the group even when the leader is
    /// reaped, since its members may still hold the pipes.
    pub fn kill_group(&mut self) {
        let _ = self.child.start_kill();
        let _ = self.child.wait();
        self.reaped = true;
    }
}

impl Drop for DeadlineOwnedProcessTree {
    fn drop(&mut self) {
        self.kill_then_wait();
    }
}

#[cfg(all(test, unix))]
#[path = "tree_tests.rs"]
mod tests;
