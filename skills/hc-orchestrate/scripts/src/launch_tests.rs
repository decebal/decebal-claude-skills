use std::os::unix::fs::PermissionsExt;

use serde_json::Value;

use crate::advise;
use crate::launch::{self, EXIT_GUARD, EXIT_NONE, EXIT_REFUSED};
use crate::store;
use crate::testkit::{Kit, git, kit};

fn advise_id(k: &Kit, args: &advise::Args) -> String {
    let out = advise::run(&k.ctx, args, false).unwrap();
    out["decision_id"].as_str().unwrap().to_string()
}

fn mode(p: &std::path::Path) -> u32 {
    std::fs::metadata(p).unwrap().permissions().mode() & 0o777
}

#[test]
fn manual_pi_lane_builds_the_guarded_clone() {
    let k = kit();
    k.pass_checks();
    k.pi_loads();
    let id = advise_id(&k, &k.advise_args("lane-a", "pi:openai-codex:gpt-6.2-sol"));
    let done = launch::run(&k.ctx, &id, false).unwrap();
    assert_eq!(done.exit, 0, "{}", done.out);
    assert_eq!(done.out["status"], "launched");
    let lane = k.ctx.lane_dir(&id);
    let repo = lane.join("repo");
    assert_eq!(mode(&lane), 0o700);
    assert_eq!(git(&repo, &["remote"]), "");
    assert_eq!(git(&repo, &["config", "commit.gpgsign"]), "false");
    assert_eq!(git(&repo, &["config", "user.email"]), "owner@example.com");
    assert!(std::fs::read_to_string(repo.join(".git/objects/info/alternates")).is_ok());
    assert_eq!(
        git(&repo, &["rev-parse", "HEAD"]),
        git(&k.worktree, &["rev-parse", "HEAD"])
    );
    assert_eq!(
        std::fs::read_to_string(repo.join("target/debug/marker")).unwrap(),
        "built"
    );
    assert_eq!(
        std::fs::read_dir(repo.join(".git/hooks")).unwrap().count(),
        0
    );
    let auth: Value =
        serde_json::from_slice(&std::fs::read(lane.join("agent/auth.json")).unwrap()).unwrap();
    assert_eq!(
        auth.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["openai-codex"]
    );
    assert_eq!(mode(&lane.join("agent/auth.json")), 0o600);
    assert!(!lane.join("agent/models.json").exists());
    let settings: Value =
        serde_json::from_slice(&std::fs::read(lane.join("agent/settings.json")).unwrap()).unwrap();
    assert_eq!(settings["defaultProvider"], "openai-codex");
    assert_eq!(settings["defaultModel"], "gpt-6.2-sol");
    let task = std::fs::read_to_string(lane.join("task.md")).unwrap();
    assert!(task.contains("write the parser") && task.contains("owns src/parse.rs"));
    assert!(task.contains(&lane.join("report.md").display().to_string()));
    let policy: Value =
        serde_json::from_slice(&std::fs::read(lane.join("policy.json")).unwrap()).unwrap();
    assert_eq!(
        std::fs::read_to_string(lane.join("guard.ready"))
            .unwrap()
            .trim(),
        policy["nonce"]
    );
    let log = k.hc_log();
    assert!(log.starts_with("run --json --bg --outlive-parent --name lane-a"));
    assert!(!log.contains("--keep"));
    assert!(log.contains(&format!("@{}", lane.join("task.md").display())));
    assert!(
        launch::run(&k.ctx, &id, false).is_err(),
        "second launch without --resume"
    );
}

#[test]
fn ollama_lane_copies_only_the_ollama_models_entry() {
    let k = kit();
    k.pass_checks();
    k.pi_loads();
    let mut args = k.advise_args("lane-o", "pi:ollama:qwen3.6-64k");
    args.private = true;
    let id = advise_id(&k, &args);
    let done = launch::run(&k.ctx, &id, false).unwrap();
    assert_eq!(done.exit, 0, "{}", done.out);
    let lane = k.ctx.lane_dir(&id);
    let models: Value =
        serde_json::from_slice(&std::fs::read(lane.join("agent/models.json")).unwrap()).unwrap();
    assert_eq!(models["providers"].as_object().unwrap().len(), 1);
    assert!(
        !lane.join("repo/.git/objects/info/alternates").exists(),
        "private lane is --no-local"
    );
    assert!(k.hc_log().contains(" -ns "));
}

#[test]
fn guard_not_loaded_kills_then_removes() {
    let k = kit();
    k.pass_checks();
    let id = advise_id(&k, &k.advise_args("lane-g", "pi:xai:grok-4.7"));
    let done = launch::run(&k.ctx, &id, false).unwrap();
    assert_eq!(done.exit, EXIT_GUARD);
    assert_eq!(done.out["status"], "guard_not_loaded");
    let calls: Vec<String> = k
        .hc_log()
        .lines()
        .map(|l| l.split(' ').next().unwrap().to_string())
        .collect();
    assert_eq!(calls, ["run", "kill", "rm"]);
}

#[test]
fn manual_pi_refused_without_passing_checks() {
    let k = kit();
    k.pi_loads();
    let id = advise_id(&k, &k.advise_args("lane-c", "pi:openai-codex:gpt-6.2-sol"));
    let done = launch::run(&k.ctx, &id, false).unwrap();
    assert_eq!(done.exit, EXIT_REFUSED);
    assert_eq!(done.out["status"], "launch_failed");
    assert!(k.hc_log().is_empty());
    assert!(!k.ctx.lane_dir(&id).exists());
}

#[test]
fn ineligible_lane_launches_claude_even_with_manual_pi() {
    let k = kit();
    k.pass_checks();
    let mut args = k.advise_args("lane-r", "pi:openai-codex:gpt-6.2-sol");
    args.role = "reviewer".into();
    let id = advise_id(&k, &args);
    let recs = store::records_for(&k.ctx, &id);
    let d = store::latest(&recs, "decision").unwrap();
    assert_eq!(d["advice"]["reason"], "role");
    assert_eq!(d["agree"], false);
    let done = launch::run(&k.ctx, &id, false).unwrap();
    assert_eq!(
        (done.exit, &done.out["launched"]),
        (0, &Value::from("claude"))
    );
    assert_eq!(k.hc_log().trim(), "run claude");
    assert!(!k.ctx.lane_dir(&id).exists());
}

#[test]
fn private_lane_without_ollama_choice_exits_3() {
    let k = kit();
    let mut args = k.advise_args("lane-p", "claude");
    args.private = true;
    let out = advise::run(&k.ctx, &args, false).unwrap();
    assert_eq!(
        (out["runtime"].as_str(), out["reason"].as_str()),
        (Some("none"), Some("private_needs_owner"))
    );
    let done = launch::run(&k.ctx, out["decision_id"].as_str().unwrap(), false).unwrap();
    assert_eq!(done.exit, EXIT_NONE);
    assert!(k.hc_log().is_empty());
}

#[test]
fn decision_log_holds_no_plain_text() {
    let k = kit();
    let mut args = k.advise_args("lane-s", "claude");
    args.goal = "fix /Users/sentinel-x/zz-repo-sentinel parsing".into();
    args.task = "sentinel task".into();
    advise::run(&k.ctx, &args, false).unwrap();
    for f in std::fs::read_dir(&k.ctx.state).unwrap().flatten() {
        if f.file_name().to_string_lossy().starts_with("decisions-") {
            assert!(
                !std::fs::read_to_string(f.path())
                    .unwrap()
                    .contains("sentinel")
            );
        }
    }
}

#[test]
fn kill_switch_and_pattern_in_lane_file() {
    let k = kit();
    let out = advise::run(&k.ctx, &k.advise_args("lane-k", "pi:xai:grok-4.7"), true).unwrap();
    assert_eq!(
        (out["runtime"].as_str(), out["reason"].as_str()),
        (Some("claude"), Some("killed"))
    );
    let mut args = k.advise_args("lane-f", "pi:xai:grok-4.7");
    args.lane_file = k.lane_file("then publish the crate");
    let out = advise::run(&k.ctx, &args, false).unwrap();
    assert_eq!(out["reason"], "pattern");
    args.lane_file = k.root.join("missing.md").display().to_string();
    let out = advise::run(&k.ctx, &args, false).unwrap();
    assert_eq!(out["reason"], "brief_unreadable");
}

#[test]
fn resume_rearms_with_a_new_nonce_and_no_task() {
    let k = kit();
    k.pass_checks();
    k.pi_loads();
    let id = advise_id(&k, &k.advise_args("lane-z", "pi:xai:grok-4.7"));
    assert_eq!(launch::run(&k.ctx, &id, false).unwrap().exit, 0);
    let lane = k.ctx.lane_dir(&id);
    let first = std::fs::read_to_string(lane.join("guard.ready")).unwrap();
    let done = launch::run(&k.ctx, &id, true).unwrap();
    assert_eq!(done.exit, 0, "{}", done.out);
    let second = std::fs::read_to_string(lane.join("guard.ready")).unwrap();
    assert_ne!(first, second);
    let last = k.hc_log().lines().last().unwrap().to_string();
    assert!(!last.contains("task.md") && last.contains(&format!("--session-id {id}")));
}
