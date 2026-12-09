//! Mergeability computed locally. GitHub's cached `mergeable` flag lagged
//! `main` on 2026-11-19 and reported two clean PRs as conflicting.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use crate::bucket::Mergeable;
use crate::run::run;

pub fn fetch(git_dir: &Path, refspecs: &[String], deadline: Duration) -> Result<(), String> {
    let out = run(
        Command::new("git")
            .arg("-C")
            .arg(git_dir)
            .args(["fetch", "--quiet", "origin"])
            .args(refspecs),
        deadline,
    )
    .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(first_line(&out.stderr, "git fetch failed"))
    }
}

pub fn rev_parse(git_dir: &Path, rev: &str, deadline: Duration) -> Result<String, String> {
    let out = run(
        Command::new("git")
            .arg("-C")
            .arg(git_dir)
            .args(["rev-parse", "--verify", "--quiet"])
            .arg(format!("{rev}^{{commit}}")),
        deadline,
    )
    .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        Err(format!("{rev} does not resolve to a commit"))
    }
}

/// Exit 0 is clean. Exit 1 is a conflict only when stdout starts with the tree
/// id; git also exits 1 for a commit it cannot find, with empty stdout. Anything
/// else is `Unknown`, never `Clean`.
pub fn merge_tree(git_dir: &Path, base: &str, head: &str, deadline: Duration) -> Mergeable {
    let out = match run(
        Command::new("git").arg("-C").arg(git_dir).args([
            "merge-tree",
            "--write-tree",
            "--name-only",
            "--no-messages",
            base,
            head,
        ]),
        deadline,
    ) {
        Ok(out) => out,
        Err(e) => {
            return Mergeable::Unknown {
                reason: e.to_string(),
            }
        }
    };
    let stdout = String::from_utf8_lossy(&out.stdout);
    let wrote_tree = stdout.lines().next().is_some_and(is_object_id);
    match out.status.code() {
        Some(0) if wrote_tree => Mergeable::Clean,
        Some(1) if wrote_tree => {
            let mut files: Vec<String> = stdout
                .lines()
                .skip(1)
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(str::to_owned)
                .collect();
            files.dedup();
            Mergeable::Conflict { files }
        }
        _ => Mergeable::Unknown {
            reason: first_line(&out.stderr, "git merge-tree failed"),
        },
    }
}

fn is_object_id(line: &str) -> bool {
    let line = line.trim();
    matches!(line.len(), 40 | 64) && line.bytes().all(|b| b.is_ascii_hexdigit())
}

fn first_line(bytes: &[u8], fallback: &str) -> String {
    String::from_utf8_lossy(bytes)
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map_or_else(|| fallback.to_owned(), str::to_owned)
}
