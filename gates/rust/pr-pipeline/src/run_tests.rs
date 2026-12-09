#![cfg(unix)]

use std::process::Command;
use std::time::{Duration, Instant};

use crate::run::{run, RunError};

#[test]
fn output_and_status_come_back() {
    let out = run(
        Command::new("sh").args(["-c", "echo out; echo err >&2; exit 3"]),
        Duration::from_secs(5),
    )
    .unwrap();
    assert_eq!(out.status.code(), Some(3));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "out\n");
    assert_eq!(String::from_utf8_lossy(&out.stderr), "err\n");
}

#[test]
fn a_child_past_its_deadline_is_killed_not_waited_on() {
    let started = Instant::now();
    let err = run(Command::new("sleep").arg("30"), Duration::from_millis(200)).unwrap_err();
    assert!(matches!(err, RunError::Timeout { .. }), "{err}");
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn output_larger_than_a_pipe_buffer_does_not_stall_the_child() {
    let out = run(
        Command::new("sh").args(["-c", "head -c 1048576 /dev/zero"]),
        Duration::from_secs(10),
    )
    .unwrap();
    assert_eq!(out.stdout.len(), 1_048_576);
}

#[test]
fn a_missing_program_is_a_spawn_error() {
    let err = run(
        &mut Command::new("pr-pipeline-no-such-program"),
        Duration::from_secs(1),
    )
    .unwrap_err();
    assert!(matches!(err, RunError::Spawn { .. }), "{err}");
}
