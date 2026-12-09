//! Run many `gh api` calls with bounded concurrency and ONE deadline for all of
//! them. Each child is owned and polled by the thread that holds the deadline,
//! writes stdout to a file (a large JSON page would fill a pipe and stall the
//! child), and is killed and reaped when the deadline passes. A result lands
//! in its cache path only once the child exits successfully.

use std::collections::VecDeque;
use std::fs::{self, File};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_millis(20);

pub struct Request {
    pub args: Vec<String>,
    pub out: PathBuf,
}

#[derive(Default)]
pub struct Outcome {
    pub done: usize,
    pub failed: Vec<String>,
    pub not_run: usize,
}

impl Outcome {
    pub fn complete(&self) -> bool {
        self.failed.is_empty() && self.not_run == 0
    }
}

struct Running {
    child: Child,
    part: PathBuf,
    err: PathBuf,
    out: PathBuf,
}

pub fn run_all(requests: Vec<Request>, parallel: usize, deadline: Instant) -> Outcome {
    let mut queue: VecDeque<Request> = requests.into();
    let mut running: Vec<Running> = Vec::new();
    let mut outcome = Outcome::default();
    loop {
        if Instant::now() >= deadline {
            outcome.not_run += queue.len() + running.len();
            for mut job in running {
                let _ = job.child.kill();
                let _ = job.child.wait();
                let _ = fs::remove_file(&job.part);
                let _ = fs::remove_file(&job.err);
            }
            return outcome;
        }
        while running.len() < parallel.max(1) {
            let Some(request) = queue.pop_front() else {
                break;
            };
            match spawn(request) {
                Ok(job) => running.push(job),
                Err(error) => outcome.failed.push(error),
            }
        }
        if running.is_empty() {
            return outcome;
        }
        let mut still = Vec::with_capacity(running.len());
        for mut job in running {
            match job.child.try_wait() {
                Ok(None) => still.push(job),
                Ok(Some(status)) => {
                    if status.success() && fs::rename(&job.part, &job.out).is_ok() {
                        outcome.done += 1;
                    } else {
                        let reason = fs::read_to_string(&job.err).unwrap_or_default();
                        outcome
                            .failed
                            .push(format!("{}: {}", job.out.display(), reason.trim()));
                        let _ = fs::remove_file(&job.part);
                    }
                    let _ = fs::remove_file(&job.err);
                }
                Err(error) => {
                    let _ = job.child.kill();
                    let _ = job.child.wait();
                    outcome
                        .failed
                        .push(format!("{}: {error}", job.out.display()));
                }
            }
        }
        running = still;
        thread::sleep(POLL);
    }
}

fn spawn(request: Request) -> Result<Running, String> {
    let part = request.out.with_extension("part");
    let err = request.out.with_extension("err");
    let stdout = File::create(&part).map_err(|error| format!("{}: {error}", part.display()))?;
    let stderr = File::create(&err).map_err(|error| format!("{}: {error}", err.display()))?;
    let child = match Command::new("gh")
        .args(&request.args)
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(stderr)
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            let _ = fs::remove_file(&part);
            let _ = fs::remove_file(&err);
            return Err(format!("cannot run gh: {error}"));
        }
    };
    Ok(Running {
        child,
        part,
        err,
        out: request.out,
    })
}
