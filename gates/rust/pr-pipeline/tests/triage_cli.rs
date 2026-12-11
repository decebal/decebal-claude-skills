#![cfg(unix)]

mod common;

use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

/// A `gh` on PATH. `pr list` prints `payload` and exits with `code`; `pr view`
/// gives PR 5 two commits by one author and every other PR one.
fn fake_gh(bin: &Path, payload: &str, code: i32) {
    fs::create_dir_all(bin).unwrap();
    let data = bin.join("payload.json");
    fs::write(&data, payload).unwrap();
    let one = r#"{"authors":[{"login":"first-author"}]}"#;
    let script = bin.join("gh");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\n\
             if [ \"$2\" = view ]; then\n\
             if [ \"$3\" = 5 ]; then echo '{{\"commits\":[{one},{one}]}}'; else echo '{{\"commits\":[{one}]}}'; fi\n\
             exit 0\nfi\n\
             cat '{}'\nexit {code}\n",
            data.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
}

fn pipeline(bin: &Path, args: &[&str]) -> Output {
    let path = format!("{}:{}", bin.display(), env::var("PATH").unwrap_or_default());
    Command::new(env!("CARGO_BIN_EXE_pr-pipeline"))
        .args(args)
        .env("PATH", path)
        .output()
        .unwrap()
}

fn pr_json(number: u64, head: &str, draft: bool, review_body: &str) -> String {
    pr_json_by(number, "first-author", head, draft, review_body)
}

fn pr_json_by(number: u64, author: &str, head: &str, draft: bool, review_body: &str) -> String {
    format!(
        r#"{{"number":{number},"title":"PR {number}","url":"https://github.com/o/r/pull/{number}",
        "author":{{"login":"{author}"}},"isDraft":{draft},"baseRefName":"main","headRefOid":"{head}",
        "changedFiles":1,"files":[{{"path":"src/lib.rs"}}],
        "commits":[{{"authors":[{{"login":"first-author"}}]}}],
        "reviews":[{{"body":"{review_body}","submittedAt":"2026-11-19T10:00:00Z"}}]}}"#
    )
}

fn bucket_of(board: &Value, number: u64) -> &str {
    board["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["number"] == number)
        .and_then(|e| e["bucket"].as_str())
        .unwrap()
}

#[test]
fn triage_buckets_real_branches_and_render_writes_the_page() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    fs::create_dir_all(&repo).unwrap();
    let r = common::repo(&repo);
    let marker = format!(
        "<!-- pr-pipeline sha={} lane=code verdict=clean -->",
        r.clean
    );
    let spec = pr_json(6, &r.clean, false, &marker).replace(
        r#""reviews":"#,
        r#""labels":[{"name":"needs-implementation"}],"reviews":"#,
    );
    let payload = format!(
        "[{},{},{},{},{},{spec}]",
        pr_json(1, &r.clean, false, ""),
        pr_json(2, &r.conflict, false, ""),
        pr_json(3, &r.clean, true, ""),
        pr_json(4, &r.clean, false, &marker),
        pr_json(5, &r.clean, false, &marker),
    );
    let bin = tmp.path().join("bin");
    fake_gh(&bin, &payload, 0);
    let board_path: PathBuf = tmp.path().join("state/board.json");
    let html_path = tmp.path().join("state/board.html");

    let out = pipeline(
        &bin,
        &[
            "triage",
            "--repo",
            "o/r",
            "--git-dir",
            repo.to_str().unwrap(),
            "--no-fetch",
            "--out",
            board_path.to_str().unwrap(),
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout)
        .starts_with("1 ready, 1 need review, 1 need implementation, 2 blocked, 1 drafts"));

    let board: Value = serde_json::from_slice(&fs::read(&board_path).unwrap()).unwrap();
    assert_eq!(board["trunk_sha"], r.main.as_str());
    assert_eq!(bucket_of(&board, 1), "needs-review");
    assert_eq!(bucket_of(&board, 2), "blocked");
    assert_eq!(bucket_of(&board, 3), "draft");
    assert_eq!(bucket_of(&board, 4), "ready");
    assert_eq!(
        bucket_of(&board, 5),
        "blocked",
        "commits come from gh pr view"
    );
    assert_eq!(
        bucket_of(&board, 6),
        "needs-implementation",
        "a reviewed-clean spec waits for its implementation"
    );

    let out = pipeline(
        &bin,
        &[
            "render",
            "--board",
            board_path.to_str().unwrap(),
            "--out",
            html_path.to_str().unwrap(),
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let html = fs::read_to_string(&html_path).unwrap();
    assert!(html.contains("conflicts with main in a.txt"));
    assert!(html.contains("<section class=\"needs-implementation\"><h2>Needs implementation"));
}

#[test]
fn author_filter_keeps_only_peer_prs_and_checks_their_drafts_against_main() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    fs::create_dir_all(&repo).unwrap();
    let r = common::repo(&repo);
    let payload = format!(
        "[{},{},{}]",
        pr_json_by(1, "first-author", &r.clean, false, ""),
        pr_json_by(2, "second-author", &r.conflict, true, ""),
        pr_json_by(3, "third-author", &r.clean, false, ""),
    );
    let bin = tmp.path().join("bin");
    fake_gh(&bin, &payload, 0);
    let board_path = tmp.path().join("board.json");
    let out = pipeline(
        &bin,
        &[
            "triage",
            "--repo",
            "o/r",
            "--git-dir",
            repo.to_str().unwrap(),
            "--no-fetch",
            "--author",
            "second-author,third-author",
            "--out",
            board_path.to_str().unwrap(),
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let board: Value = serde_json::from_slice(&fs::read(&board_path).unwrap()).unwrap();
    let entries = board["entries"].as_array().unwrap();
    let numbers: Vec<u64> = entries
        .iter()
        .map(|e| e["number"].as_u64().unwrap())
        .collect();
    assert_eq!(numbers, [3, 2]);
    let draft = entries.iter().find(|e| e["number"] == 2).unwrap();
    assert_eq!(draft["bucket"], "draft");
    assert_eq!(draft["reasons"][1], "conflicts with main in a.txt");
}

#[test]
fn a_gh_failure_exits_2_and_writes_no_board() {
    let tmp = tempfile::tempdir().unwrap();
    let bin = tmp.path().join("bin");
    fake_gh(&bin, "", 1);
    let board_path = tmp.path().join("board.json");
    let out = pipeline(
        &bin,
        &[
            "triage",
            "--repo",
            "o/r",
            "--no-fetch",
            "--out",
            board_path.to_str().unwrap(),
        ],
    );
    assert_eq!(out.status.code(), Some(2));
    assert!(!board_path.exists());
}

#[test]
fn the_marker_command_prints_a_line_triage_reads_back() {
    let tmp = tempfile::tempdir().unwrap();
    let sha = "f7ffa65a95e299c8b4da1324776110b216b9c77b";
    let out = pipeline(
        tmp.path(),
        &[
            "marker",
            "--sha",
            sha,
            "--lane",
            "docs",
            "--verdict",
            "claims-false:2",
        ],
    );
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        format!("<!-- pr-pipeline sha={sha} lane=docs verdict=claims-false:2 -->")
    );
    let bad = pipeline(
        tmp.path(),
        &[
            "marker",
            "--sha",
            "xyz",
            "--lane",
            "code",
            "--verdict",
            "clean",
        ],
    );
    assert_eq!(bad.status.code(), Some(2));
}
