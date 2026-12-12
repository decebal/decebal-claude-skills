//! Stamp the build with the commit it came from.
//!
//! Every build of this crate is version 0.1.0, so the version alone cannot say
//! which branch an installed binary was built from. `claude-guard doctor` and
//! `--version` print this stamp.

use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8(out.stdout).ok()?;
    Some(text.trim().to_string())
}

fn main() {
    let sha = git(&["rev-parse", "--short=9", "HEAD"]).unwrap_or_else(|| "unknown".into());
    let branch = git(&["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_else(|| "unknown".into());
    let dirty = git(&["status", "--porcelain", "--untracked-files=no", "--", "."])
        .is_some_and(|s| !s.is_empty());
    let stamp = format!("{sha}{} {branch}", if dirty { "-dirty" } else { "" });
    println!("cargo:rustc-env=CLAUDE_GUARD_BUILD={stamp}");

    // Emitting any rerun-if-changed stops cargo's default of rerunning on every
    // package change, so the sources are listed alongside the git state.
    println!("cargo:rerun-if-changed=src");
    for path in ["HEAD", "logs/HEAD", "index"] {
        if let Some(p) = git(&["rev-parse", "--git-path", path]) {
            println!("cargo:rerun-if-changed={p}");
        }
    }
}
