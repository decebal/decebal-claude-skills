use super::{run, tail, MAX_KEPT};
use nix::libc;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{self, Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

fn sh(script: &str) -> Command {
    let mut cmd = Command::new("sh");
    cmd.arg("-c").arg(script);
    cmd
}

#[test]
fn output_larger_than_the_pipe_buffer_does_not_block_the_check() {
    let start = Instant::now();
    let outcome = run(
        sh("head -c 2000000 /dev/zero; head -c 2000000 /dev/zero >&2"),
        Duration::from_secs(20),
    )
    .unwrap();
    assert!(outcome.status.is_some_and(|s| s.success()));
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_check_past_its_timeout_is_killed() {
    let mut cmd = Command::new("sleep");
    cmd.arg("30");
    let start = Instant::now();
    let outcome = run(cmd, Duration::from_secs(1)).unwrap();
    assert!(outcome.status.is_none());
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_timeout_kills_what_the_check_spawned() {
    let outcome = run(sh("sleep 31 & echo $!; wait"), Duration::from_secs(1)).unwrap();
    assert!(outcome.status.is_none());
    let pid: u32 = String::from_utf8_lossy(&outcome.output)
        .trim()
        .parse()
        .unwrap();
    assert!(
        gone_within(pid, Duration::from_secs(3)),
        "grandchild {pid} outlived the timeout"
    );
}

#[test]
fn a_grandchild_holding_the_pipe_does_not_hold_the_check() {
    let start = Instant::now();
    let outcome = run(sh("sleep 6 & echo done"), Duration::from_secs(20)).unwrap();
    assert!(outcome.status.is_some_and(|s| s.success()));
    assert!(String::from_utf8_lossy(&outcome.output).contains("done"));
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_failing_check_keeps_its_last_lines() {
    let outcome = run(
        sh("i=1; while [ $i -le 100 ]; do echo line$i; i=$((i+1)); done; exit 3"),
        Duration::from_secs(20),
    )
    .unwrap();
    assert_eq!(outcome.status.and_then(|s| s.code()), Some(3));
    let shown = tail(&outcome.output, 5);
    assert!(shown.contains("  line100"));
    assert!(shown.contains("  line96"));
    assert!(!shown.contains("line95"));
}

#[test]
fn kept_output_is_bounded() {
    let outcome = run(
        sh("head -c 1000000 /dev/zero | tr '\\0' x; echo; echo last"),
        Duration::from_secs(20),
    )
    .unwrap();
    assert!(outcome.output.len() <= MAX_KEPT);
    assert_eq!(tail(&outcome.output, 1), "  last");
}

#[test]
fn a_check_has_no_terminal_and_reads_eof_from_stdin() {
    let start = Instant::now();
    let outcome = run(
        sh("if [ -t 0 ]; then echo stdin-is-a-tty; fi; \
            if (exec 3</dev/tty) 2>/dev/null; then echo has-tty; else echo no-tty; fi; \
            read x; echo read-returned"),
        Duration::from_secs(20),
    )
    .unwrap();
    let text = String::from_utf8_lossy(&outcome.output);
    assert!(text.contains("no-tty"), "{text}");
    assert!(text.contains("read-returned"), "{text}");
    assert!(!text.contains("stdin-is-a-tty"), "{text}");
    assert!(start.elapsed() < Duration::from_secs(5));
}

const HELPER_SCRIPT: &str = "TASK_GATES_TEST_HELPER_SCRIPT";

fn helper_dir(name: &str) -> PathBuf {
    env::temp_dir().join(format!("task-gates-{name}-{}", process::id()))
}

/// Does nothing unless re-executed by `Helper::start`: runs one check through
/// `run` in a process the test can signal.
#[test]
fn helper() {
    let Ok(script) = env::var(HELPER_SCRIPT) else {
        return;
    };
    let _ = run(sh(&script), Duration::from_secs(60));
}

/// A task-gates stand-in running one check, and the pid of a `sleep` the
/// check started in the background and then waits on.
struct Helper {
    child: Child,
    grandchild: u32,
    dir: PathBuf,
}

impl Helper {
    /// `prelude` runs in the check's shell before it starts the grandchild.
    fn start(name: &str, prelude: &str) -> Helper {
        let dir = helper_dir(name);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let pid_file = dir.join("pid");
        let script = format!(
            "{prelude} sleep 34 & echo $! > {}; wait",
            pid_file.display()
        );
        // In a group of its own whose parent is outside it, the group is never
        // orphaned, so the kernel does not discard the SIGTSTP its stop re-raises.
        let mut child = Command::new(env::current_exe().unwrap())
            .args(["--exact", "capture::tests::helper"])
            .env(HELPER_SCRIPT, script)
            .stdout(Stdio::null())
            .process_group(0)
            .spawn()
            .unwrap();

        let deadline = Instant::now() + Duration::from_secs(10);
        let grandchild = loop {
            let written = fs::read_to_string(&pid_file).unwrap_or_default();
            if let Ok(pid) = written.trim().parse::<u32>() {
                break pid;
            }
            if Instant::now() > deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("the check never started");
            }
            thread::sleep(Duration::from_millis(50));
        };
        Helper {
            child,
            grandchild,
            dir,
        }
    }

    fn send(&self, signal: &str) {
        let sent = Command::new("kill")
            .arg(format!("-{signal}"))
            .arg(self.child.id().to_string())
            .status()
            .unwrap();
        assert!(sent.success());
    }

    fn exit_within(&mut self, limit: Duration) -> Option<ExitStatus> {
        let deadline = Instant::now() + limit;
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return Some(status);
            }
            if Instant::now() > deadline {
                return None;
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        force_kill(self.grandchild);
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn pid_alive(pid: u32) -> bool {
    Command::new("kill")
        .arg("-0")
        .arg(pid.to_string())
        .stderr(Stdio::null())
        .status()
        .unwrap()
        .success()
}

/// Killed but not yet reaped by init still answers `kill -0`, hence the wait.
fn gone_within(pid: u32, limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    while pid_alive(pid) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(50));
    }
    !pid_alive(pid)
}

fn force_kill(pid: u32) {
    let _ = Command::new("kill")
        .arg("-KILL")
        .arg(pid.to_string())
        .stderr(Stdio::null())
        .status();
}

fn stopped(pid: u32) -> bool {
    let out = Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().starts_with('T')
}

fn becomes(pid: u32, want_stopped: bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    while stopped(pid) != want_stopped && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(50));
    }
    stopped(pid) == want_stopped
}

fn wait_for_file(path: &Path, limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    while !path.exists() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(50));
    }
    path.exists()
}

fn session_of(pid: u32) -> libc::pid_t {
    // SAFETY: getsid has no memory-safety preconditions.
    unsafe { libc::getsid(libc::pid_t::try_from(pid).unwrap()) }
}

/// The no-terminal test cannot fail where no terminal exists (CI, agent
/// shells); a session of the check's own is what removes the terminal.
#[test]
fn a_check_leads_its_own_session() {
    let helper = Helper::start("session", "");
    let check = session_of(helper.grandchild);
    assert!(check > 0, "getsid failed for the check's grandchild");
    assert_ne!(
        check,
        session_of(helper.child.id()),
        "the check shares task-gates' session, so it shares its terminal"
    );
}

#[test]
fn each_ending_signal_ends_the_check_tree_and_then_task_gates() {
    for (name, number) in [
        ("INT", libc::SIGINT),
        ("QUIT", libc::SIGQUIT),
        ("TERM", libc::SIGTERM),
        ("HUP", libc::SIGHUP),
    ] {
        let mut helper = Helper::start(&format!("end-{name}"), "");
        helper.send(name);
        let status = helper
            .exit_within(Duration::from_secs(10))
            .unwrap_or_else(|| panic!("task-gates did not exit on SIG{name}"));
        assert_eq!(status.signal(), Some(number), "SIG{name}: {status:?}");
        assert!(
            gone_within(helper.grandchild, Duration::from_secs(3)),
            "the check's grandchild outlived SIG{name}"
        );
    }
}

#[test]
fn an_interrupted_check_runs_its_cleanup_before_it_is_killed() {
    let marker = helper_dir("cleanup").join("cleaned");
    let mut helper = Helper::start(
        "cleanup",
        &format!("trap 'echo done > {}; exit 0' INT;", marker.display()),
    );
    helper.send("INT");
    assert!(helper.exit_within(Duration::from_secs(10)).is_some());
    assert!(
        wait_for_file(&marker, Duration::from_secs(1)),
        "the check's INT trap never ran"
    );
}

#[test]
fn a_check_that_ignores_the_signal_is_killed_after_the_grace() {
    let mut helper = Helper::start("ignores", "trap '' INT;");
    let start = Instant::now();
    helper.send("INT");
    let status = helper
        .exit_within(Duration::from_secs(10))
        .expect("task-gates did not exit");
    assert_eq!(status.signal(), Some(libc::SIGINT));
    assert!(
        start.elapsed() >= Duration::from_secs(2),
        "no grace was given"
    );
    assert!(gone_within(helper.grandchild, Duration::from_secs(3)));
}

#[test]
fn ctrl_z_stops_the_check_and_continuing_resumes_it() {
    let mut helper = Helper::start("stop", "");
    helper.send("TSTP");
    assert!(becomes(helper.child.id(), true), "task-gates did not stop");
    assert!(becomes(helper.grandchild, true), "the check kept running");

    helper.send("CONT");
    assert!(
        becomes(helper.grandchild, false),
        "the check stayed stopped"
    );
    assert!(
        becomes(helper.child.id(), false),
        "task-gates stayed stopped"
    );

    helper.send("INT");
    assert!(helper.exit_within(Duration::from_secs(10)).is_some());
    assert!(gone_within(helper.grandchild, Duration::from_secs(3)));
}
