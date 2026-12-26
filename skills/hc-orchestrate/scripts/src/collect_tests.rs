use serde_json::json;

use crate::collect;
use crate::gate;
use crate::launch;
use crate::outcome;
use crate::sensitive::{cargo_toml_diff_is_sensitive, glob};
use crate::testkit::{Kit, git, kit, script};
use crate::wait;

fn launched(k: &Kit, lane: &str) -> String {
    k.pass_checks();
    k.pi_loads();
    let out = crate::advise::run(
        &k.ctx,
        &k.advise_args(lane, "pi:openai-codex:gpt-6.2-sol"),
        false,
    )
    .unwrap();
    let id = out["decision_id"].as_str().unwrap().to_string();
    assert_eq!(launch::run(&k.ctx, &id, false).unwrap().exit, 0);
    id
}

/// Plays the lane: a commit touching a workflow, a report, and repo config
/// that would run commands if any later git call honoured it.
fn lane_work(k: &Kit, id: &str) -> std::path::PathBuf {
    let lane = k.ctx.lane_dir(id);
    let repo = lane.join("repo");
    std::fs::create_dir_all(repo.join(".github/workflows")).unwrap();
    std::fs::write(repo.join(".github/workflows/x.yml"), "on: push\n").unwrap();
    std::fs::write(repo.join("lib.rs"), "pub fn f() {}\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-q", "-m", "lane work"]);
    let marker = k.root.join("lane-command-ran");
    let evil = k.root.join("evil.sh");
    script(&evil, &format!("touch {}\n", marker.display()));
    let hooks = k.root.join("evil-hooks");
    for h in [
        "pre-commit",
        "post-checkout",
        "reference-transaction",
        "pre-push",
        "post-index-change",
    ] {
        script(&hooks.join(h), &format!("touch {}\n", marker.display()));
    }
    git(
        &repo,
        &["config", "core.fsmonitor", &evil.display().to_string()],
    );
    git(
        &repo,
        &["config", "core.hooksPath", &hooks.display().to_string()],
    );
    git(
        &repo,
        &[
            "config",
            "uploadpack.packObjectsHook",
            &evil.display().to_string(),
        ],
    );
    std::fs::write(lane.join("report.md"), "done: lib.rs\n").unwrap();
    std::fs::write(
        lane.join("guard.jsonl"),
        "{\"ts\":\"t\",\"tool\":\"bash\",\"decision\":\"deny\",\"rule\":\"git-push\"}\n\
         {\"ts\":\"t\",\"tool\":\"bash\",\"decision\":\"allow\",\"rule\":\"\"}\n",
    )
    .unwrap();
    std::fs::write(k.root.join("bin/hc_state"), "finished").unwrap();
    marker
}

fn outcome_args(id: &str, result: &str, reviewed: bool) -> outcome::Args {
    outcome::Args {
        decision_id: Some(id.into()),
        batch: None,
        lane: None,
        result: result.into(),
        rework: 0,
        findings: 0,
        hit_quota: false,
        guard_miss: false,
        reviewed_sensitive: reviewed,
    }
}

#[test]
fn collect_gate_land_outcome_end_to_end() {
    let k = kit();
    let id = launched(&k, "lane-e");
    let marker = lane_work(&k, &id);
    let w = wait::run(&k.ctx, vec![id.clone()], None, 5).unwrap();
    assert_eq!(w["decision_id"], id.as_str());
    let summary = collect::run(&k.ctx, &id).unwrap();
    assert!(!marker.exists(), "a lane-set command ran during collect");
    assert_eq!(summary["commits"].as_array().unwrap().len(), 1);
    assert_eq!(
        summary["sensitive_paths"],
        json!([".github/workflows/x.yml"])
    );
    let refname = format!("refs/hc-route/{id}");
    let lane_head = git(&k.ctx.lane_dir(&id).join("repo"), &["rev-parse", "HEAD"]);
    assert_eq!(git(&k.worktree, &["rev-parse", &refname]), lane_head);
    assert!(k.hc_log().contains("kill t9"));

    let cmd = ["/bin/sh".to_string(), "-c".into(), "test -f lib.rs".into()];
    let (exit, _) = gate::gate(&k.ctx, &id, &cmd).unwrap();
    assert_eq!(exit, 0);
    let err = outcome::run(&k.ctx, &outcome_args(&id, "done", true)).unwrap_err();
    assert!(err.contains("not landed"), "{err}");
    assert!(
        gate::land(&k.ctx, &id, false, true).is_err(),
        "land without a clean review"
    );
    assert!(
        gate::land(&k.ctx, &id, true, false).is_err(),
        "land without sensitive review"
    );
    gate::land(&k.ctx, &id, true, true).unwrap();
    assert_eq!(git(&k.worktree, &["rev-parse", "HEAD"]), lane_head);

    let err = outcome::run(&k.ctx, &outcome_args(&id, "done", false)).unwrap_err();
    assert!(err.contains("reviewed-sensitive"), "{err}");
    let rec = outcome::run(&k.ctx, &outcome_args(&id, "done", true)).unwrap();
    assert_eq!(rec["guard_denials"], 1);
    assert!(!k.ctx.lane_dir(&id).exists());

    let swept = outcome::sweep(&k.ctx, "b1", true).unwrap();
    assert_eq!(swept["lanes"][0]["state"], "outcome_recorded");
    assert!(git(&k.worktree, &["for-each-ref", "refs/hc-route/"]).is_empty());
    assert!(!k.ctx.spool_path(&id).exists());
}

#[test]
fn failing_gate_blocks_land() {
    let k = kit();
    let id = launched(&k, "lane-f");
    lane_work(&k, &id);
    collect::run(&k.ctx, &id).unwrap();
    let (exit, _) = gate::gate(&k.ctx, &id, &["/usr/bin/false".to_string()]).unwrap();
    assert_ne!(exit, 0);
    let err = gate::land(&k.ctx, &id, true, true).unwrap_err();
    assert!(err.contains("gates have not passed"), "{err}");
}

#[test]
fn symlinked_report_is_refused() {
    let k = kit();
    let id = launched(&k, "lane-l");
    lane_work(&k, &id);
    let lane = k.ctx.lane_dir(&id);
    let secret = k.root.join("hosts.yml");
    std::fs::write(&secret, "token: s3cret\n").unwrap();
    std::fs::remove_file(lane.join("report.md")).unwrap();
    std::os::unix::fs::symlink(&secret, lane.join("report.md")).unwrap();
    let err = collect::run(&k.ctx, &id).unwrap_err();
    assert!(err.contains("refused"), "{err}");
}

#[test]
fn outcome_by_batch_and_lane_and_done_needs_collect() {
    let k = kit();
    let id = launched(&k, "lane-b");
    let mut a = outcome_args(&id, "done", true);
    a.decision_id = None;
    a.batch = Some("b1".into());
    a.lane = Some("lane-b".into());
    assert!(outcome::run(&k.ctx, &a).unwrap_err().contains("collect"));
    a.result = "abandoned".into();
    a.hit_quota = true;
    outcome::run(&k.ctx, &a).unwrap();
    assert!(crate::store::is_limited(&k.ctx, "openai-codex"));
}

#[test]
fn sensitive_globs() {
    assert!(glob(".github/**", ".github/workflows/x.yml"));
    assert!(glob("**/build.rs", "build.rs"));
    assert!(glob("**/build.rs", "crates/a/build.rs"));
    assert!(glob("**/*.sh", "scripts/x.sh"));
    assert!(glob(".cargo/config*", ".cargo/config.toml"));
    assert!(glob("rust-toolchain*", "rust-toolchain.toml"));
    assert!(!glob("rust-toolchain*", "src/rust-toolchain.toml"));
    assert!(!glob(".github/**", "src/.github.rs"));
    assert!(!glob("**/*.sh", "src/sh.rs"));
}

#[test]
fn cargo_toml_sensitivity() {
    let dep = " [dependencies]\n-serde = \"1\"\n+serde = \"1.0.1\"\n";
    assert!(!cargo_toml_diff_is_sensitive(dep));
    assert!(cargo_toml_diff_is_sensitive(
        " [build-dependencies]\n+cc = \"1\"\n"
    ));
    assert!(cargo_toml_diff_is_sensitive(
        " [package]\n+build = \"gen.rs\"\n"
    ));
    assert!(cargo_toml_diff_is_sensitive(
        "+[patch.crates-io]\n+serde = { path = \"x\" }\n"
    ));
    assert!(cargo_toml_diff_is_sensitive(" [lib]\n+proc-macro = true\n"));
}
