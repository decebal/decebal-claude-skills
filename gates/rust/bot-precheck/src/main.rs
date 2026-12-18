//! Usage: bot-precheck <name> [--timeout <secs>] [--settle <secs>] [--tries <n>] -- <command> [args...]
//!        bot-precheck ack <name>
//!
//! Runs the command and compares its stdout with the output the last bot run
//! acknowledged, saved under `$XDG_STATE_HOME/bot-precheck/<name>` (default
//! `~/.local/state/bot-precheck`). Exit 0: the output changed, stayed the same
//! for `--settle` seconds and has not yet been let through `--tries` times, so an
//! Orca precheck lets the run go ahead; the output is saved as `<name>.out`.
//! Exit 1: unchanged, empty, settling or given up. Exit 2: the command failed or
//! timed out; nothing is saved, so the next check tries again.
//!
//! The bot ends a successful run with `bot-precheck ack <name>`; until then the
//! change is retried on every check, up to `--tries` runs.

mod state;

use std::io::Read;
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use owned_process::{start_deadline_owned_process_tree, DeadlinePoll};

use state::Verdict;

const DEFAULT_TIMEOUT_SECS: u64 = 45;
const DEFAULT_TRIES: u32 = 3;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("bot-precheck: {e}");
            ExitCode::from(2)
        }
    }
}

fn state_dir() -> Result<std::path::PathBuf, String> {
    let home = std::env::var("HOME").map_err(|_| "HOME is not set")?;
    let xdg = std::env::var("XDG_STATE_HOME").ok();
    Ok(state::state_dir(xdg.as_deref(), &home))
}

fn check_name(name: &str) -> Result<(), String> {
    if name.contains('/') || name.starts_with('.') || name.is_empty() {
        return Err(format!("{name}: a name is one plain file name"));
    }
    Ok(())
}

fn number<T: std::str::FromStr>(opts: &[String], flag: &str, default: T) -> Result<T, String> {
    match opts.iter().position(|a| a == flag) {
        Some(i) => opts
            .get(i + 1)
            .and_then(|s| s.parse().ok())
            .ok_or(format!("{flag} takes a number")),
        None => Ok(default),
    }
}

fn run(args: &[String]) -> Result<u8, String> {
    if let [cmd, name] = args {
        if cmd == "ack" {
            check_name(name)?;
            let acked = state::ack(&state_dir()?, name).map_err(|e| format!("ack: {e}"))?;
            if acked {
                println!("acked: {name}");
                return Ok(0);
            }
            eprintln!("bot-precheck: {name}: nothing pending");
            return Ok(1);
        }
    }
    let sep = args
        .iter()
        .position(|a| a == "--")
        .ok_or("usage: bot-precheck <name> [--timeout <secs>] [--settle <secs>] [--tries <n>] -- <command> [args...] | bot-precheck ack <name>")?;
    let (opts, cmd) = (&args[..sep], &args[sep + 1..]);
    let name = opts.first().ok_or("missing <name>")?;
    check_name(name)?;
    let timeout = number(opts, "--timeout", DEFAULT_TIMEOUT_SECS)?;
    let policy = state::Policy {
        settle_secs: number(opts, "--settle", 0)?,
        tries: number(opts, "--tries", DEFAULT_TRIES)?,
    };
    let (program, rest) = cmd.split_first().ok_or("missing command")?;

    let out = stdout_of(program, rest, Duration::from_secs(timeout))?;
    let dir = state_dir()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| format!("clock: {e}"))?
        .as_secs();
    match state::record(&dir, name, &out, now, policy).map_err(|e| format!("save state: {e}"))? {
        Verdict::Changed => {
            println!("changed: {}", state::output_path(&dir, name).display());
            Ok(0)
        }
        Verdict::GaveUp => {
            println!("gave up: let through {} times without an ack", policy.tries);
            Ok(1)
        }
        Verdict::Settling => {
            println!("settling: changed less than {}s ago", policy.settle_secs);
            Ok(1)
        }
        Verdict::Unchanged | Verdict::Empty => Ok(1),
    }
}

/// The command runs as its own process group, so a `sh -c` pipeline that hits
/// the deadline dies whole instead of leaving its children behind.
fn stdout_of(program: &str, args: &[String], timeout: Duration) -> Result<Vec<u8>, String> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    let mut child = start_deadline_owned_process_tree(command, Instant::now() + timeout)
        .map_err(|e| format!("{program}: {e}"))?;
    let mut pipe = child.take_stdout().ok_or("no stdout pipe")?;
    // The reader ends when the pipe closes, which a kill of the group guarantees.
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        pipe.read_to_end(&mut buf).map(|_| buf)
    });
    loop {
        match child.poll().map_err(|e| format!("{program}: {e}"))? {
            DeadlinePoll::Running => std::thread::sleep(Duration::from_millis(50)),
            DeadlinePoll::DeadlinePassed => {
                return Err(format!("{program}: no exit within {timeout:?}"))
            }
            DeadlinePoll::Exited(status) => {
                let out = reader
                    .join()
                    .map_err(|_| "reader thread panicked")?
                    .map_err(|e| format!("{program}: {e}"))?;
                return if status.success() {
                    Ok(out)
                } else {
                    Err(format!("{program} exited {status}"))
                };
            }
        }
    }
}
