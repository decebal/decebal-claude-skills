//! The board: one entry per open PR, assembled from `gh` data and a
//! mergeability result. Pure, so every bucket rule is testable without git.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::bucket::{bucket, Bucket, Facts, Mergeable};
use crate::lane::{lane, Lane};
use crate::marker::Marker;
use crate::model::Pr;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Board {
    pub repo: String,
    pub trunk: String,
    pub trunk_sha: String,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub number: u64,
    pub title: String,
    pub url: String,
    pub author: String,
    pub lane: Lane,
    pub base: String,
    pub head_sha: String,
    pub mergeable: Mergeable,
    pub review: Option<ReviewView>,
    pub stale: bool,
    pub commits_per_author: BTreeMap<String, u32>,
    pub bucket: Bucket,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewView {
    pub sha: String,
    pub lane: Lane,
    pub verdict: String,
}

/// A stack merges into its own base, so only the code and docs lanes are
/// checked against the trunk.
pub fn needs_merge_check(pr: &Pr, trunk: &str) -> bool {
    matches!(lane(pr, trunk), Lane::Code | Lane::Docs)
}

pub fn entry(pr: &Pr, trunk: &str, mergeable: Mergeable) -> Entry {
    let pr_lane = lane(pr, trunk);
    let review = Marker::latest(&pr.reviews);
    let commits_per_author = pr.commits_per_author();
    let (pr_bucket, reasons) = bucket(&Facts {
        draft: pr.is_draft,
        needs_implementation: pr.needs_implementation(),
        unchecked: pr.unchecked_items(),
        lane: pr_lane,
        base: &pr.base_ref_name,
        head_sha: &pr.head_ref_oid,
        mergeable: &mergeable,
        review: review.as_ref(),
        commits_per_author: &commits_per_author,
    });
    let stale = review
        .as_ref()
        .is_some_and(|m| !m.reviewed(&pr.head_ref_oid));
    Entry {
        number: pr.number,
        title: pr.title.clone(),
        url: pr.url.clone(),
        author: pr.author.login.clone(),
        lane: pr_lane,
        base: pr.base_ref_name.clone(),
        head_sha: pr.head_ref_oid.clone(),
        mergeable,
        review: review.map(|m| ReviewView {
            sha: m.sha,
            lane: m.lane,
            verdict: m.verdict.to_string(),
        }),
        stale,
        commits_per_author,
        bucket: pr_bucket,
        reasons,
    }
}

/// Ready first, drafts last; newest PR first within a bucket.
pub fn sort(entries: &mut [Entry]) {
    entries.sort_by(|a, b| a.bucket.cmp(&b.bucket).then(b.number.cmp(&a.number)));
}

impl Board {
    pub fn count(&self, b: Bucket) -> usize {
        self.entries.iter().filter(|e| e.bucket == b).count()
    }
}
