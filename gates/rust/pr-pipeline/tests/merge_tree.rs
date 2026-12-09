#![cfg(unix)]

mod common;

use std::time::Duration;

use pr_pipeline::bucket::Mergeable;
use pr_pipeline::git::{merge_tree, rev_parse};

const DEADLINE: Duration = Duration::from_secs(30);

#[test]
fn a_branch_that_merges_cleanly_is_clean() {
    let dir = tempfile::tempdir().unwrap();
    let r = common::repo(dir.path());
    assert_eq!(
        merge_tree(dir.path(), &r.main, &r.clean, DEADLINE),
        Mergeable::Clean
    );
}

#[test]
fn a_conflicting_branch_names_the_conflicted_file() {
    let dir = tempfile::tempdir().unwrap();
    let r = common::repo(dir.path());
    assert_eq!(
        merge_tree(dir.path(), &r.main, &r.conflict, DEADLINE),
        Mergeable::Conflict {
            files: vec!["a.txt".to_owned()]
        }
    );
}

#[test]
fn a_commit_git_does_not_have_is_unknown_never_clean() {
    let dir = tempfile::tempdir().unwrap();
    let r = common::repo(dir.path());
    let missing = "0123456789abcdef0123456789abcdef01234567";
    assert!(matches!(
        merge_tree(dir.path(), &r.main, missing, DEADLINE),
        Mergeable::Unknown { .. }
    ));
}

#[test]
fn rev_parse_resolves_the_trunk_ref_and_refuses_a_missing_one() {
    let dir = tempfile::tempdir().unwrap();
    let r = common::repo(dir.path());
    assert_eq!(rev_parse(dir.path(), "origin/main", DEADLINE), Ok(r.main));
    assert!(rev_parse(dir.path(), "origin/nope", DEADLINE).is_err());
}
