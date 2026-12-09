//! What GitHub bills for one job: whole minutes, rounded up per job, at the
//! rate of the runner that ran it. Self-hosted runners are free.

use serde::Deserialize;

use crate::time::parse_timestamp;

/// One workflow run, as `gh api .../actions/runs --jq` emits it.
#[derive(Debug, Clone, Deserialize)]
pub struct Run {
    pub id: u64,
    pub name: String,
    pub event: String,
    pub head_branch: Option<String>,
    pub status: String,
    pub run_attempt: u32,
}

impl Run {
    pub fn branch_class(&self) -> &'static str {
        if self.head_branch.as_deref() == Some("main") {
            "main"
        } else {
            "branch"
        }
    }
}

/// One job of a run (every attempt), as `gh api .../jobs --jq` emits it.
#[derive(Debug, Clone, Deserialize)]
pub struct Job {
    pub name: String,
    #[serde(default)]
    pub labels: Vec<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub conclusion: Option<String>,
    #[serde(default)]
    pub steps: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Sku {
    Linux,
    Windows,
    MacOs,
    SelfHosted,
}

impl Sku {
    pub const BILLED: [Self; 3] = [Self::Linux, Self::Windows, Self::MacOs];

    /// The SKU name GitHub's billing usage report uses.
    pub fn billing_name(self) -> &'static str {
        match self {
            Self::Linux => "Actions Linux",
            Self::Windows => "Actions Windows",
            Self::MacOs => "Actions macOS",
            Self::SelfHosted => "self-hosted",
        }
    }

    pub fn of(labels: &[String]) -> Self {
        let has = |needle: &str| {
            labels
                .iter()
                .any(|label| label.to_ascii_lowercase().contains(needle))
        };
        if has("self-hosted") {
            Self::SelfHosted
        } else if has("windows") {
            Self::Windows
        } else if has("macos") {
            Self::MacOs
        } else {
            Self::Linux
        }
    }
}

/// Seconds the job held a runner, or `None` when it never started: skipped,
/// refused before a runner picked it up (no steps), or missing a timestamp.
pub fn held_seconds(job: &Job) -> Option<i64> {
    if job.steps == 0 || job.conclusion.as_deref() == Some("skipped") {
        return None;
    }
    let started = parse_timestamp(job.started_at.as_deref()?)?;
    let completed = parse_timestamp(job.completed_at.as_deref()?)?;
    (completed >= started).then_some(completed - started)
}

/// Billed minutes: every started job costs at least one, rounded up.
pub fn billed_minutes(job: &Job) -> u64 {
    held_seconds(job).map_or(0, |seconds| {
        u64::try_from(seconds).map_or(0, |seconds| seconds.div_ceil(60).max(1))
    })
}

#[cfg(test)]
#[path = "bill_tests.rs"]
mod tests;
