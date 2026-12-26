//! `hc-route gate` runs a command against a fresh checkout of a collected
//! lane under the lane's sandbox with no network; `hc-route land`
//! fast-forwards the orchestrator's branch once every condition holds.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

use crate::collect;
use crate::ctx::Ctx;
use crate::lane;
use crate::proc;
use crate::sandbox;
use crate::spool;
use crate::store;

const GATE_BUDGET: Duration = Duration::from_secs(300);

fn gate_record(ctx: &Ctx, id: &str) -> PathBuf {
    ctx.state.join("collected").join(format!("{id}.gate.json"))
}

fn collected(ctx: &Ctx, id: &str) -> Result<Value, String> {
    let p = ctx.collected_path(id);
    let b = std::fs::read(&p).map_err(|_| format!("{id} is not collected; run collect first"))?;
    serde_json::from_slice(&b).map_err(|e| format!("{}: {e}", p.display()))
}

fn ref_sha(ctx: &Ctx, wt: &Path, id: &str) -> Result<String, String> {
    lane::git(
        ctx,
        wt,
        &[
            "rev-parse",
            "--verify",
            &format!("refs/hc-route/{id}^{{commit}}"),
        ],
    )
}

pub fn gate(ctx: &Ctx, id: &str, cmd: &[String]) -> Result<(i32, proc::Output), String> {
    if cmd.is_empty() {
        return Err("gate needs a command after --".into());
    }
    let body = spool::read(ctx, id)?;
    let provider = body.advice.provider.clone().ok_or("not a pi lane")?;
    let wt = PathBuf::from(&body.worktree);
    let sha = ref_sha(ctx, &wt, id)?;
    let root = ctx.state.join("gates").join(id);
    let _ = std::fs::remove_dir_all(&root);
    store::mkdir_private(&root.join("tmp")).map_err(|e| e.to_string())?;
    let repo = root.join("repo");
    let repo_s = repo.display().to_string();
    let mode = if body.private {
        "--no-local"
    } else {
        "--shared"
    };
    lane::git(
        ctx,
        &root,
        &[
            "clone",
            "--template=",
            "--no-checkout",
            mode,
            &body.worktree,
            &repo_s,
        ],
    )?;
    lane::git(
        ctx,
        &repo,
        &[
            "fetch",
            "--no-tags",
            "--quiet",
            &body.worktree,
            &format!("refs/hc-route/{id}"),
        ],
    )?;
    lane::git(ctx, &repo, &["checkout", "--quiet", "--detach", &sha])?;
    lane::git(ctx, &repo, &["remote", "remove", "origin"])?;
    let target = wt.join("target");
    if target.is_dir() {
        let out = proc::run(
            Path::new("/bin/cp"),
            &[
                "-Rc",
                &target.display().to_string(),
                &repo.join("target").display().to_string(),
            ],
            None,
            None,
            None,
            Duration::from_secs(280),
        )
        .map_err(|e| format!("cp: {e}"))?;
        if !out.ok() {
            return Err(format!("cp -Rc target: {}", out.stderr.trim()));
        }
    }
    let vars = lane::vars(ctx, &root, &body, &provider)?;
    let settings = sandbox::offline(&provider, &vars)?;
    let settings_path = ctx.state.join("spool").join(format!("{id}.gate.json"));
    store::write_private(
        &settings_path,
        &serde_json::to_vec_pretty(&settings).expect("json"),
    )
    .map_err(|e| e.to_string())?;
    let out = collect::sandboxed(
        ctx,
        &settings_path,
        &root.join("tmp"),
        &repo,
        cmd,
        GATE_BUDGET,
    )?;
    let exit = out.code.unwrap_or(124);
    let rec = json!({"sha": sha, "command": cmd, "exit": exit, "ts": store::rfc3339(ctx.now())});
    store::write_private(
        &gate_record(ctx, id),
        &serde_json::to_vec_pretty(&rec).expect("json"),
    )
    .map_err(|e| e.to_string())?;
    store::append(
        ctx,
        &json!({"schema": 1, "type": "gate", "decision_id": id, "ts": rec["ts"], "sha": sha, "exit": exit}),
    )?;
    let _ = std::fs::remove_dir_all(&root);
    Ok((exit, out))
}

pub fn land(
    ctx: &Ctx,
    id: &str,
    review_clean: bool,
    reviewed_sensitive: bool,
) -> Result<Value, String> {
    let body = spool::read(ctx, id)?;
    let summary = collected(ctx, id)?;
    let wt = PathBuf::from(&body.worktree);
    let sha = ref_sha(ctx, &wt, id)?;
    let gate: Value = std::fs::read(gate_record(ctx, id))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .ok_or("no gate run recorded; run `hc-route gate` first")?;
    if gate["sha"] != sha.as_str() || gate["exit"] != 0 {
        return Err(format!("gates have not passed at {sha}"));
    }
    if !review_clean {
        return Err("land needs --review-clean after the end-of-batch Claude review".into());
    }
    let sensitive = summary["sensitive_paths"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if !sensitive.is_empty() && !reviewed_sensitive {
        return Err(format!(
            "sensitive paths need --reviewed-sensitive: {sensitive:?}"
        ));
    }
    let branch = lane::git(ctx, &wt, &["symbolic-ref", "--short", "HEAD"])?;
    if branch != body.branch {
        return Err(format!(
            "worktree is on `{branch}`, decision is for `{}`",
            body.branch
        ));
    }
    lane::git(ctx, &wt, &["merge", "--ff-only", "--quiet", &sha])?;
    let rec = json!({"schema": 1, "type": "land", "decision_id": id, "ts": store::rfc3339(ctx.now()),
                     "sha": sha, "branch": branch, "reviewed_sensitive": reviewed_sensitive});
    store::append(ctx, &rec)?;
    Ok(rec)
}
