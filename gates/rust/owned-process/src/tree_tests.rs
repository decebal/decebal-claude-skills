use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::start_deadline_owned_process_tree;
use crate::deadline::DeadlinePoll;
use crate::test_support::{force_kill, pid_alive, pid_gone_blocking};

const LAUNCHER_WAITS_ON_ITS_CHILD: &str = "sleep 30 & echo $!; wait";

fn far_deadline() -> Instant {
    Instant::now() + Duration::from_secs(60)
}

fn grandchild_pid(stdout: std::process::ChildStdout) -> u32 {
    let mut line = String::new();
    BufReader::new(stdout)
        .read_line(&mut line)
        .expect("read the pid line");
    line.trim().parse().expect("a pid")
}

fn tree_command(script: &str) -> Command {
    let mut cmd = Command::new("sh");
    cmd.args(["-c", script]).stdout(Stdio::piped());
    cmd
}

#[test]
fn the_deadline_owner_kills_the_whole_tree() {
    let mut tree = start_deadline_owned_process_tree(
        tree_command(LAUNCHER_WAITS_ON_ITS_CHILD),
        far_deadline(),
    )
    .expect("start");
    let grandchild = grandchild_pid(tree.take_stdout().expect("stdout"));
    assert!(pid_alive(grandchild));

    tree.kill_then_wait();

    assert!(
        pid_gone_blocking(grandchild, Duration::from_secs(5)),
        "the grandchild {grandchild} outlived the group kill"
    );
}

#[test]
fn polling_past_the_deadline_kills_the_whole_tree() {
    let mut tree = start_deadline_owned_process_tree(
        tree_command(LAUNCHER_WAITS_ON_ITS_CHILD),
        Instant::now() + Duration::from_secs(5),
    )
    .expect("start");
    let grandchild = grandchild_pid(tree.take_stdout().expect("stdout"));
    tree.deadline = Instant::now();

    assert!(matches!(
        tree.poll().expect("poll"),
        DeadlinePoll::DeadlinePassed
    ));

    assert!(
        pid_gone_blocking(grandchild, Duration::from_secs(5)),
        "the grandchild {grandchild} outlived the deadline"
    );
}

#[test]
fn dropping_a_running_tree_kills_it() {
    let mut tree = start_deadline_owned_process_tree(
        tree_command(LAUNCHER_WAITS_ON_ITS_CHILD),
        far_deadline(),
    )
    .expect("start");
    let grandchild = grandchild_pid(tree.take_stdout().expect("stdout"));

    drop(tree);

    assert!(pid_gone_blocking(grandchild, Duration::from_secs(5)));
}

#[test]
fn a_tree_that_exited_on_its_own_keeps_its_background_work() {
    let mut tree =
        start_deadline_owned_process_tree(tree_command("sleep 30 & echo $!"), far_deadline())
            .expect("start");
    let grandchild = grandchild_pid(tree.take_stdout().expect("stdout"));

    let wait_until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < wait_until && matches!(tree.poll().expect("poll"), DeadlinePoll::Running)
    {
        std::hint::spin_loop();
    }
    assert!(tree.reaped, "the launcher exited");
    drop(tree);

    assert!(pid_alive(grandchild), "a finished tree must not be killed");
    force_kill(grandchild);
}
