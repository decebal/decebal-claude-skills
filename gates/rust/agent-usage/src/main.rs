//! agent-usage — inputs for the monthly compute cost exercise.
//!
//!     agent-usage usage   [--days 30] [--until YYYY-MM-DD] [--cap-hours 8]
//!                         [--claude ~/.claude/projects] [--codex ~/.codex/sessions]
//!     agent-usage sample  --out FILE      append one CPU/RAM sample per hc lane
//!     agent-usage samples --in FILE       summarize the samples

mod logs;
mod sample;
mod spawn;
mod stats;
mod timestamp;

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use crate::sample::{parse_ps, summarize_samples, tree_usage, Sample};
use crate::timestamp::{parse_date, SECONDS_PER_DAY};

const SPAWN_TIMEOUT: Duration = Duration::from_secs(20);

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1).cloned())
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from)
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0))
}

fn usage(args: &[String]) -> Result<(), String> {
    let days: i64 = flag(args, "--days").map_or(Ok(30), |d| d.parse().map_err(|_| "bad --days"))?;
    let cap_hours: i64 =
        flag(args, "--cap-hours").map_or(Ok(8), |h| h.parse().map_err(|_| "bad --cap-hours"))?;
    let until = match flag(args, "--until") {
        Some(d) => parse_date(&d).ok_or("bad --until")? * SECONDS_PER_DAY,
        None => now(),
    };
    let since = until - days * SECONDS_PER_DAY;
    let claude =
        flag(args, "--claude").map_or_else(|| home().join(".claude/projects"), PathBuf::from);
    let codex = flag(args, "--codex").map_or_else(|| home().join(".codex/sessions"), PathBuf::from);
    let sessions = logs::sessions(&claude, &codex, since, until);
    let s = stats::summarize(&sessions, cap_hours * 3600);

    println!("Window: {days} days to {until} (epoch s); {} sessions; idle tails capped at {cap_hours} h\n", s.sessions);
    println!("| Measure | Value |\n|---|---|");
    for (kind, hours) in &s.hours {
        println!("| Agent-hours, {} | {hours:.0} |", kind.label());
    }
    println!(
        "| Hours with at least one session running | {:.0} |",
        s.active_minutes as f64 / 60.0
    );
    println!(
        "| Active hours per day, median (UTC days) | {:.1} |",
        s.median_active_hours_per_day
    );
    let [p50, p90, p99, max] = s.concurrency;
    println!(
        "| Concurrent top-level sessions: p50 / p90 / p99 / max | {p50} / {p90} / {p99} / {max} |"
    );
    for (cap, hours) in &s.overflow_hours {
        println!("| Lane-hours above {cap} concurrent | {hours:.0} |");
    }
    Ok(())
}

fn hc_lane_pids() -> Result<Vec<(String, String, u32)>, String> {
    let listing: Value =
        serde_json::from_str(&spawn::stdout_of("hc", &["ls", "--json"], SPAWN_TIMEOUT)?)
            .map_err(|e| format!("hc ls: {e}"))?;
    let mut lanes = Vec::new();
    for t in listing["terminals"].as_array().into_iter().flatten() {
        let (Some(address), Some(agent)) = (t["address"].as_str(), t["agent"].as_str()) else {
            continue;
        };
        if t["state"].as_str() != Some("live") {
            continue;
        }
        let Ok(detail) = spawn::stdout_of("hc", &["get", address, "--json"], SPAWN_TIMEOUT) else {
            continue;
        };
        let pid = serde_json::from_str::<Value>(&detail)
            .ok()
            .and_then(|d| d["pid"].as_u64())
            .and_then(|p| u32::try_from(p).ok());
        if let Some(pid) = pid {
            lanes.push((address.to_string(), agent.to_string(), pid));
        }
    }
    Ok(lanes)
}

fn take_sample(args: &[String]) -> Result<(), String> {
    let out = flag(args, "--out").ok_or("sample needs --out FILE")?;
    let lanes = hc_lane_pids()?;
    let procs = parse_ps(&spawn::stdout_of(
        "ps",
        &["-A", "-o", "pid=,ppid=,%cpu=,rss="],
        SPAWN_TIMEOUT,
    )?);
    let cores: u32 = spawn::stdout_of("sysctl", &["-n", "hw.ncpu"], SPAWN_TIMEOUT)?
        .trim()
        .parse()
        .map_err(|_| "hw.ncpu")?;
    let load1: f64 = spawn::stdout_of("sysctl", &["-n", "vm.loadavg"], SPAWN_TIMEOUT)?
        .trim_matches(|c: char| c == '{' || c == '}' || c.is_whitespace())
        .split_whitespace()
        .next()
        .and_then(|l| l.parse().ok())
        .ok_or("vm.loadavg")?;
    let lanes: Vec<Value> = lanes
        .iter()
        .map(|(address, agent, pid)| {
            let u = tree_usage(&procs, *pid);
            json!({"address": address, "agent": agent, "cpu_pct": u.cpu_pct, "rss_kb": u.rss_kb, "procs": u.procs})
        })
        .collect();
    let line = json!({"ts": now(), "cores": cores, "load1": load1, "lanes": lanes});
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&out)
        .map_err(|e| format!("{out}: {e}"))?;
    writeln!(file, "{line}").map_err(|e| format!("{out}: {e}"))
}

fn summarize(args: &[String]) -> Result<(), String> {
    let input = flag(args, "--in").ok_or("samples needs --in FILE")?;
    let text = fs::read_to_string(&input).map_err(|e| format!("{input}: {e}"))?;
    let samples: Vec<Sample> = text
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .map(|v| Sample {
            cores: v["cores"]
                .as_u64()
                .and_then(|c| u32::try_from(c).ok())
                .unwrap_or(1),
            load1: v["load1"].as_f64().unwrap_or(0.0),
            lanes: v["lanes"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|l| {
                    (
                        l["cpu_pct"].as_f64().unwrap_or(0.0),
                        l["rss_kb"].as_u64().unwrap_or(0),
                    )
                })
                .collect(),
        })
        .collect();
    let s = summarize_samples(&samples);
    let row =
        |name: &str, v: [f64; 3]| println!("| {name} | {:.2} | {:.2} | {:.2} |", v[0], v[1], v[2]);
    println!(
        "{} samples\n\n| Measure | p50 | p90 | max |\n|---|---|---|---|",
        s.samples
    );
    row("Live lanes", s.lanes);
    row("Cores used by all lanes", s.lane_cores);
    row("RAM used by all lanes (GiB)", s.lane_ram_gib);
    row("CPU % per lane", s.per_lane_cpu_pct);
    row("RAM per lane (GiB)", s.per_lane_ram_gib);
    row("Machine load per core", s.load_per_core);
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("usage") => usage(&args),
        Some("sample") => take_sample(&args),
        Some("samples") => summarize(&args),
        _ => Err("usage: agent-usage usage|sample --out FILE|samples --in FILE".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("agent-usage: {e}");
            ExitCode::FAILURE
        }
    }
}
