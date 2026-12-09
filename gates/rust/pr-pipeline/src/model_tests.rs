use crate::model::Pr;

#[test]
fn a_gh_pr_list_entry_parses_and_unknown_fields_are_ignored() {
    let json = r#"[{
        "number": 1956, "title": "t", "url": "u", "isDraft": true,
        "author": {"id": "x", "is_bot": false, "login": "first-author", "name": "D"},
        "baseRefName": "main", "headRefOid": "f7ffa65a95e299c8b4da1324776110b216b9c77b",
        "changedFiles": 75, "files": [{"path": "docs/README.md", "additions": 4, "deletions": 0}],
        "commits": [{"oid": "1", "authors": [{"login": "first-author", "email": "d@x", "name": "D"}]}],
        "reviews": [{"author": {"login": "second-author"}, "body": "b", "state": "COMMENTED", "submittedAt": "2026-11-18T10:00:00Z"}],
        "mergeable": "CONFLICTING"
    }]"#;
    let prs: Vec<Pr> = serde_json::from_str(json).unwrap();
    let p = &prs[0];
    assert_eq!((p.number, p.is_draft, p.changed_files), (1956, true, 75));
    assert_eq!(p.reviews[0].author.login, "second-author");
    assert_eq!(p.commits_per_author().get("first-author"), Some(&1));
}

#[test]
fn a_commit_author_without_a_login_is_counted_by_email() {
    let json = r#"{"number": 1, "baseRefName": "main", "headRefOid": "a",
        "commits": [{"authors": [{"login": "", "email": "bot@example.com", "name": "Bot"}]},
                    {"authors": [{"email": "bot@example.com"}]}]}"#;
    let p: Pr = serde_json::from_str(json).unwrap();
    assert_eq!(p.commits_per_author().get("bot@example.com"), Some(&2));
}
