//! forbidden-pattern-check — named patterns must not appear under named paths.
//!
//! ```text
//! forbidden-pattern-check [--config gates.toml] [--rule <name>]... [--files <path>...]
//! ```
//!
//! `--files` narrows every rule to the named tracked files; a rule that then
//! selects none is clean, since the caller picked the files.
//!
//! Config — one table per rule, every key optional except `patterns`:
//!
//! ```toml
//! [forbidden.keychain]
//! roots      = ["apps/desktop/src/"]
//! extensions = ["rs"]
//! patterns   = ["use\s+keyring", "keyring::Entry::new"]
//! why        = "Secret storage goes to the disk vault, not the OS keychain."
//!
//! [forbidden.opaque-blob-routes]
//! files    = ["api/src/http/vault.rs"]
//! patterns = ["decrypt", "argon2", "Aes256Gcm"]
//! why      = "These routes carry ciphertext only. No server-side key exists."
//! ```
//!
//! Patterns are VERBATIM — `gates-config` does no escape processing, so write
//! `"use\s+keyring"`, never `"use\\s+keyring"`. The doubled form compiles to a
//! pattern that can never fire, and the gate then calls every file clean.
//!
//! `skip_tests = "true"` drops test files from a rule. It is OFF by default:
//! a ban on a credential API or a crypto primitive means it in tests too. Turn
//! it on for a rule about LAYERING, where a fixture writing a temp file is not
//! the breach the rule is looking for.
//!
//! `roots` selects by directory prefix, `files` by exact path; a rule may use
//! either or both. `home` names the files a construct is defined in, and
//! `except` holds line patterns for the sanctioned form of a match. `allow` is
//! a deprecated alias for `home`: it is read with a warning, and a rule that
//! declares both exits 2. Comment lines are skipped unless
//! `include_comments = "true"`, because a doc comment naming the banned symbol
//! is usually explaining the ban. `join_use_statements = "true"` reads a
//! Rust `use` spread over several lines as one line, reported at its first.
//!
//! Exit 0 = clean. Exit 1 = a violation. Exit 2 = the gate could not run —
//! which INCLUDES a rule that selected no files without `--files`.
//!
//! That last case is the whole reason this is one gate rather than the two shell
//! scripts it replaces. Both of those printed `… not found — skipping` and
//! exited 0 when their guarded paths had moved, so a rename silently retired the
//! rule and nothing said so (rules/testing-gates.md).

use gates_config::Config;
use std::process::{Command, ExitCode};

mod cli;
mod scan;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args = cli::parse_args(&args);
    let config_path = &args.config;

    let cfg = match Config::read(config_path) {
        Ok(Some(c)) => c,
        Ok(None) => {
            eprintln!("forbidden-pattern-check: {config_path} not found.");
            return ExitCode::from(2);
        }
        Err(e) => {
            eprintln!("forbidden-pattern-check: {config_path}: {e}");
            return ExitCode::from(2);
        }
    };

    let names = cfg.tables_under("forbidden");
    if names.is_empty() {
        eprintln!("forbidden-pattern-check: {config_path} declares no [forbidden.*] rule.");
        return ExitCode::from(2);
    }

    let names = match cli::wanted(names, &args.rules) {
        Ok(names) => names,
        Err(e) => {
            eprintln!("forbidden-pattern-check: {e}");
            return ExitCode::from(2);
        }
    };

    let mut rules = Vec::new();
    for name in names {
        match cli::build_rule(&cfg, &name) {
            Ok(rule) => rules.push(rule),
            Err(e) => {
                eprintln!("forbidden-pattern-check: [forbidden.{name}]: {e}");
                return ExitCode::from(2);
            }
        }
    }

    let tracked = match tracked_files() {
        Ok(files) => files,
        Err(e) => {
            eprintln!("forbidden-pattern-check: {e}");
            return ExitCode::from(2);
        }
    };

    ExitCode::from(cli::check(
        &rules,
        &tracked,
        args.files.as_deref(),
        |path| std::fs::read_to_string(path).ok(),
    ))
}

/// Tracked files only: another session's untracked work-in-progress is not this
/// repo's committed source, and CI reads a clean checkout.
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
