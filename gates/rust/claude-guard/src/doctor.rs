//! `claude-guard doctor`: does every hook that calls this binary name a guard
//! this build has?
//!
//! A hook registered for a newer build, or one from another branch, reaches
//! `main`'s unknown-subcommand path on every firing. This finds that before a
//! session does, and says which build is installed and where cargo thinks it
//! came from.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// One registered hook that calls a claude-guard subcommand.
#[derive(Debug, PartialEq, Eq)]
pub struct Registered {
    pub event: String,
    pub matcher: String,
    pub subcommand: String,
}

/// Every hook in a settings document whose executable is `claude-guard`.
pub fn registered(settings: &Value) -> Vec<Registered> {
    let mut out = Vec::new();
    let Some(events) = settings.get("hooks").and_then(Value::as_object) else {
        return out;
    };
    for (event, groups) in events {
        for group in groups.as_array().into_iter().flatten() {
            let matcher = group.get("matcher").and_then(Value::as_str).unwrap_or("");
            let commands = group
                .get("hooks")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|h| h.get("command").and_then(Value::as_str));
            for command in commands {
                let mut words = command.split_whitespace();
                let exe = words.next().unwrap_or("").rsplit('/').next().unwrap_or("");
                if exe != "claude-guard" {
                    continue;
                }
                out.push(Registered {
                    event: event.clone(),
                    matcher: matcher.to_string(),
                    subcommand: words.next().unwrap_or("").to_string(),
                });
            }
        }
    }
    out
}

/// The registered hooks whose subcommand this build does not have.
pub fn unsupported<'a>(hooks: &'a [Registered], guards: &[&str]) -> Vec<&'a Registered> {
    hooks
        .iter()
        .filter(|h| !guards.contains(&h.subcommand.as_str()))
        .collect()
}

/// The source path `cargo install` recorded for claude-guard, if any.
pub fn recorded_source(crates2: &Value) -> Option<String> {
    let installs = crates2.get("installs")?.as_object()?;
    installs.keys().find_map(|key| {
        let rest = key.strip_prefix("claude-guard ")?;
        let inner = rest.split_once('(')?.1.strip_suffix(')')?;
        Some(
            inner
                .strip_prefix("path+file://")
                .unwrap_or(inner)
                .to_string(),
        )
    })
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

pub fn run(guards: &[&str]) -> ExitCode {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        eprintln!("claude-guard doctor: HOME is not set");
        return ExitCode::from(2);
    };
    println!("build      {}", crate::build_stamp());
    println!("source     {}", env!("CARGO_MANIFEST_DIR"));
    let cargo_home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".cargo"));
    match read_json(&cargo_home.join(".crates2.json")).and_then(|v| recorded_source(&v)) {
        Some(src) if src == env!("CARGO_MANIFEST_DIR") => println!("installed  by cargo install from that source"),
        Some(src) => println!(
            "installed  cargo records {src}, not this build's source: the binary was replaced outside `cargo install`"
        ),
        None => println!("installed  no cargo install record"),
    }

    let settings_path = home.join(".claude/settings.json");
    let Some(settings) = read_json(&settings_path) else {
        println!(
            "settings   {} unreadable or missing",
            settings_path.display()
        );
        return ExitCode::SUCCESS;
    };
    let hooks = registered(&settings);
    let missing = unsupported(&hooks, guards);
    println!(
        "settings   {} claude-guard hooks in {}",
        hooks.len(),
        settings_path.display()
    );
    if missing.is_empty() {
        println!("ok         every registered guard exists in this build");
        return ExitCode::SUCCESS;
    }
    for hook in &missing {
        println!(
            "MISSING    {} [{}] claude-guard {}",
            hook.event, hook.matcher, hook.subcommand
        );
    }
    println!(
        "fix        install a build that has them (cargo install --force --path <checkout>/gates/rust/claude-guard), or remove those entries"
    );
    ExitCode::from(1)
}
