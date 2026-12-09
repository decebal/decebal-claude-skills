use crate::board::{entry, sort, ReviewView};
use crate::bucket::{Bucket, Mergeable};
use crate::lane::Lane;
use crate::marker::{Marker, Verdict};
use crate::test_support::{pr, review, OLD};

#[test]
fn entries_sort_ready_first_and_newest_first_within_a_bucket() {
    let mut draft = pr(9);
    draft.is_draft = true;
    let mut entries = vec![
        entry(&pr(3), "main", Mergeable::Clean),
        entry(&draft, "main", Mergeable::Clean),
        entry(&pr(5), "main", Mergeable::Conflict { files: vec![] }),
        entry(&pr(7), "main", Mergeable::Clean),
    ];
    sort(&mut entries);
    let order: Vec<(Bucket, u64)> = entries.iter().map(|e| (e.bucket, e.number)).collect();
    assert_eq!(
        order,
        [
            (Bucket::NeedsReview, 7),
            (Bucket::NeedsReview, 3),
            (Bucket::Blocked, 5),
            (Bucket::Draft, 9)
        ]
    );
}

#[test]
fn an_entry_records_the_review_it_read_and_whether_it_is_stale() {
    let mut p = pr(1);
    let m = Marker {
        sha: OLD.to_owned(),
        lane: Lane::Docs,
        verdict: Verdict::Findings(2),
    };
    p.reviews
        .push(review(&m.to_string(), "2026-11-19T10:00:00Z"));
    let e = entry(&p, "main", Mergeable::Clean);
    assert!(e.stale);
    assert_eq!(
        e.review,
        Some(ReviewView {
            sha: OLD.to_owned(),
            lane: Lane::Docs,
            verdict: "findings:2".to_owned()
        })
    );
}

#[test]
fn the_board_entry_serializes_with_stable_names() {
    let e = entry(
        &pr(1),
        "main",
        Mergeable::Conflict {
            files: vec!["a.rs".to_owned()],
        },
    );
    let v = serde_json::to_value(&e).unwrap();
    assert_eq!(v["bucket"], "blocked");
    assert_eq!(v["lane"], "code");
    assert_eq!(v["mergeable"]["state"], "conflict");
    assert_eq!(v["mergeable"]["files"][0], "a.rs");
}
