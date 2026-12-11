//! Reads open PRs through the `gh` CLI found on `PATH`.

use std::process::{self, Command};
use std::time::Duration;
use std::{env, fs};

use serde::Deserialize;

use crate::model::{Commit, Pr};
use crate::run::run;

/// No `commits`: nested under a 100-PR list, commits and their authors exceed
/// GitHub's 500,000-node GraphQL limit. [`commits`] reads them per PR.
pub const FIELDS: &str =
    "number,title,url,author,isDraft,body,baseRefName,headRefOid,changedFiles,files,reviews,labels";

pub fn list(repo: &str, limit: u32, deadline: Duration) -> Result<Vec<Pr>, String> {
    let limit = limit.to_string();
    let stdout = gh(
        &[
            "pr", "list", "--repo", repo, "--state", "open", "--limit", &limit, "--json", FIELDS,
        ],
        deadline,
    )?;
    serde_json::from_slice(&stdout).map_err(|e| format!("gh pr list returned unreadable JSON: {e}"))
}

pub fn commits(repo: &str, number: u64, deadline: Duration) -> Result<Vec<Commit>, String> {
    #[derive(Deserialize)]
    struct View {
        commits: Vec<Commit>,
    }
    let number = number.to_string();
    let stdout = gh(
        &["pr", "view", &number, "--repo", repo, "--json", "commits"],
        deadline,
    )?;
    serde_json::from_slice::<View>(&stdout)
        .map(|v| v.commits)
        .map_err(|e| format!("gh pr view {number} returned unreadable JSON: {e}"))
}

/// One PR with what its badges read: body, head, reviews and commits.
pub fn view(repo: &str, number: u64, deadline: Duration) -> Result<Pr, String> {
    let number = number.to_string();
    let stdout = gh(
        &[
            "pr",
            "view",
            &number,
            "--repo",
            repo,
            "--json",
            "number,url,body,baseRefName,headRefOid,reviews,commits",
        ],
        deadline,
    )?;
    serde_json::from_slice(&stdout)
        .map_err(|e| format!("gh pr view {number} returned unreadable JSON: {e}"))
}

/// Replaces the PR body. The body goes through a file because the child's
/// stdin is closed.
pub fn edit_body(repo: &str, number: u64, body: &str, deadline: Duration) -> Result<(), String> {
    let path = env::temp_dir().join(format!("pr-pipeline-body-{}-{number}.md", process::id()));
    fs::write(&path, body).map_err(|e| format!("{}: cannot write: {e}", path.display()))?;
    let number = number.to_string();
    let file = path.to_string_lossy().into_owned();
    let result = gh(
        &["pr", "edit", &number, "--repo", repo, "--body-file", &file],
        deadline,
    );
    let _ = fs::remove_file(&path);
    result.map(|_| ())
}

fn gh(args: &[&str], deadline: Duration) -> Result<Vec<u8>, String> {
    let out = run(Command::new("gh").args(args), deadline).map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        Err(format!(
            "gh {} {} failed: {}",
            args[0],
            args[1],
            stderr.trim()
        ))
    }
}
