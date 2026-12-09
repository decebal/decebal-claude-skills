//! A child that carries its own deadline.
//!
//! [`DeadlineOwnedChild::poll`] kills and reaps the child once the deadline has
//! passed. Every other way out of the caller, an early `?` included, reaps it
//! on drop.

use std::io::Result;
use std::process::{ChildStderr, ChildStdin, ChildStdout, Command, ExitStatus};
use std::time::Instant;

use crate::reap_on_drop::ReapOnDrop;

pub enum DeadlinePoll {
    Running,
    Exited(ExitStatus),
    /// The child was still running at the deadline and is now killed and reaped.
    DeadlinePassed,
}

pub struct DeadlineOwnedChild {
    child: ReapOnDrop,
    deadline: Instant,
}

pub fn start_deadline_owned(
    command: &mut Command,
    deadline: Instant,
) -> Result<DeadlineOwnedChild> {
    command.spawn().map(|child| DeadlineOwnedChild {
        child: ReapOnDrop(child),
        deadline,
    })
}

impl DeadlineOwnedChild {
    pub fn take_stdin(&mut self) -> Option<ChildStdin> {
        self.child.0.stdin.take()
    }

    pub fn take_stdout(&mut self) -> Option<ChildStdout> {
        self.child.0.stdout.take()
    }

    pub fn take_stderr(&mut self) -> Option<ChildStderr> {
        self.child.0.stderr.take()
    }

    pub fn poll(&mut self) -> Result<DeadlinePoll> {
        if let Some(status) = self.child.0.try_wait()? {
            return Ok(DeadlinePoll::Exited(status));
        }
        if Instant::now() < self.deadline {
            return Ok(DeadlinePoll::Running);
        }
        self.child.kill_then_wait();
        Ok(DeadlinePoll::DeadlinePassed)
    }

    pub fn kill_then_wait(&mut self) {
        self.child.kill_then_wait();
    }
}

#[cfg(test)]
#[path = "deadline_tests.rs"]
mod tests;
