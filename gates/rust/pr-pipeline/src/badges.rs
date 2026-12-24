//! The Age, Implementation and Confidence badges at the top of a PR body, in
//! the shape Mend Renovate puts on dependency PRs.
//!
//! Age is a shields.io date badge on the head commit's time, which shields
//! rewords on every view ("13 hours ago"), so it stays current without a
//! rerun. Implementation says whether the head still has to change before it
//! can merge. Confidence is the latest prove-it or pipeline verdict, and only
//! counts when it reviewed the current head.

use crate::marker::{Marker, Verdict};
use crate::model::Pr;

/// Whether the code on the PR is finished, read from the PR alone. A conflict
/// with the trunk needs a merge-tree, so only `triage` sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Implementation {
    /// Labelled `needs-implementation`: the behaviour it specifies is not built.
    NotBuilt,
    /// A draft, an author with more than one commit, or open findings at the head.
    InProgress,
    Done,
}

impl Implementation {
    pub fn of(pr: &Pr, marker: Option<&Marker>) -> Implementation {
        if pr.needs_implementation() {
            return Implementation::NotBuilt;
        }
        let findings_at_head = marker.is_some_and(|m| {
            m.reviewed(&pr.head_ref_oid)
                && matches!(m.verdict, Verdict::Findings(_) | Verdict::ClaimsFalse(_))
        });
        let uncollapsed = pr.commits_per_author().values().any(|n| *n > 1);
        if pr.is_draft || uncollapsed || findings_at_head {
            Implementation::InProgress
        } else {
            Implementation::Done
        }
    }

    fn message(&self) -> &'static str {
        match self {
            Implementation::NotBuilt => "not built",
            Implementation::InProgress => "in progress",
            Implementation::Done => "done",
        }
    }

    fn color(&self) -> &'static str {
        match self {
            Implementation::NotBuilt => "red",
            Implementation::InProgress => "blue",
            Implementation::Done => "brightgreen",
        }
    }
}

pub const START: &str = "<!-- pr-badges -->";
pub const END: &str = "<!-- /pr-badges -->";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Confidence {
    Merge,
    Check,
    Block,
    NotReviewed,
    /// The latest verdict reviewed an older head.
    Stale,
}

impl Confidence {
    pub fn of(marker: Option<&Marker>, head: &str) -> Confidence {
        let Some(marker) = marker else {
            return Confidence::NotReviewed;
        };
        if !marker.reviewed(head) {
            return Confidence::Stale;
        }
        match marker.verdict {
            Verdict::Clean => Confidence::Merge,
            Verdict::Findings(_) | Verdict::ClaimsFalse(_) => Confidence::Block,
            Verdict::HandChecks(_) | Verdict::NeedsHuman | Verdict::Unreachable => {
                Confidence::Check
            }
        }
    }

    fn message(&self) -> &'static str {
        match self {
            Confidence::Merge => "merge",
            Confidence::Check => "merge after check",
            Confidence::Block => "don't merge",
            Confidence::NotReviewed => "not reviewed",
            Confidence::Stale => "reviewed an older head",
        }
    }

    fn color(&self) -> &'static str {
        match self {
            Confidence::Merge => "brightgreen",
            Confidence::Check => "yellow",
            Confidence::Block => "red",
            Confidence::NotReviewed | Confidence::Stale => "lightgrey",
        }
    }
}

/// The head commit's committed time, or `None` when `gh` did not report it.
pub fn head_time(pr: &Pr) -> Option<i64> {
    pr.commits
        .iter()
        .rev()
        .find(|c| !c.oid.is_empty() && c.oid == pr.head_ref_oid)
        .or_else(|| pr.commits.last())
        .and_then(|c| epoch(&c.committed_date))
}

/// The badge table, between its start and end markers.
pub fn block(
    head_time: Option<i64>,
    implementation: &Implementation,
    confidence: &Confidence,
) -> String {
    let age = head_time.map_or_else(
        || "https://img.shields.io/badge/age-unknown-lightgrey".to_owned(),
        |t| format!("https://img.shields.io/date/{t}?label=age"),
    );
    let implementation = format!(
        "https://img.shields.io/static/v1?label=implementation&message={}&color={}",
        encode(implementation.message()),
        implementation.color()
    );
    let confidence = format!(
        "https://img.shields.io/static/v1?label=confidence&message={}&color={}",
        encode(confidence.message()),
        confidence.color()
    );
    format!(
        "{START}\n| Age | Implementation | Confidence |\n|---|---|---|\n| ![age]({age}) | ![implementation]({implementation}) | ![confidence]({confidence}) |\n{END}"
    )
}

/// `body` with its badge block replaced, or with `block` put first when it has
/// none. A start marker without an end marker is treated as absent.
pub fn splice(body: &str, block: &str) -> String {
    if let Some(start) = body.find(START) {
        if let Some(end) = body[start..].find(END).map(|i| start + i + END.len()) {
            return format!("{}{block}{}", &body[..start], &body[end..]);
        }
    }
    if body.is_empty() {
        block.to_owned()
    } else {
        format!("{block}\n\n{body}")
    }
}

/// Seconds since the Unix epoch for a UTC RFC 3339 time (`…Z`), the form
/// GitHub reports.
pub fn epoch(rfc3339: &str) -> Option<i64> {
    let s = rfc3339.strip_suffix('Z')?;
    let (date, time) = s.split_once('T')?;
    let mut d = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let mut t = time.split(':');
    let h = t.next()?.parse::<i64>().ok()?;
    let min = t.next()?.parse::<i64>().ok()?;
    let sec = t.next()?.split('.').next()?.parse::<i64>().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&day) {
        return None;
    }
    Some(days_from_civil(y, m, day) * 86_400 + h * 3_600 + min * 60 + sec)
}

/// Howard Hinnant's days-from-civil: days since 1970-01-01.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
