#![cfg(unix)]

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::{start_deadline_owned, DeadlinePoll};
use crate::test_support::pid_alive;

fn sleeping_child() -> Command {
    let mut command = Command::new("/bin/sleep");
    command
        .arg("30")
        .stdin(Stdio::null())
        .stdout(Stdio::piped());
    command
}

fn far_deadline() -> Instant {
    Instant::now() + Duration::from_secs(60)
}

#[test]
fn kill_then_wait_reaps_before_returning() {
    let mut child = start_deadline_owned(&mut sleeping_child(), far_deadline()).expect("start");
    let pid = child.child.0.id();
    child.kill_then_wait();
    assert!(
        !pid_alive(pid),
        "kill -0 succeeds on a zombie, so this proves the reap"
    );
    assert!(matches!(
        child.poll().expect("cached status"),
        DeadlinePoll::Exited(_)
    ));
}

#[test]
fn polling_before_the_deadline_leaves_the_child_running() {
    let mut child = start_deadline_owned(&mut sleeping_child(), far_deadline()).expect("start");
    let pid = child.child.0.id();
    assert!(matches!(child.poll().expect("poll"), DeadlinePoll::Running));
    assert!(pid_alive(pid));
}

#[test]
fn polling_past_the_deadline_kills_and_reaps() {
    let mut child = start_deadline_owned(&mut sleeping_child(), Instant::now()).expect("start");
    let pid = child.child.0.id();
    assert!(matches!(
        child.poll().expect("poll"),
        DeadlinePoll::DeadlinePassed
    ));
    assert!(!pid_alive(pid), "the deadline must reap the child");
}

#[test]
fn dropping_a_live_child_reaps_it() {
    let child = start_deadline_owned(&mut sleeping_child(), far_deadline()).expect("start");
    let pid = child.child.0.id();
    drop(child);
    assert!(!pid_alive(pid), "an early return must not leak the child");
}

#[test]
fn pipes_are_taken_once() {
    let mut child = start_deadline_owned(&mut sleeping_child(), far_deadline()).expect("start");
    assert!(child.take_stdout().is_some());
    assert!(child.take_stdout().is_none());
    assert!(child.take_stderr().is_none(), "stderr was not piped");
}

#[test]
fn a_binary_that_does_not_exist_is_an_error() {
    let mut command = Command::new("/nonexistent/no-such-binary");
    assert!(start_deadline_owned(&mut command, far_deadline()).is_err());
}
