//! The one rule for where a PR lands. Anything that will force a new head
//! (a conflict, a stack, an uncollapsed author, open findings) blocks before
//! review is asked for, so no review is spent on a head that has to change.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::lane::Lane;
use crate::marker::{Marker, Verdict};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Mergeable {
    Clean,
    Conflict { files: Vec<String> },
    Unknown { reason: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Bucket {
    Ready,
    NeedsReview,
    NeedsImplementation,
    Blocked,
    Draft,
}

pub struct Facts<'a> {
    pub draft: bool,
    /// Labelled `needs-implementation`: it specifies behaviour that does not
    /// exist yet, so no review or merge is due until the work lands on it.
    pub needs_implementation: bool,
    /// `- [ ]` lines in the PR body: test-plan items nobody has done yet.
    pub unchecked: usize,
    pub lane: Lane,
    pub base: &'a str,
    pub head_sha: &'a str,
    pub mergeable: &'a Mergeable,
    pub review: Option<&'a Marker>,
    pub commits_per_author: &'a BTreeMap<String, u32>,
}

pub const STACK_PROCEDURE: &str = "the Stacked PRs section of ~/.claude/rules/git-discipline.md";

/// A draft stays in [`Bucket::Draft`] but carries every reason it would block
/// on, so the board says what is left before it can be marked ready.
pub fn bucket(facts: &Facts<'_>) -> (Bucket, Vec<String>) {
    let mut blocked = Vec::new();
    let mut needs_review = Vec::new();

    if facts.lane == Lane::Stacked {
        blocked.push(format!(
            "stacked on {}: land it with {STACK_PROCEDURE}",
            facts.base
        ));
    } else {
        match facts.mergeable {
            Mergeable::Clean => {}
            Mergeable::Conflict { files } if files.is_empty() => {
                blocked.push("conflicts with main".to_owned());
            }
            Mergeable::Conflict { files } => {
                blocked.push(format!("conflicts with main in {}", files.join(", ")));
            }
            Mergeable::Unknown { reason } => {
                blocked.push(format!("mergeability unknown: {reason}"));
            }
        }
    }
    for (author, n) in facts.commits_per_author {
        if *n > 1 {
            blocked.push(format!("{author} has {n} commits; collapse to one"));
        }
    }
    match facts.review {
        None => needs_review.push("not reviewed".to_owned()),
        Some(m) if !m.reviewed(facts.head_sha) => needs_review.push(format!(
            "review is for {}, head is {}",
            short(&m.sha),
            short(facts.head_sha)
        )),
        Some(m) => match m.verdict {
            Verdict::Clean => {}
            Verdict::Findings(n) => blocked.push(format!("{n} open findings at this head")),
            Verdict::ClaimsFalse(n) => {
                blocked.push(format!("{n} doc claims contradict production"));
            }
            Verdict::NeedsHuman => blocked.push("doc claims need a human check".to_owned()),
            Verdict::HandChecks(n) => blocked.push(format!("{n} hand-checks owed at this head")),
            Verdict::Unreachable => {
                needs_review.push("catalog was unreachable at the last review".to_owned());
            }
        },
    }

    let unbuilt = facts
        .needs_implementation
        .then(|| "needs implementation: merges only with the work it specifies".to_owned());
    if facts.draft {
        let mut reasons = vec!["draft".to_owned()];
        if facts.unchecked > 0 {
            reasons.push(format!("{} test-plan items unchecked", facts.unchecked));
        }
        reasons.extend(unbuilt);
        reasons.extend(blocked);
        reasons.extend(needs_review);
        (Bucket::Draft, reasons)
    } else if let Some(unbuilt) = unbuilt {
        let mut reasons = vec![unbuilt];
        reasons.extend(blocked);
        (Bucket::NeedsImplementation, reasons)
    } else if !blocked.is_empty() {
        blocked.extend(needs_review);
        (Bucket::Blocked, blocked)
    } else if !needs_review.is_empty() {
        (Bucket::NeedsReview, needs_review)
    } else {
        (
            Bucket::Ready,
            vec!["reviewed clean at this head".to_owned()],
        )
    }
}

pub fn short(sha: &str) -> &str {
    &sha[..sha.len().min(9)]
}
