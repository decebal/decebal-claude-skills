use super::*;

fn session(start_min: i64, end_min: i64, kind: Kind) -> Session {
    Session {
        start: start_min * 60,
        end: end_min * 60,
        kind,
    }
}

fn hours_of(summary: &Summary, kind: Kind) -> f64 {
    summary
        .hours
        .iter()
        .find(|(k, _)| *k == kind)
        .map_or(0.0, |(_, h)| *h)
}

#[test]
fn a_session_longer_than_the_cap_counts_only_the_cap() {
    let summary = summarize(&[session(0, 600, Kind::Main)], 120 * 60);
    assert!((hours_of(&summary, Kind::Main) - 2.0).abs() < 1e-9);
}

#[test]
fn subagents_add_hours_but_not_concurrency() {
    let summary = summarize(
        &[session(0, 59, Kind::Main), session(0, 59, Kind::Subagent)],
        8 * 3600,
    );
    assert_eq!(summary.concurrency[3], 1);
    assert!(hours_of(&summary, Kind::Subagent) > 0.9);
}

#[test]
fn overflow_counts_only_lanes_above_the_cap() {
    let five_for_an_hour: Vec<Session> = (0..5).map(|_| session(0, 59, Kind::Main)).collect();
    let summary = summarize(&five_for_an_hour, 8 * 3600);
    let above = |cap| {
        summary
            .overflow_hours
            .iter()
            .find(|(c, _)| *c == cap)
            .map(|(_, h)| *h)
            .unwrap()
    };
    assert!((above(3) - 2.0).abs() < 1e-9);
    assert!((above(4) - 1.0).abs() < 1e-9);
    assert!(above(8).abs() < 1e-9);
}

#[test]
fn no_sessions_gives_an_empty_summary() {
    let summary = summarize(&[], 8 * 3600);
    assert_eq!(summary.active_minutes, 0);
    assert_eq!(summary.concurrency, [0, 0, 0, 0]);
}
