use crate::board::entry;
use crate::bucket::{Bucket, Mergeable, STACK_PROCEDURE};
use crate::lane::Lane;
use crate::marker::{Marker, Verdict};
use crate::model::{Label, Pr, NEEDS_IMPLEMENTATION};
use crate::test_support::{commit, pr, review, HEAD, OLD};

fn reviewed(mut p: Pr, sha: &str, verdict: Verdict) -> Pr {
    let m = Marker {
        sha: sha.to_owned(),
        lane: Lane::Code,
        verdict,
    };
    p.reviews
        .push(review(&m.to_string(), "2026-11-19T10:00:00Z"));
    p
}

fn bucket_of(p: &Pr, mergeable: Mergeable) -> (Bucket, Vec<String>) {
    let e = entry(p, "main", mergeable);
    (e.bucket, e.reasons)
}

#[test]
fn an_unreviewed_clean_pr_needs_review() {
    let (b, reasons) = bucket_of(&pr(1), Mergeable::Clean);
    assert_eq!(b, Bucket::NeedsReview);
    assert_eq!(reasons, ["not reviewed"]);
}

#[test]
fn a_clean_review_at_the_current_head_is_ready() {
    let (b, _) = bucket_of(&reviewed(pr(1), HEAD, Verdict::Clean), Mergeable::Clean);
    assert_eq!(b, Bucket::Ready);
}

fn unbuilt(mut p: Pr) -> Pr {
    p.labels.push(Label {
        name: NEEDS_IMPLEMENTATION.to_owned(),
    });
    p
}

#[test]
fn a_clean_reviewed_spec_waiting_for_its_implementation_is_not_ready() {
    let (b, reasons) = bucket_of(
        &unbuilt(reviewed(pr(1), HEAD, Verdict::Clean)),
        Mergeable::Clean,
    );
    assert_eq!(b, Bucket::NeedsImplementation);
    assert_eq!(
        reasons,
        ["needs implementation: merges only with the work it specifies"]
    );
}

#[test]
fn an_unreviewed_spec_waits_for_its_implementation_rather_than_a_review() {
    let (b, reasons) = bucket_of(&unbuilt(pr(1)), Mergeable::Clean);
    assert_eq!(b, Bucket::NeedsImplementation);
    assert_eq!(reasons.len(), 1, "{reasons:?}");
}

#[test]
fn a_spec_waiting_for_its_implementation_still_names_what_blocks_it() {
    let conflict = Mergeable::Conflict {
        files: vec!["docs/guides/a.md".to_owned()],
    };
    let (b, reasons) = bucket_of(&unbuilt(pr(1)), conflict);
    assert_eq!(b, Bucket::NeedsImplementation);
    assert_eq!(reasons[1], "conflicts with main in docs/guides/a.md");
}

#[test]
fn a_draft_spec_stays_a_draft_and_says_it_needs_implementation() {
    let mut p = unbuilt(pr(1));
    p.is_draft = true;
    let (b, reasons) = bucket_of(&p, Mergeable::Clean);
    assert_eq!(b, Bucket::Draft);
    assert!(
        reasons
            .iter()
            .any(|r| r.starts_with("needs implementation")),
        "{reasons:?}"
    );
}

#[test]
fn another_label_changes_nothing() {
    let mut p = reviewed(pr(1), HEAD, Verdict::Clean);
    p.labels.push(Label {
        name: "documentation".to_owned(),
    });
    assert_eq!(bucket_of(&p, Mergeable::Clean).0, Bucket::Ready);
}

#[test]
fn a_review_of_an_older_head_sends_the_pr_back_for_review() {
    let (b, reasons) = bucket_of(&reviewed(pr(1), OLD, Verdict::Clean), Mergeable::Clean);
    assert_eq!(b, Bucket::NeedsReview);
    assert!(
        reasons[0].starts_with("review is for bbbbbbbbb, head is aaaaaaaaa"),
        "{reasons:?}"
    );
}

#[test]
fn open_findings_at_the_current_head_block() {
    let (b, reasons) = bucket_of(
        &reviewed(pr(1), HEAD, Verdict::Findings(3)),
        Mergeable::Clean,
    );
    assert_eq!(b, Bucket::Blocked);
    assert_eq!(reasons, ["3 open findings at this head"]);
}

#[test]
fn a_conflict_blocks_even_a_clean_review_and_names_the_files() {
    let p = reviewed(pr(1), HEAD, Verdict::Clean);
    let (b, reasons) = bucket_of(
        &p,
        Mergeable::Conflict {
            files: vec!["a.rs".to_owned(), "b.rs".to_owned()],
        },
    );
    assert_eq!(b, Bucket::Blocked);
    assert_eq!(reasons, ["conflicts with main in a.rs, b.rs"]);
}

#[test]
fn an_unknown_mergeability_blocks_rather_than_passing() {
    let (b, reasons) = bucket_of(
        &reviewed(pr(1), HEAD, Verdict::Clean),
        Mergeable::Unknown {
            reason: "bad object".to_owned(),
        },
    );
    assert_eq!(b, Bucket::Blocked);
    assert_eq!(reasons, ["mergeability unknown: bad object"]);
}

#[test]
fn an_author_with_two_commits_blocks_until_collapsed() {
    let mut p = reviewed(pr(1), HEAD, Verdict::Clean);
    p.commits.push(commit(&["first-author"]));
    let (b, reasons) = bucket_of(&p, Mergeable::Clean);
    assert_eq!(b, Bucket::Blocked);
    assert_eq!(reasons, ["first-author has 2 commits; collapse to one"]);
}

#[test]
fn one_commit_per_author_with_two_authors_is_fine() {
    let mut p = reviewed(pr(1), HEAD, Verdict::Clean);
    p.commits.push(commit(&["second-author"]));
    assert_eq!(bucket_of(&p, Mergeable::Clean).0, Bucket::Ready);
}

#[test]
fn a_co_author_trailer_does_not_count_as_a_commit() {
    let mut p = reviewed(pr(1), HEAD, Verdict::Clean);
    p.commits = vec![commit(&["first-author", "claude"])];
    assert_eq!(bucket_of(&p, Mergeable::Clean).0, Bucket::Ready);
}

#[test]
fn blocking_reasons_come_first_and_review_reasons_follow() {
    let (b, reasons) = bucket_of(&pr(1), Mergeable::Conflict { files: vec![] });
    assert_eq!(b, Bucket::Blocked);
    assert_eq!(reasons, ["conflicts with main", "not reviewed"]);
}

#[test]
fn a_stacked_pr_is_blocked_and_pointed_at_the_stack_procedure() {
    let mut p = pr(1);
    p.base_ref_name = "feat/parent".to_owned();
    let (b, reasons) = bucket_of(
        &p,
        Mergeable::Unknown {
            reason: "not checked".to_owned(),
        },
    );
    assert_eq!(b, Bucket::Blocked);
    assert!(reasons[0].contains(STACK_PROCEDURE), "{reasons:?}");
    assert!(
        !reasons.iter().any(|r| r.contains("mergeability")),
        "{reasons:?}"
    );
}

#[test]
fn a_draft_stays_a_draft_and_lists_what_it_would_block_on() {
    let mut p = pr(1);
    p.is_draft = true;
    p.body = "## Test plan\n- [x] unit\n- [ ] hand-check\n  * [ ] evidence report\n".to_owned();
    p.commits.push(commit(&["second-author"]));
    p.commits.push(commit(&["second-author"]));
    let (b, reasons) = bucket_of(
        &p,
        Mergeable::Conflict {
            files: vec!["a.rs".to_owned()],
        },
    );
    assert_eq!(b, Bucket::Draft);
    assert_eq!(
        reasons,
        [
            "draft",
            "2 test-plan items unchecked",
            "conflicts with main in a.rs",
            "second-author has 2 commits; collapse to one",
            "not reviewed"
        ]
    );
}

#[test]
fn a_clean_draft_reviewed_at_its_head_says_only_draft() {
    let mut p = reviewed(pr(1), HEAD, Verdict::Clean);
    p.is_draft = true;
    assert_eq!(
        bucket_of(&p, Mergeable::Clean),
        (Bucket::Draft, vec!["draft".to_owned()])
    );
}

#[test]
fn contradicted_or_unparsed_doc_claims_block() {
    let (b, reasons) = bucket_of(
        &reviewed(pr(1), HEAD, Verdict::ClaimsFalse(1)),
        Mergeable::Clean,
    );
    assert_eq!(
        (b, reasons[0].as_str()),
        (Bucket::Blocked, "1 doc claims contradict production")
    );
    let (b, reasons) = bucket_of(
        &reviewed(pr(1), HEAD, Verdict::NeedsHuman),
        Mergeable::Clean,
    );
    assert_eq!(
        (b, reasons[0].as_str()),
        (Bucket::Blocked, "doc claims need a human check")
    );
}

#[test]
fn an_unreachable_catalog_asks_for_another_review_not_a_pass() {
    let (b, _) = bucket_of(
        &reviewed(pr(1), HEAD, Verdict::Unreachable),
        Mergeable::Clean,
    );
    assert_eq!(b, Bucket::NeedsReview);
}
