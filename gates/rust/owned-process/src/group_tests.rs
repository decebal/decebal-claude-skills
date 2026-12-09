use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::{group_alive, kill_group, process_alive};
use crate::start_deadline_owned_process_tree;
use crate::test_support::{pid_alive, pid_gone_blocking};

#[test]
fn killing_a_group_kills_a_member_that_outlived_its_leader() {
    let mut command = Command::new("sh");
    command
        .args(["-c", "sleep 30 & echo $!; exit 0"])
        .stdout(Stdio::piped());
    let mut tree =
        start_deadline_owned_process_tree(command, Instant::now() + Duration::from_secs(60))
            .expect("start the launcher");
    let stdout = tree.take_stdout().expect("launcher stdout");
    let mut line = String::new();
    BufReader::new(stdout)
        .read_line(&mut line)
        .expect("read the grandchild pid");
    let grandchild: u32 = line.trim().parse().expect("a pid");
    assert!(pid_alive(grandchild), "the grandchild started");
    assert!(group_alive(tree.group_id()), "the group is alive");

    tree.kill_group();

    assert!(
        pid_gone_blocking(grandchild, Duration::from_secs(5)),
        "the grandchild survived kill_group"
    );
}

#[test]
fn a_pid_that_does_not_exist_is_not_alive_and_kills_nothing() {
    assert!(!process_alive(0));
    assert!(!kill_group(0));
    assert!(!process_alive(u32::MAX));
}
