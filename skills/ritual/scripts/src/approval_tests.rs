use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use crate::approval::{self, Ctx, Read, Source, Verdict};
use crate::cases::sha256_hex;
use crate::preflight_tests::write_exe;

const DESIGN: &str = "docs/adr/0001-x.md";
const BRANCH: &str = "feat/x";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// A repo with `main`, and `feat/x` carrying the design at `text`.
struct Repo {
    _tmp: tempfile::TempDir,
    dir: PathBuf,
    cn: PathBuf,
}

impl Repo {
    fn new(text: &str) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("repo");
        fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q"]);
        fs::write(dir.join("README.md"), "r\n").unwrap();
        git(&dir, &["add", "README.md"]);
        git(&dir, &["commit", "-qm", "init"]);
        git(&dir, &["checkout", "-qb", BRANCH]);
        let repo = Repo {
            cn: tmp.path().join("cn"),
            _tmp: tmp,
            dir,
        };
        repo.commit_design(text);
        git(&repo.dir, &["checkout", "-q", "main"]);
        repo
    }

    fn commit_design(&self, text: &str) -> String {
        let file = self.dir.join(DESIGN);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, text).unwrap();
        git(&self.dir, &["add", DESIGN]);
        git(&self.dir, &["commit", "-qm", "design"]);
        git(&self.dir, &["rev-parse", "HEAD"])
    }

    /// A stand-in `cn` that prints one epic, never the real tracker.
    fn epic(&self, approved: bool, description: &str) {
        let tasks = serde_json::json!([
            {"id": "t-other", "status": "open", "task_type": "task", "approved": null, "description": null},
            {"id": "t-1", "status": "open", "task_type": "epic", "approved": approved, "description": description},
        ]);
        let json = self.cn.with_extension("json");
        fs::write(&json, tasks.to_string()).unwrap();
        write_exe(&self.cn, &format!("#!/bin/sh\ncat '{}'\n", json.display()));
    }

    fn ctx(&self) -> Ctx {
        Ctx::new(
            self.dir.clone(),
            self.cn.clone(),
            Instant::now() + Duration::from_secs(30),
        )
    }

    fn check(&self) -> Verdict {
        approval::check(&mut self.ctx(), "t-1").unwrap()
    }
}

fn approved_line(text: &str) -> String {
    format!(
        "ritual-branch: {BRANCH}\nritual-design: {DESIGN}\nritual-approved: {DESIGN} sha256:{} by Ann",
        sha256_hex(text.as_bytes())
    )
}

#[test]
fn not_approved_in_chronis_is_unapproved() {
    let repo = Repo::new("v1\n");
    repo.epic(false, &approved_line("v1\n"));
    assert_eq!(repo.check(), Verdict::Unapproved);
}

#[test]
fn approved_without_a_line_is_missing_design() {
    let repo = Repo::new("v1\n");
    repo.epic(true, &format!("ritual-branch: {BRANCH}"));
    assert_eq!(repo.check(), Verdict::MissingDesign { design: None });
}

#[test]
fn unchanged_design_on_the_local_branch_is_approved() {
    let repo = Repo::new("v1\n");
    repo.epic(true, &approved_line("v1\n"));
    let verdict = repo.check();
    assert!(verdict.ok(), "{verdict:?}");
    assert!(verdict.describe().starts_with("approved: "));
}

#[test]
fn edited_design_is_changed_since_approval() {
    let repo = Repo::new("v1\n");
    git(&repo.dir, &["checkout", "-q", BRANCH]);
    repo.commit_design("v2\n");
    repo.epic(true, &approved_line("v1\n"));
    assert!(matches!(repo.check(), Verdict::Changed { .. }));
}

#[test]
fn newest_approved_line_wins() {
    let repo = Repo::new("v1\n");
    let old = approved_line("v0\n");
    repo.epic(true, &format!("{old}\n{}", approved_line("v1\n")));
    assert!(repo.check().ok());
}

#[test]
fn design_not_committed_on_the_branch_is_missing() {
    let repo = Repo::new("v1\n");
    let line =
        format!("ritual-branch: {BRANCH}\nritual-approved: docs/adr/nope.md sha256:00 by Ann");
    repo.epic(true, &line);
    assert_eq!(
        repo.check(),
        Verdict::MissingDesign {
            design: Some("docs/adr/nope.md".into())
        }
    );
}

#[test]
fn stale_local_branch_reads_the_newer_origin_tip() {
    let repo = Repo::new("v1\n");
    let old = git(&repo.dir, &["rev-parse", BRANCH]);
    git(&repo.dir, &["checkout", "-q", BRANCH]);
    let new = repo.commit_design("v2\n");
    git(&repo.dir, &["checkout", "-q", "main"]);
    git(
        &repo.dir,
        &["update-ref", &format!("refs/remotes/origin/{BRANCH}"), &new],
    );
    git(
        &repo.dir,
        &["update-ref", &format!("refs/heads/{BRANCH}"), &old],
    );
    repo.epic(true, &approved_line("v2\n"));
    match repo.check() {
        Verdict::Approved {
            source: Source::Ref { name, .. },
            ..
        } => assert_eq!(name, format!("refs/remotes/origin/{BRANCH}")),
        other => panic!("{other:?}"),
    }
}

#[test]
fn local_branch_ahead_of_origin_is_read() {
    let repo = Repo::new("v1\n");
    let old = git(&repo.dir, &["rev-parse", BRANCH]);
    git(
        &repo.dir,
        &["update-ref", &format!("refs/remotes/origin/{BRANCH}"), &old],
    );
    git(&repo.dir, &["checkout", "-q", BRANCH]);
    repo.commit_design("v2\n");
    git(&repo.dir, &["checkout", "-q", "main"]);
    repo.epic(true, &approved_line("v2\n"));
    match repo.check() {
        Verdict::Approved {
            source: Source::Ref { name, .. },
            ..
        } => assert_eq!(name, format!("refs/heads/{BRANCH}")),
        other => panic!("{other:?}"),
    }
}

#[test]
fn diverged_branches_report_both_digests_and_fail() {
    let repo = Repo::new("v1\n");
    let base = git(&repo.dir, &["rev-parse", BRANCH]);
    git(&repo.dir, &["checkout", "-q", BRANCH]);
    let remote = repo.commit_design("remote\n");
    git(&repo.dir, &["reset", "-q", "--hard", &base]);
    repo.commit_design("local\n");
    git(&repo.dir, &["checkout", "-q", "main"]);
    git(
        &repo.dir,
        &[
            "update-ref",
            &format!("refs/remotes/origin/{BRANCH}"),
            &remote,
        ],
    );
    repo.epic(true, &approved_line("local\n"));
    let verdict = repo.check();
    assert!(!verdict.ok());
    let text = verdict.describe();
    assert!(text.starts_with("diverged: "), "{text}");
    assert!(text.contains(&sha256_hex(b"local\n")), "{text}");
    assert!(text.contains(&sha256_hex(b"remote\n")), "{text}");
}

#[test]
fn no_branch_ref_falls_back_to_the_working_tree() {
    let repo = Repo::new("v1\n");
    fs::create_dir_all(repo.dir.join("docs/adr")).unwrap();
    fs::write(repo.dir.join(DESIGN), "wt\n").unwrap();
    let mut ctx = repo.ctx();
    assert_eq!(
        ctx.read_design(Some("feat/gone"), &format!("./{DESIGN}"))
            .unwrap(),
        Read::Found {
            digest: sha256_hex(b"wt\n"),
            source: Source::WorkingTree,
        }
    );
}

#[test]
fn digest_is_what_check_compares() {
    let repo = Repo::new("v1\n");
    repo.epic(
        false,
        &format!("ritual-branch: {BRANCH}\nritual-design: {DESIGN}"),
    );
    let (design, digest, _) = approval::digest(&mut repo.ctx(), "t-1", None).unwrap();
    assert_eq!(design, DESIGN);
    assert_eq!(digest, sha256_hex(b"v1\n"));
    repo.epic(
        true,
        &format!("ritual-branch: {BRANCH}\nritual-approved: {design} sha256:{digest} by Ann"),
    );
    assert!(repo.check().ok());
}

#[test]
fn unknown_epic_is_an_error() {
    let repo = Repo::new("v1\n");
    repo.epic(true, "");
    let err = approval::check(&mut repo.ctx(), "t-404").unwrap_err();
    assert!(err.contains("no task t-404"), "{err}");
}
