//! `hc-route outcome` records how a lane ended and removes its lane
//! directory; `hc-route sweep` lists and removes a batch's leftovers.

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::collect;
use crate::ctx::Ctx;
use crate::lane;
use crate::spool;
use crate::store;

pub const RESULTS: [&str; 4] = ["done", "failed", "blocked", "abandoned"];

pub struct Args {
    pub decision_id: Option<String>,
    pub batch: Option<String>,
    pub lane: Option<String>,
    pub result: String,
    pub rework: u32,
    pub findings: u32,
    pub hit_quota: bool,
    pub guard_miss: bool,
    pub reviewed_sensitive: bool,
}

fn guard_denials(ctx: &Ctx, id: &str) -> Result<usize, String> {
    let max = ctx.runtimes.collect.max_bytes;
    let copy = ctx
        .state
        .join("collected")
        .join(format!("{id}.guard.jsonl"));
    let data = match collect::read_capped(&copy, max)? {
        Some(d) => Some(d),
        None => collect::read_capped(&ctx.lane_dir(id).join("guard.jsonl"), max)?,
    };
    Ok(data.map_or(0, |d| {
        String::from_utf8_lossy(&d)
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter(|v| v["decision"] == "deny")
            .count()
    }))
}

pub fn resolve(
    ctx: &Ctx,
    id: Option<&str>,
    batch: Option<&str>,
    lane: Option<&str>,
) -> Result<String, String> {
    match (id, batch, lane) {
        (Some(id), _, _) => Ok(id.into()),
        (None, Some(b), Some(l)) => store::find_by_lane(ctx, b, l)
            .ok_or_else(|| format!("no decision for lane `{l}` of batch `{b}` this month or last")),
        _ => Err("give --decision-id, or --batch and --lane".into()),
    }
}

pub fn run(ctx: &Ctx, a: &Args) -> Result<Value, String> {
    if !RESULTS.contains(&a.result.as_str()) {
        return Err(format!("--result must be one of {RESULTS:?}"));
    }
    let id = resolve(
        ctx,
        a.decision_id.as_deref(),
        a.batch.as_deref(),
        a.lane.as_deref(),
    )?;
    let recs = store::records_for(ctx, &id);
    store::latest(&recs, "decision")
        .ok_or_else(|| format!("{id}: no decision this month or last"))?;
    let launch = store::latest(&recs, "launch");
    let pi_launched = launch.as_ref().is_some_and(|l| l["launched"] == "pi");
    let summary: Option<Value> = std::fs::read(ctx.collected_path(&id))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());
    if a.result == "done" && pi_launched && summary.is_none() {
        return Err(format!(
            "{id}: a pi lane is done only after `hc-route collect`"
        ));
    }
    let has_commits = summary
        .as_ref()
        .and_then(|s| s["commits"].as_array())
        .is_some_and(|c| !c.is_empty());
    if a.result == "done" && has_commits && store::latest(&recs, "land").is_none() {
        return Err(format!(
            "{id}: the lane's commits are not landed; run `hc-route land` before recording done"
        ));
    }
    let sensitive: Vec<Value> = summary
        .as_ref()
        .and_then(|s| s["sensitive_paths"].as_array().cloned())
        .unwrap_or_default();
    if a.result == "done" && !sensitive.is_empty() && !a.reviewed_sensitive {
        return Err(format!(
            "{id}: refusing done; sensitive paths need --reviewed-sensitive: {sensitive:?}"
        ));
    }
    let denials = guard_denials(ctx, &id)?;
    if a.hit_quota {
        let provider = launch
            .as_ref()
            .and_then(|l| l["provider"].as_str().map(String::from))
            .ok_or("--hit-quota needs a launched provider")?;
        store::mark_limited(ctx, &provider)?;
    }
    let rec = json!({
        "schema": 1, "type": "outcome", "decision_id": id, "ts": store::rfc3339(ctx.now()),
        "result": a.result, "rework": a.rework, "findings": a.findings,
        "guard_denials": denials, "guard_miss": a.guard_miss, "hit_quota": a.hit_quota,
        "sensitive_paths": sensitive, "reviewed_sensitive": a.reviewed_sensitive,
    });
    store::append(ctx, &rec)?;
    let dir = ctx.lane_dir(&id);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    Ok(rec)
}

pub fn sweep(ctx: &Ctx, batch: &str, apply: bool) -> Result<Value, String> {
    let mut rows = Vec::new();
    for id in store::decisions_in_batch(ctx, batch) {
        let recs = store::records_for(ctx, &id);
        let has_outcome = store::latest(&recs, "outcome").is_some();
        let lane_dir = ctx.lane_dir(&id);
        let spool_path = ctx.spool_path(&id);
        let body = spool::read(ctx, &id).ok();
        let worktree = body.as_ref().map(|b| PathBuf::from(&b.worktree));
        let refname = format!("refs/hc-route/{id}");
        let has_ref = worktree.as_ref().is_some_and(|wt| {
            lane::git(ctx, wt, &["rev-parse", "--verify", "--quiet", &refname]).is_ok()
        });
        let mut removed = Vec::new();
        if apply && has_outcome {
            if lane_dir.exists() && std::fs::remove_dir_all(&lane_dir).is_ok() {
                removed.push("lane");
            }
            if has_ref
                && let Some(wt) = &worktree
                && lane::git(ctx, wt, &["update-ref", "-d", &refname]).is_ok()
            {
                removed.push("ref");
            }
            for suffix in ["json", "offline.json", "gate.json"] {
                let _ =
                    std::fs::remove_file(ctx.state.join("spool").join(format!("{id}.{suffix}")));
            }
            removed.push("spool");
        }
        rows.push(json!({
            "decision_id": id,
            "state": if has_outcome { "outcome_recorded" } else { "open" },
            "lane_dir": lane_dir.exists().then(|| lane_dir.display().to_string()),
            "spool": spool_path.exists().then(|| spool_path.display().to_string()),
            "ref": has_ref.then_some(refname),
            "removed": removed,
        }));
    }
    Ok(json!({"batch": batch, "apply": apply, "lanes": rows}))
}
