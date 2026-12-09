//! Attribute a repository's GitHub Actions billed minutes to workflows, events
//! and jobs, and check the total against GitHub's billing usage report.
//!
//! ```text
//! ci-usage [--config gates.toml] [--repo owner/name] [--since 2026-09-01]
//!          [--until 2026-09-30] [--parallel 12] [--deadline-secs 280] [--top 25]
//!          [--cache-dir DIR]
//! ```
//!
//! `--repo` and `--cache-dir` default to `[ci-usage] repo` and `cache_dir`.
//!
//! Completed runs never change, so each run's jobs are cached; a run that hits
//! the deadline exits 2 with partial tables, and the next invocation resumes.

mod bill;
mod billing;
mod fetch;
mod report;
mod time;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::str::FromStr;
use std::time::{Duration, Instant};

use bill::{Job, Run};
use fetch::Request;
use gates_config::Config;
use time::{format_date, parse_date, today};

const RUN_FIELDS: &str = ".workflow_runs[] | {id, name, event, head_branch, status, run_attempt}";
const JOB_FIELDS: &str =
    ".jobs[] | {name, labels, started_at, completed_at, conclusion, steps: (.steps | length)}";

struct Args {
    repo: String,
    since: i64,
    until: i64,
    parallel: usize,
    deadline: Duration,
    top: usize,
    cache: PathBuf,
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(2),
        Err(error) => {
            eprintln!("ci-usage: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<bool, String> {
    let args = parse_args(env::args().skip(1))?;
    let (org, name) = args
        .repo
        .split_once('/')
        .ok_or("--repo must be owner/name")?;
    let cache = args.cache.join(args.repo.replace('/', "__"));
    fs::create_dir_all(&cache).map_err(|error| format!("{}: {error}", cache.display()))?;
    let deadline = Instant::now() + args.deadline;
    let today = today();

    let requests: Vec<Request> = (args.since..=args.until)
        .filter(|day| *day >= today || !runs_path(&cache, *day).exists())
        .map(|day| Request {
            args: vec![
                "api".into(),
                "--paginate".into(),
                format!(
                    "repos/{}/actions/runs?created={}&per_page=100",
                    args.repo,
                    format_date(day)
                ),
                "--jq".into(),
                RUN_FIELDS.into(),
            ],
            out: runs_path(&cache, day),
        })
        .collect();
    let listed = fetch::run_all(requests, args.parallel, deadline);
    let billing_calls = fetch::run_all(
        billing::requests(org, name, args.since, args.until, &cache),
        args.parallel,
        deadline,
    );

    let runs = read_runs(&cache, args.since, args.until);
    let job_requests: Vec<Request> = runs
        .iter()
        .filter(|run| run.status == "completed" && !jobs_path(&cache, run).exists())
        .map(|run| Request {
            args: vec![
                "api".into(),
                "--paginate".into(),
                format!(
                    "repos/{}/actions/runs/{}/jobs?filter=all&per_page=100",
                    args.repo, run.id
                ),
                "--jq".into(),
                JOB_FIELDS.into(),
            ],
            out: jobs_path(&cache, run),
        })
        .collect();
    let fetched = fetch::run_all(job_requests, args.parallel, deadline);

    let pairs: Vec<(Run, Option<Vec<Job>>)> = runs
        .into_iter()
        .map(|run| {
            let jobs = read_ndjson::<Job>(&jobs_path(&cache, &run));
            (run, jobs)
        })
        .collect();
    let usage = report::tally(&pairs);
    let billed = billing::read(args.since, args.until, &cache);
    print!(
        "{}",
        report::render(&args.repo, args.since, args.until, &usage, &billed, args.top)
    );

    for failure in &billing_calls.failed {
        eprintln!("ci-usage: billing usage not read: {failure}");
    }
    for outcome in [&listed, &fetched] {
        for failure in outcome.failed.iter().take(5) {
            eprintln!("ci-usage: failed: {failure}");
        }
        if outcome.not_run > 0 {
            eprintln!(
                "ci-usage: deadline reached with {} calls not run; run again to resume from the cache",
                outcome.not_run
            );
        }
    }
    Ok(listed.complete() && fetched.complete() && usage.runs_without_jobs == 0)
}

fn runs_path(cache: &Path, day: i64) -> PathBuf {
    cache.join(format!("runs-{}.ndjson", format_date(day)))
}

fn jobs_path(cache: &Path, run: &Run) -> PathBuf {
    cache.join(format!("jobs-{}-{}.ndjson", run.id, run.run_attempt))
}

fn read_runs(cache: &Path, since: i64, until: i64) -> Vec<Run> {
    let mut runs: Vec<Run> = (since..=until)
        .filter_map(|day| read_ndjson::<Run>(&runs_path(cache, day)))
        .flatten()
        .collect();
    runs.sort_by_key(|run| run.id);
    runs.dedup_by_key(|run| run.id);
    runs
}

fn read_ndjson<T: serde::de::DeserializeOwned>(path: &Path) -> Option<Vec<T>> {
    let text = fs::read_to_string(path).ok()?;
    Some(
        text.lines()
            .filter(|line| !line.trim().is_empty())
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect(),
    )
}

fn parse_args(mut raw: impl Iterator<Item = String>) -> Result<Args, String> {
    let until_default = today();
    let mut args = Args {
        repo: String::new(),
        since: until_default - 29,
        until: until_default,
        parallel: 12,
        deadline: Duration::from_secs(280),
        top: 25,
        cache: PathBuf::new(),
    };
    let mut since = None;
    let mut repo = None;
    let mut cache = None;
    let mut config_path = "gates.toml".to_owned();
    while let Some(flag) = raw.next() {
        let mut value = || raw.next().ok_or(format!("{flag} needs a value"));
        match flag.as_str() {
            "--config" => config_path = value()?,
            "--repo" => repo = Some(value()?),
            "--since" => since = Some(date(&value()?)?),
            "--until" => args.until = date(&value()?)?,
            "--parallel" => args.parallel = number(&value()?)?,
            "--deadline-secs" => args.deadline = Duration::from_secs(number(&value()?)?),
            "--top" => args.top = number(&value()?)?,
            "--cache-dir" => cache = Some(PathBuf::from(value()?)),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    let config = Config::read(&config_path)
        .map_err(|e| format!("{config_path}: {e}"))?
        .unwrap_or_default();
    args.repo = repo
        .or_else(|| config.string("ci-usage.repo").map(str::to_owned))
        .unwrap_or_default();
    args.cache = cache
        .or_else(|| config.string("ci-usage.cache_dir").map(PathBuf::from))
        .unwrap_or_else(default_cache);
    args.since = since.unwrap_or(args.until - 29);
    let valid = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    match args.repo.split_once('/') {
        Some((owner, name)) if valid(owner) && valid(name) => {}
        _ => return Err("--repo owner/name is required".into()),
    }
    if args.since > args.until {
        return Err("--since is after --until".into());
    }
    if args.deadline > Duration::from_secs(290) {
        return Err(
            "--deadline-secs is capped at 290: no command here may run five minutes".into(),
        );
    }
    Ok(args)
}

fn date(text: &str) -> Result<i64, String> {
    parse_date(text).ok_or(format!("{text} is not YYYY-MM-DD"))
}

fn number<T: FromStr>(text: &str) -> Result<T, String> {
    text.parse().map_err(|_| format!("{text} is not a number"))
}

fn default_cache() -> PathBuf {
    env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))
        .unwrap_or_else(env::temp_dir)
        .join("ci-usage")
}
