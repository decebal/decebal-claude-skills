use crate::badges::{block, epoch, head_time, splice, Confidence, END, START};
use crate::lane::Lane;
use crate::marker::{Marker, Verdict};
use crate::model::Commit;
use crate::test_support::{pr, HEAD, OLD};

fn marker(sha: &str, verdict: Verdict) -> Marker {
    Marker {
        sha: sha.to_owned(),
        lane: Lane::Code,
        verdict,
    }
}

#[test]
fn a_verdict_on_the_current_head_sets_the_confidence() {
    let cases = [
        (Verdict::Clean, Confidence::Merge),
        (Verdict::HandChecks(2), Confidence::Check),
        (Verdict::NeedsHuman, Confidence::Check),
        (Verdict::Unreachable, Confidence::Check),
        (Verdict::Findings(1), Confidence::Block),
        (Verdict::ClaimsFalse(1), Confidence::Block),
    ];
    for (verdict, expected) in cases {
        assert_eq!(Confidence::of(Some(&marker(HEAD, verdict)), HEAD), expected);
    }
}

#[test]
fn a_verdict_on_an_older_head_is_stale_and_none_is_not_reviewed() {
    let clean_on_old = marker(OLD, Verdict::Clean);
    assert_eq!(Confidence::of(Some(&clean_on_old), HEAD), Confidence::Stale);
    assert_eq!(Confidence::of(None, HEAD), Confidence::NotReviewed);
}

#[test]
fn the_block_carries_a_live_age_badge_and_the_verdict() {
    let b = block(Some(1_796_493_600), &Confidence::Block);
    assert!(b.starts_with(START) && b.ends_with(END));
    assert!(b.contains("https://img.shields.io/date/1796493600?label=age"));
    assert!(b.contains("message=don%27t%20merge&color=red"));
}

#[test]
fn an_unknown_head_time_shows_an_unknown_age() {
    assert!(block(None, &Confidence::NotReviewed).contains("age-unknown-lightgrey"));
}

#[test]
fn splice_puts_the_block_first_once_and_replaces_it_after() {
    let body = "## Summary\n\n- a change";
    let first = splice(body, &block(Some(1), &Confidence::NotReviewed));
    assert!(first.starts_with(START));
    assert!(first.ends_with(body));

    let second = splice(&first, &block(Some(1), &Confidence::Merge));
    assert_eq!(second.matches(START).count(), 1);
    assert!(second.contains("color=brightgreen"));
    assert!(!second.contains("not%20reviewed"));
    assert!(second.ends_with(body));

    assert_eq!(splice(&second, &block(Some(1), &Confidence::Merge)), second);
}

#[test]
fn a_start_marker_without_an_end_is_left_and_a_block_added() {
    let body = format!("{START} stray");
    let out = splice(&body, &block(Some(1), &Confidence::Merge));
    assert!(out.ends_with(&body));
    assert_eq!(out.matches(END).count(), 1);
}

#[test]
fn epoch_reads_githubs_utc_times() {
    assert_eq!(epoch("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(epoch("2026-12-05T18:08:33Z"), Some(1_796_494_113));
    assert_eq!(epoch("2024-02-29T12:00:00.5Z"), Some(1_709_208_000));
    assert_eq!(epoch("2026-12-05T18:08:33+01:00"), None);
    assert_eq!(epoch("not a date"), None);
}

#[test]
fn the_head_time_is_the_head_commits_not_the_last_listed() {
    let mut p = pr(1);
    p.commits = vec![
        Commit {
            oid: HEAD.to_owned(),
            committed_date: "1970-01-01T00:00:10Z".to_owned(),
            ..Commit::default()
        },
        Commit {
            oid: OLD.to_owned(),
            committed_date: "1970-01-01T00:00:20Z".to_owned(),
            ..Commit::default()
        },
    ];
    assert_eq!(head_time(&p), Some(10));
}
