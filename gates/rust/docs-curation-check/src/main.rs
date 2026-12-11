//! docs-curation-check — the docs tree holds current truth, and stays small.
//!
//! ```text
//! docs-curation-check [--config gates.toml] [--changed <path>...]
//! ```
//!
//! Reads `[docs_curation]`:
//!
//! ```toml
//! [docs_curation]
//! root            = "docs"
//! living          = ["decisions", "guides", "runbooks", "reference", "releases"]
//! allow           = ["docs/README.md", "docs/HISTORY.md"]   # outside living, kept
//! evidence        = ["docs/reports/*.html"]                  # temporary, capped
//! evidence_max    = "10"
//! assets          = ["docs/**/*.png", "docs/reports/assets/**"]
//! max_files       = "300"                                   # assets and evidence excluded
//! dated_ok        = ["releases"]
//! index           = "docs/README.md"
//! index_max_lines = "150"
//! link_roots      = ["docs", ".claude", "README.md"]
//! ```
//!
//! `--changed` names the files a branch changed; a living doc whose `Owns:`
//! line matches one of them, while the doc itself is not among them, is
//! printed as possible drift. Drift is a warning, never a failure.
//!
//! Exit 0 = clean. Exit 1 = a violation. Exit 2 = the gate could not run: no
//! config, no `[docs_curation]`, no living folders, or a ceiling that is not
//! a number. A gate that cannot read its own rules must not report clean.

use gates_config::Config;
use std::process::{Command, ExitCode};

mod check;
mod glob;
mod links;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut config = "gates.toml".to_string();
    let mut changed: Option<Vec<String>> = None;
    let mut iter = args.iter().peekable();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--config" => {
                if let Some(v) = iter.next() {
                    config = v.clone();
                }
            }
            "--changed" => {
                let list = changed.get_or_insert_with(Vec::new);
                while let Some(v) = iter.next_if(|v| !v.starts_with("--")) {
                    list.push(v.clone());
                }
            }
            other => {
                eprintln!("docs-curation-check: unknown argument `{other}`");
                return ExitCode::from(2);
            }
        }
    }

    let cfg = match Config::read(&config) {
        Ok(Some(c)) => c,
        Ok(None) => {
            eprintln!("docs-curation-check: {config} not found.");
            return ExitCode::from(2);
        }
        Err(e) => {
            eprintln!("docs-curation-check: {config}: {e}");
            return ExitCode::from(2);
        }
    };
    let spec = match check::Spec::from_config(&cfg) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("docs-curation-check: {config}: {e}");
            return ExitCode::from(2);
        }
    };
    let tracked = match tracked_files() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("docs-curation-check: {e}");
            return ExitCode::from(2);
        }
    };

    let report = check::check(
        &spec,
        &tracked,
        |p| std::fs::read_to_string(p).ok(),
        changed.as_deref(),
    );
    for w in &report.warnings {
        println!(
            "docs-curation-check: ! [{}] {}: {}",
            w.rule, w.path, w.detail
        );
    }
    if report.violations.is_empty() {
        println!(
            "docs-curation-check: ✓ {} files under {}/ clean",
            report.counted, spec.root
        );
        return ExitCode::SUCCESS;
    }
    eprintln!(
        "\nERROR: {} docs-curation violation(s).\n",
        report.violations.len()
    );
    for v in &report.violations {
        eprintln!("  [{}] {}: {}", v.rule, v.path, v.detail);
    }
    eprintln!("\n  Living docs hold current truth. Put a fact in the doc that owns its code,");
    eprintln!("  and keep plans, reviews and evidence in the pull request.");
    ExitCode::from(1)
}

/// Tracked files only: untracked work in progress is not the repo's docs.
fn tracked_files() -> Result<Vec<String>, String> {
    let out = Command::new("git")
        .args(["ls-files"])
        .output()
        .map_err(|e| format!("could not run git: {e}"))?;
    if !out.status.success() {
        return Err("`git ls-files` failed — not a repo?".to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_string)
        .collect())
}
