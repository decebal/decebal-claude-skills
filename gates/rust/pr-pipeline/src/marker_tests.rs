use crate::lane::Lane;
use crate::marker::{Marker, Verdict};
use crate::test_support::{review, HEAD, OLD};

fn marker(verdict: Verdict) -> Marker {
    Marker {
        sha: HEAD.to_owned(),
        lane: Lane::Code,
        verdict,
    }
}

#[test]
fn every_verdict_round_trips_through_the_marker_line() {
    for verdict in [
        Verdict::Clean,
        Verdict::Findings(3),
        Verdict::ClaimsFalse(2),
        Verdict::NeedsHuman,
        Verdict::Unreachable,
    ] {
        let m = marker(verdict);
        assert_eq!(Marker::parse(&m.to_string()), Some(m));
    }
}

#[test]
fn the_marker_line_has_the_documented_shape() {
    assert_eq!(
        marker(Verdict::Findings(3)).to_string(),
        format!("<!-- pr-pipeline sha={HEAD} lane=code verdict=findings:3 -->")
    );
}

#[test]
fn the_last_marker_in_a_body_wins() {
    let body = format!(
        "Findings below.\n<!-- pr-pipeline sha={OLD} lane=code verdict=findings:1 -->\n\
         Re-reviewed.\n<!-- pr-pipeline sha={HEAD} lane=docs verdict=clean -->\n"
    );
    let m = Marker::parse(&body).unwrap();
    assert_eq!(
        (m.sha.as_str(), m.lane, m.verdict),
        (HEAD, Lane::Docs, Verdict::Clean)
    );
}

#[test]
fn zero_findings_read_as_clean() {
    assert_eq!(Verdict::parse("findings:0"), Some(Verdict::Clean));
    assert_eq!(Verdict::parse("claims-false:0"), Some(Verdict::Clean));
}

#[test]
fn malformed_markers_are_ignored() {
    for body in [
        "<!-- pr-pipeline sha=abc lane=code verdict=clean -->".to_owned(),
        format!("<!-- pr-pipeline sha={HEAD} lane=draft verdict=clean -->"),
        format!("<!-- pr-pipeline sha={HEAD} lane=code verdict=great -->"),
        format!("<!-- pr-pipeline sha={HEAD} lane=code verdict=findings:x -->"),
        format!("<!-- pr-pipeline sha={HEAD} lane=code verdict=clean"),
        "<!-- pr-pipeline lane=code verdict=clean -->".to_owned(),
        "LGTM".to_owned(),
    ] {
        assert_eq!(Marker::parse(&body), None, "{body}");
    }
}

#[test]
fn the_newest_review_with_a_marker_is_the_latest() {
    let reviews = [
        review(
            &marker(Verdict::Findings(2)).to_string(),
            "2026-11-19T10:00:00Z",
        ),
        review("plain human comment", "2026-11-19T12:00:00Z"),
        review(&marker(Verdict::Clean).to_string(), "2026-11-19T11:00:00Z"),
    ];
    assert_eq!(
        Marker::latest(&reviews).map(|m| m.verdict),
        Some(Verdict::Clean)
    );
}

#[test]
fn no_marker_means_no_review() {
    assert_eq!(
        Marker::latest(&[review("LGTM", "2026-11-19T10:00:00Z")]),
        None
    );
}

#[test]
fn a_review_matches_its_head_when_either_sha_is_abbreviated() {
    let full = marker(Verdict::Clean);
    assert!(full.reviewed(HEAD));
    assert!(full.reviewed(&HEAD[..9]));
    let short = Marker {
        sha: HEAD[..9].to_owned(),
        ..full
    };
    assert!(short.reviewed(HEAD));
    assert!(!short.reviewed(OLD));
    assert!(!short.reviewed(""));
}

fn prove_it(body: &str, oid: &str) -> crate::model::Review {
    let mut r = review(body, "2026-12-03T10:00:00Z");
    r.commit = Some(crate::model::ReviewCommit {
        oid: oid.to_owned(),
    });
    r
}

#[test]
fn a_prove_it_review_is_read_as_a_verdict_at_the_commit_it_was_posted_on() {
    let cases = [
        ("🟢 **MERGE — does what it says**\n\nbody", Verdict::Clean),
        (
            "🟡 **MERGE AFTER CHECK — 2 thing(s) nobody tested**",
            Verdict::HandChecks(2),
        ),
        (
            "🔴 **DON'T MERGE — 3 thing(s) broken, fix on this PR**",
            Verdict::Findings(3),
        ),
        ("🔴 DON'T MERGE", Verdict::Findings(1)),
        (
            "## prove-it · 🟡 MERGE AFTER CHECK — 1 thing nobody tested\n\nbody",
            Verdict::HandChecks(1),
        ),
        ("# prove-it 🟢 MERGE", Verdict::Clean),
        (
            "**prove-it** @ 8b1f3d1cc\n\n🔴 DON'T MERGE — 1 thing broken, fix on this PR",
            Verdict::Findings(1),
        ),
    ];
    for (body, verdict) in cases {
        let m = Marker::latest(&[prove_it(body, HEAD)]).expect(body);
        assert_eq!((m.sha.as_str(), m.verdict), (HEAD, verdict), "{body}");
    }
}

#[test]
fn a_review_without_a_verdict_line_or_commit_is_not_a_prove_it_review() {
    assert_eq!(Marker::latest(&[prove_it("Looks good", HEAD)]), None);
    assert_eq!(
        Marker::latest(&[review("🟢 MERGE", "2026-12-03T10:00:00Z")]),
        None
    );
}

#[test]
fn hand_checks_round_trip_through_the_marker_line() {
    let m = marker(Verdict::HandChecks(4));
    assert_eq!(Marker::parse(&m.to_string()), Some(m));
}
