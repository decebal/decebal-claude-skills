//! Agent-hours and concurrency from session intervals. Pure: the caller reads
//! the logs and hands over intervals.

use std::collections::HashMap;

use crate::timestamp::SECONDS_PER_DAY;

/// Concurrency levels the report prices overflow against. 3 is the local build
/// cap on a 12-core machine (cores / 4).
pub const CAPS: [u32; 4] = [3, 4, 8, 12];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    /// A top-level Claude Code session: needs a machine of its own.
    Main,
    /// A Claude Code subagent: runs inside its parent's process.
    Subagent,
    Codex,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Main => "Claude Code, top-level",
            Kind::Subagent => "Claude Code, subagents (in-process)",
            Kind::Codex => "Codex",
        }
    }
}

pub struct Session {
    pub start: i64,
    pub end: i64,
    pub kind: Kind,
}

pub struct Summary {
    pub sessions: usize,
    pub hours: Vec<(Kind, f64)>,
    pub active_minutes: usize,
    /// p50, p90, p99, max of concurrent sessions over active minutes.
    pub concurrency: [u32; 4],
    pub median_active_hours_per_day: f64,
    /// Lane-hours above each of [`CAPS`].
    pub overflow_hours: Vec<(u32, f64)>,
}

/// `cap_seconds` bounds each session's length: a session left open overnight
/// would otherwise count its idle tail as work.
pub fn summarize(sessions: &[Session], cap_seconds: i64) -> Summary {
    let mut hours: HashMap<Kind, f64> = HashMap::new();
    let mut per_minute: HashMap<i64, u32> = HashMap::new();
    for session in sessions {
        let end = session.end.min(session.start + cap_seconds);
        *hours.entry(session.kind).or_default() += (end - session.start) as f64 / 3600.0;
        if session.kind == Kind::Subagent {
            continue;
        }
        for minute in session.start / 60..=end / 60 {
            *per_minute.entry(minute).or_default() += 1;
        }
    }
    let mut levels: Vec<u32> = per_minute.values().copied().collect();
    levels.sort_unstable();
    let at = |q: f64| {
        levels
            .get(((levels.len().saturating_sub(1)) as f64 * q) as usize)
            .copied()
            .unwrap_or(0)
    };
    let mut minutes_per_day: HashMap<i64, usize> = HashMap::new();
    for minute in per_minute.keys() {
        *minutes_per_day
            .entry(minute * 60 / SECONDS_PER_DAY)
            .or_default() += 1;
    }
    let mut day_hours: Vec<f64> = minutes_per_day.values().map(|&m| m as f64 / 60.0).collect();
    day_hours.sort_by(f64::total_cmp);
    let overflow_hours = CAPS
        .iter()
        .map(|&cap| {
            let minutes: u32 = levels.iter().map(|&level| level.saturating_sub(cap)).sum();
            (cap, f64::from(minutes) / 60.0)
        })
        .collect();
    let mut hours: Vec<(Kind, f64)> = hours.into_iter().collect();
    hours.sort_by_key(|(kind, _)| kind.label());
    Summary {
        sessions: sessions.len(),
        hours,
        active_minutes: levels.len(),
        concurrency: [
            at(0.5),
            at(0.9),
            at(0.99),
            levels.last().copied().unwrap_or(0),
        ],
        median_active_hours_per_day: day_hours.get(day_hours.len() / 2).copied().unwrap_or(0.0),
        overflow_hours,
    }
}

#[cfg(test)]
#[path = "stats_tests.rs"]
mod tests;
