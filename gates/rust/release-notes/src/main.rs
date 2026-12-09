//! CLI for the `Release-note:` trailer.
//!
//!   check-msg <file>                  commit-msg hook: one message
//!   check-range <rev-range>           every commit in a range
//!   draft <version> [--since <ref>] [--force]
//!                                     write <dir>/<version>.md
//!   body <version>                    print the release body;
//!                                     never fails on the notes' content
//!
//! `--config <file>` (default `gates.toml` at the git root) may precede the
//! command. `[release-notes]` keys, all optional: `product` (the title is
//! `# <product> <version>`), `dir` (default `docs/releases`), and `guide`, a
//! path printed with every failure.
//!
//! Exit 0 pass, 1 rule failure, 2 usage or I/O error.

use std::path::PathBuf;
use std::process::{Command, ExitCode};

use gates_config::Config;
use release_notes::{
    body, check, drafted_through, missing_since_draft, parse_log, render, with_late_notes, Commit,
};

const USAGE: &str = "usage: release-notes [--config gates.toml] check-msg <file> | \
                     check-range <rev-range> | draft <version> [--since <ref>] [--force] | \
                     body <version>";

struct Settings {
    product: Option<String>,
    dir: String,
    guide: Option<String>,
}

impl Settings {
    fn title(&self, version: &str) -> String {
        match &self.product {
            Some(product) => format!("{product} {version}"),
            None => version.to_owned(),
        }
    }

    fn see(&self) -> String {
        self.guide
            .as_ref()
            .map(|g| format!("\n  See {g}"))
            .unwrap_or_default()
    }
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let config_path = if args.first().map(String::as_str) == Some("--config") {
        if args.len() < 2 {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
        let path = args.remove(1);
        args.remove(0);
        Some(PathBuf::from(path))
    } else {
        None
    };
    let result = settings(config_path).and_then(|s| match args.first().map(String::as_str) {
        Some("check-msg") if args.len() == 2 => check_msg(&s, &args[1]),
        Some("check-range") if args.len() == 2 => check_range(&s, &args[1]),
        Some("draft") if args.len() >= 2 => draft(&s, &args[1], &args[2..]),
        Some("body") if args.len() >= 2 => print_body(&s, &args[1], &args[2..]),
        _ => Err(Failure::Usage(USAGE.to_string())),
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure::Rule(msg)) => {
            eprintln!("{msg}");
            ExitCode::from(1)
        }
        Err(Failure::Usage(msg)) => {
            eprintln!("{msg}");
            ExitCode::from(2)
        }
    }
}

enum Failure {
    Rule(String),
    Usage(String),
}

fn settings(config_path: Option<PathBuf>) -> Result<Settings, Failure> {
    let path = match config_path {
        Some(path) => path,
        None => match git(&["rev-parse", "--show-toplevel"]) {
            Ok(root) => PathBuf::from(root).join("gates.toml"),
            Err(_) => PathBuf::from("gates.toml"),
        },
    };
    let config = Config::read(&path)
        .map_err(|e| Failure::Usage(format!("{}: {e}", path.display())))?
        .unwrap_or_default();
    let key = |k: &str| {
        config
            .string(&format!("release-notes.{k}"))
            .map(str::to_owned)
    };
    Ok(Settings {
        product: key("product"),
        dir: key("dir").unwrap_or_else(|| "docs/releases".to_owned()),
        guide: key("guide"),
    })
}

fn check_msg(s: &Settings, path: &str) -> Result<(), Failure> {
    let message = std::fs::read_to_string(path)
        .map_err(|e| Failure::Usage(format!("cannot read {path}: {e}")))?;
    match check(&Commit::parse("", &message)) {
        None => Ok(()),
        Some(why) => Err(Failure::Rule(format!(
            "✗ release note missing: {why}{}",
            s.see()
        ))),
    }
}

fn check_range(s: &Settings, range: &str) -> Result<(), Failure> {
    let failures: Vec<String> = commits(range)?
        .iter()
        .filter_map(|c| check(c).map(|why| format!("  {} {why}", c.short_sha())))
        .collect();
    if failures.is_empty() {
        return Ok(());
    }
    Err(Failure::Rule(format!(
        "✗ {} commit(s) in {range} need a release note:\n{}\n  Amend the message.{}",
        failures.len(),
        failures.join("\n"),
        s.see()
    )))
}

fn draft(s: &Settings, version: &str, rest: &[String]) -> Result<(), Failure> {
    let mut since = None;
    let mut force = false;
    let mut iter = rest.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--since" => {
                let value = iter.next().filter(|v| !v.is_empty());
                since = Some(value.cloned().ok_or(Failure::Usage(USAGE.to_string()))?);
            }
            "--force" => force = true,
            _ => return Err(Failure::Usage(USAGE.to_string())),
        }
    }
    let path = notes_path(s, version)?;
    if path.exists() && !force {
        return Err(Failure::Usage(format!(
            "{} already exists; edit it, or pass --force to redraft",
            path.display()
        )));
    }
    let (notes, since, count) = drafted(s, version, since)?;
    std::fs::write(&path, notes)
        .map_err(|e| Failure::Usage(format!("cannot write {}: {e}", path.display())))?;
    println!("{} (from {since}..HEAD, {count} commits)", path.display());
    Ok(())
}

/// A notes file for `version` drafted from the trailers on `since..HEAD`
/// (default: the last `v*` tag), with the range it read and its commit count.
fn drafted(
    s: &Settings,
    version: &str,
    since: Option<String>,
) -> Result<(String, String, usize), Failure> {
    let since = match since {
        Some(s) => s,
        None => git(&["describe", "--tags", "--abbrev=0", "--match", "v*", "HEAD"])?,
    };
    let mut log = commits(&format!("{since}..HEAD"))?;
    log.reverse();
    let through = git(&["rev-parse", "HEAD"])?;
    Ok((render(&s.title(version), &log, &through), since, log.len()))
}

/// Prints the release body. Nothing in the notes refuses a release: a missing
/// file is drafted from the trailers, and every gap is a warning.
fn print_body(s: &Settings, version: &str, rest: &[String]) -> Result<(), Failure> {
    if !rest.is_empty() {
        return Err(Failure::Usage(USAGE.to_string()));
    }
    let path = notes_path(s, version)?;
    let notes = match std::fs::read_to_string(&path) {
        Ok(notes) => notes,
        Err(_) => {
            warn(&format!(
                "{} does not exist, so the release body is drafted from the commits' \
                 Release-note trailers",
                path.display()
            ));
            drafted(s, version, None)?.0
        }
    };
    let late = late_commits(&notes).unwrap_or_else(|e| {
        warn(&format!("{}: {e}", path.display()));
        Vec::new()
    });
    println!("{}", with_late_notes(&body(&notes), &late));
    Ok(())
}

/// A GitHub Actions warning annotation, which reads as plain text elsewhere.
fn warn(msg: &str) {
    eprintln!("::warning::{}", msg.replace('\n', " "));
}

/// The commits after the notes' marker, oldest first. One with no trailer is
/// warned about and contributes nothing.
fn late_commits(notes: &str) -> Result<Vec<Commit>, String> {
    let Some(through) = drafted_through(notes) else {
        return Err("no `drafted through` marker: redraft with --force and keep your edits".into());
    };
    let is_ancestor = Command::new("git")
        .args(["merge-base", "--is-ancestor", &through, "HEAD"])
        .status()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !is_ancestor.success() {
        return Err(format!(
            "drafted through {through}, which is not on this branch: redraft with --force"
        ));
    }
    let mut later = commits(&format!("{through}..HEAD")).map_err(|f| match f {
        Failure::Rule(m) | Failure::Usage(m) => m,
    })?;
    let missing = missing_since_draft(&later);
    if !missing.is_empty() {
        warn(&format!(
            "{} commit(s) landed after the notes were drafted through {through} with no \
             Release-note trailer, so the release notes omit them: {}",
            missing.len(),
            missing.join(", "),
        ));
    }
    later.reverse();
    Ok(later)
}

fn notes_path(s: &Settings, version: &str) -> Result<PathBuf, Failure> {
    let root = git(&["rev-parse", "--show-toplevel"])?;
    Ok(PathBuf::from(root)
        .join(&s.dir)
        .join(format!("{version}.md")))
}

fn commits(range: &str) -> Result<Vec<Commit>, Failure> {
    let log = git(&["log", "--no-merges", "--format=%H%x00%B%x1e", range])?;
    Ok(parse_log(&log))
}

fn git(args: &[&str]) -> Result<String, Failure> {
    let out = Command::new("git")
        .args(args)
        .output()
        .map_err(|e| Failure::Usage(format!("cannot run git: {e}")))?;
    if !out.status.success() {
        return Err(Failure::Usage(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}
