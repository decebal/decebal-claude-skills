//! `hc-route wait`: returns when a lane's `report.md` has been unchanged for
//! `report_stable`, when its terminal exits, or at the timeout.

use std::time::{Duration, Instant, SystemTime};

use serde_json::{Value, json};

use crate::ctx::Ctx;
use crate::launch;
use crate::spool;
use crate::store;

pub const DEFAULT_TIMEOUT: u64 = 180;
pub const MAX_TIMEOUT: u64 = 300;

struct Watch {
    id: String,
    terminal: Option<String>,
    seen: Option<(SystemTime, u64)>,
    stable_since: Option<Instant>,
}

/// A terminal is gone when `hc get` fails or reports any state but `live`.
pub fn terminal_exited(ctx: &Ctx, terminal: &str) -> bool {
    match launch::hc(ctx, &["get", terminal, "--json"]) {
        Ok(out) if out.ok() => serde_json::from_str::<Value>(out.stdout.trim())
            .map(|v| v["state"] != "live")
            .unwrap_or(true),
        _ => true,
    }
}

fn step(ctx: &Ctx, w: &mut Watch) -> Option<&'static str> {
    let report = ctx.lane_dir(&w.id).join("report.md");
    if let Ok(meta) = std::fs::symlink_metadata(&report) {
        let now = (
            meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            meta.len(),
        );
        if meta.is_file() && w.seen == Some(now) {
            if w.stable_since
                .is_some_and(|t| t.elapsed() >= ctx.report_stable)
            {
                return Some("report");
            }
        } else {
            w.seen = Some(now);
            w.stable_since = Some(Instant::now());
        }
    }
    if let Some(t) = &w.terminal
        && terminal_exited(ctx, t)
    {
        return Some("exited");
    }
    None
}

fn pending_pi_lanes(ctx: &Ctx, batch: &str) -> Vec<String> {
    store::decisions_in_batch(ctx, batch)
        .into_iter()
        .filter(|id| {
            let recs = store::records_for(ctx, id);
            store::latest(&recs, "outcome").is_none()
                && store::latest(&recs, "launch")
                    .is_some_and(|l| l["launched"] == "pi" && l["status"] == "launched")
        })
        .collect()
}

pub fn run(
    ctx: &Ctx,
    ids: Vec<String>,
    batch: Option<&str>,
    timeout: u64,
) -> Result<Value, String> {
    let timeout = Duration::from_secs(timeout.min(MAX_TIMEOUT));
    let ids = match batch {
        Some(b) => pending_pi_lanes(ctx, b),
        None => ids,
    };
    if ids.is_empty() {
        return Ok(json!({"state": "nothing_to_wait_for"}));
    }
    let mut watches: Vec<Watch> = ids
        .into_iter()
        .map(|id| {
            let terminal = spool::read(ctx, &id).ok().and_then(|b| b.terminal);
            Watch {
                id,
                terminal,
                seen: None,
                stable_since: None,
            }
        })
        .collect();
    let deadline = Instant::now() + timeout;
    loop {
        for w in &mut watches {
            if let Some(state) = step(ctx, w) {
                return Ok(json!({"decision_id": w.id, "state": state}));
            }
        }
        if Instant::now() >= deadline {
            return Ok(json!({"state": "timeout"}));
        }
        std::thread::sleep(ctx.poll);
    }
}
