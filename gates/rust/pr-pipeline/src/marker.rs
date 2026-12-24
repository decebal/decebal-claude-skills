//! The line every pipeline review ends with. GitHub stores it; triage reads it
//! back to learn what was reviewed, at which head, with what verdict.
//!
//! `<!-- pr-pipeline sha=<head> lane=<code|docs> verdict=<verdict> -->`

use std::fmt;

use crate::lane::Lane;
use crate::model::Review;

const OPEN: &str = "<!-- pr-pipeline ";
const CLOSE: &str = "-->";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Clean,
    Findings(u32),
    ClaimsFalse(u32),
    NeedsHuman,
    Unreachable,
    HandChecks(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marker {
    pub sha: String,
    pub lane: Lane,
    pub verdict: Verdict,
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Verdict::Clean => f.write_str("clean"),
            Verdict::Findings(n) => write!(f, "findings:{n}"),
            Verdict::ClaimsFalse(n) => write!(f, "claims-false:{n}"),
            Verdict::NeedsHuman => f.write_str("needs-human"),
            Verdict::Unreachable => f.write_str("unreachable"),
            Verdict::HandChecks(n) => write!(f, "hand-checks:{n}"),
        }
    }
}

impl Verdict {
    /// `findings:0` and `claims-false:0` read as `clean`.
    pub fn parse(s: &str) -> Option<Verdict> {
        let count = |rest: &str| rest.parse::<u32>().ok();
        let verdict = match s.split_once(':') {
            None if s == "clean" => Verdict::Clean,
            None if s == "needs-human" => Verdict::NeedsHuman,
            None if s == "unreachable" => Verdict::Unreachable,
            Some(("findings", rest)) => Verdict::Findings(count(rest)?),
            Some(("claims-false", rest)) => Verdict::ClaimsFalse(count(rest)?),
            Some(("hand-checks", rest)) => Verdict::HandChecks(count(rest)?),
            _ => return None,
        };
        Some(match verdict {
            Verdict::Findings(0) | Verdict::ClaimsFalse(0) | Verdict::HandChecks(0) => {
                Verdict::Clean
            }
            other => other,
        })
    }
}

impl fmt::Display for Marker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{OPEN}sha={} lane={} verdict={} {CLOSE}",
            self.sha,
            self.lane.as_str(),
            self.verdict
        )
    }
}

impl Marker {
    /// The last marker in `body`, or `None` when it is absent or malformed.
    pub fn parse(body: &str) -> Option<Marker> {
        let start = body.rfind(OPEN)? + OPEN.len();
        let inner = &body[start..];
        let inner = &inner[..inner.find(CLOSE)?];
        let (mut sha, mut lane, mut verdict) = (None, None, None);
        for pair in inner.split_whitespace() {
            match pair.split_once('=') {
                Some(("sha", v)) if is_sha(v) => sha = Some(v.to_owned()),
                Some(("lane", v)) => {
                    lane = Lane::parse(v).filter(|l| matches!(l, Lane::Code | Lane::Docs));
                }
                Some(("verdict", v)) => verdict = Verdict::parse(v),
                _ => {}
            }
        }
        Some(Marker {
            sha: sha?,
            lane: lane?,
            verdict: verdict?,
        })
    }

    /// The marker of the most recently submitted review that carries one, or
    /// that is a prove-it review.
    pub fn latest(reviews: &[Review]) -> Option<Marker> {
        reviews
            .iter()
            .filter_map(|r| {
                Marker::parse(&r.body)
                    .or_else(|| Marker::from_prove_it(r))
                    .map(|m| (r.submitted_at.as_str(), m))
            })
            .max_by(|a, b| a.0.cmp(b.0))
            .map(|(_, m)| m)
    }

    /// A prove-it review states its verdict (`🟢 MERGE`, `🟡 MERGE AFTER CHECK
    /// — <n> …`, `🔴 DON'T MERGE — <n> …`) within its first lines: bare, as a
    /// `## prove-it · <verdict>` heading, or under a `**prove-it** @ <sha>`
    /// title. GitHub records the commit it was posted against, which is the
    /// head it reviewed.
    pub fn from_prove_it(review: &Review) -> Option<Marker> {
        let sha = review.commit.as_ref().map(|c| c.oid.as_str())?;
        if !is_sha(sha) {
            return None;
        }
        let first = review.body.lines().take(5).find_map(verdict_line)?;
        let count = || {
            first
                .split_once('—')
                .and_then(|(_, rest)| {
                    let digits: String = rest
                        .trim_start_matches(|c: char| !c.is_ascii_digit())
                        .chars()
                        .take_while(char::is_ascii_digit)
                        .collect();
                    digits.parse().ok()
                })
                .unwrap_or(1)
        };
        let verdict = if first.starts_with("🟢") {
            Verdict::Clean
        } else if first.starts_with("🟡") {
            Verdict::HandChecks(count())
        } else if first.starts_with("🔴") {
            Verdict::Findings(count())
        } else {
            return None;
        };
        Some(Marker {
            sha: sha.to_owned(),
            lane: Lane::Code,
            verdict,
        })
    }

    /// True when the marker reviewed `head`. Either side may be abbreviated.
    pub fn reviewed(&self, head: &str) -> bool {
        !head.is_empty() && (head.starts_with(&self.sha) || self.sha.starts_with(head))
    }
}

/// The line from its verdict emoji on, when everything before the emoji is
/// heading decoration or the `prove-it` title. A verdict emoji inside prose
/// is not a verdict line.
fn verdict_line(line: &str) -> Option<&str> {
    let line = line.trim();
    let at = line.find(['🟢', '🟡', '🔴'])?;
    let prefix = &line[..at];
    let decoration = prefix
        .replace("prove-it", "")
        .chars()
        .all(|c| matches!(c, '#' | '*' | '·' | ' '));
    decoration.then(|| &line[at..])
}

fn is_sha(s: &str) -> bool {
    s.len() >= 7 && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
