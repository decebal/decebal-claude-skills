//! State under `~/.local/state/hc-route/`: the HMAC key, the monthly decision
//! logs (one `write_all` per line under `flock` on `decisions.lock`), and
//! `limits.json`, which the same lock guards.

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

use rustix::fs::{FlockOperation, flock};
use serde_json::Value;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::crypto;
use crate::ctx::Ctx;

pub fn mkdir_private(path: &Path) -> std::io::Result<()> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
}

pub fn write_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    let mut f = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    std::fs::rename(tmp, path)
}

pub fn rfc3339(t: OffsetDateTime) -> String {
    t.format(&Rfc3339).expect("rfc3339 formats")
}

fn parse_rfc3339(s: &str) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(s, &Rfc3339).ok()
}

/// The 32-byte local key, created once with `O_CREAT|O_EXCL`. A process that
/// loses the creation race retries the read until all 32 bytes are present.
pub fn key(ctx: &Ctx) -> Result<Vec<u8>, String> {
    mkdir_private(&ctx.state).map_err(|e| e.to_string())?;
    let path = ctx.state.join("key");
    match OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
    {
        Ok(mut f) => {
            let k = crypto::random_bytes32().to_vec();
            f.write_all(&k).map_err(|e| e.to_string())?;
            f.sync_all().map_err(|e| e.to_string())?;
            Ok(k)
        }
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            for _ in 0..100 {
                let k = std::fs::read(&path).map_err(|e| e.to_string())?;
                if k.len() >= 32 {
                    return Ok(k[..32].to_vec());
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(format!("{}: key never reached 32 bytes", path.display()))
        }
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

pub struct Locked {
    _file: File,
}

pub fn lock(ctx: &Ctx) -> Result<Locked, String> {
    mkdir_private(&ctx.state).map_err(|e| e.to_string())?;
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(ctx.state.join("decisions.lock"))
        .map_err(|e| e.to_string())?;
    flock(&file, FlockOperation::LockExclusive).map_err(|e| e.to_string())?;
    Ok(Locked { _file: file })
}

fn month_file(ctx: &Ctx, t: OffsetDateTime) -> PathBuf {
    ctx.state.join(format!(
        "decisions-{:04}-{:02}.jsonl",
        t.year(),
        u8::from(t.month())
    ))
}

/// Appends one record as a single line.
pub fn append(ctx: &Ctx, record: &Value) -> Result<(), String> {
    let mut line = serde_json::to_string(record).map_err(|e| e.to_string())?;
    line.push('\n');
    let _guard = lock(ctx)?;
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(month_file(ctx, ctx.now()))
        .map_err(|e| e.to_string())?;
    f.write_all(line.as_bytes()).map_err(|e| e.to_string())
}

fn read_lines(path: &Path) -> Vec<Value> {
    let mut text = String::new();
    if File::open(path)
        .and_then(|mut f| f.read_to_string(&mut text))
        .is_err()
    {
        return Vec::new();
    }
    text.lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

/// Records from this month's file, then last month's.
pub fn recent(ctx: &Ctx) -> Vec<Value> {
    let now = ctx.now();
    let first = now.replace_day(1).expect("day 1 exists");
    let last_month = first - time::Duration::days(1);
    let mut out = read_lines(&month_file(ctx, last_month));
    out.extend(read_lines(&month_file(ctx, now)));
    out
}

/// Every record of one decision, oldest first.
pub fn records_for(ctx: &Ctx, id: &str) -> Vec<Value> {
    recent(ctx)
        .into_iter()
        .filter(|r| r["decision_id"] == id)
        .collect()
}

pub fn latest(records: &[Value], kind: &str) -> Option<Value> {
    records.iter().rev().find(|r| r["type"] == kind).cloned()
}

/// The newest decision for a lane of a batch.
pub fn find_by_lane(ctx: &Ctx, batch: &str, lane: &str) -> Option<String> {
    recent(ctx)
        .into_iter()
        .rev()
        .find(|r| r["type"] == "decision" && r["batch"] == batch && r["lane"] == lane)
        .and_then(|r| r["decision_id"].as_str().map(String::from))
}

pub fn decisions_in_batch(ctx: &Ctx, batch: &str) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for r in recent(ctx) {
        if r["type"] == "decision"
            && r["batch"] == batch
            && let Some(id) = r["decision_id"].as_str()
            && !ids.iter().any(|x| x == id)
        {
            ids.push(id.into());
        }
    }
    ids
}

/// `limits.json`: provider → RFC 3339 time its limit ends.
pub fn limits(ctx: &Ctx) -> BTreeMap<String, String> {
    std::fs::read(ctx.state.join("limits.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn is_limited(ctx: &Ctx, provider: &str) -> bool {
    limits(ctx)
        .get(provider)
        .and_then(|t| parse_rfc3339(t))
        .is_some_and(|until| until > ctx.now())
}

pub fn mark_limited(ctx: &Ctx, provider: &str) -> Result<(), String> {
    let _guard = lock(ctx)?;
    let mut map = limits(ctx);
    let until = ctx.now() + time::Duration::minutes(ctx.config.cooldown_min());
    map.insert(provider.into(), rfc3339(until));
    let data = serde_json::to_vec_pretty(&map).map_err(|e| e.to_string())?;
    write_private(&ctx.state.join("limits.json"), &data).map_err(|e| e.to_string())
}
