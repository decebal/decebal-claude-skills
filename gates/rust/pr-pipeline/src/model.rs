//! The subset of `gh pr list --json` the pipeline reads. Unknown fields are
//! ignored; [`crate::gh::FIELDS`] decides what arrives.

use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pr {
    pub number: u64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub author: Actor,
    #[serde(default)]
    pub is_draft: bool,
    #[serde(default)]
    pub body: String,
    pub base_ref_name: String,
    pub head_ref_oid: String,
    /// The true count. `files` stops at 100 entries, so the two can differ.
    #[serde(default)]
    pub changed_files: u64,
    #[serde(default)]
    pub files: Vec<ChangedFile>,
    #[serde(default)]
    pub commits: Vec<Commit>,
    #[serde(default)]
    pub reviews: Vec<Review>,
    #[serde(default)]
    pub labels: Vec<Label>,
}

/// The label that marks a PR specifying behaviour that does not exist yet: it
/// merges only together with its implementation.
pub const NEEDS_IMPLEMENTATION: &str = "needs-implementation";

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Label {
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Actor {
    #[serde(default)]
    pub login: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ChangedFile {
    pub path: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Commit {
    /// The commit's author first, then any `Co-authored-by` trailers.
    #[serde(default)]
    pub authors: Vec<CommitAuthor>,
    #[serde(default)]
    pub oid: String,
    #[serde(default)]
    pub committed_date: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct CommitAuthor {
    #[serde(default)]
    pub login: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    #[serde(default)]
    pub author: Actor,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub submitted_at: String,
    #[serde(default)]
    pub commit: Option<ReviewCommit>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ReviewCommit {
    #[serde(default)]
    pub oid: String,
}

impl CommitAuthor {
    pub fn key(&self) -> &str {
        [&self.login, &self.email, &self.name]
            .into_iter()
            .find(|s| !s.is_empty())
            .map_or("unknown", String::as_str)
    }
}

impl Pr {
    /// Commits counted against their author only; co-authors are not counted.
    pub fn commits_per_author(&self) -> BTreeMap<String, u32> {
        let mut counts = BTreeMap::new();
        for commit in &self.commits {
            let key = commit.authors.first().map_or("unknown", CommitAuthor::key);
            *counts.entry(key.to_owned()).or_insert(0) += 1;
        }
        counts
    }

    pub fn needs_implementation(&self) -> bool {
        self.labels.iter().any(|l| l.name == NEEDS_IMPLEMENTATION)
    }

    pub fn unchecked_items(&self) -> usize {
        self.body
            .lines()
            .filter(|l| {
                let l = l.trim_start();
                l.starts_with("- [ ]") || l.starts_with("* [ ]")
            })
            .count()
    }
}
