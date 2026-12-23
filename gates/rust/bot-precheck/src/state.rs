//! The saved state of one job, all under the state dir:
//!
//! - `<name>`: hash of the last output a bot run acknowledged.
//! - `<name>.pending`: `<hash> <first seen, unix secs> <runs let through>` for an
//!   output that differs from the acknowledged one.
//! - `<name>.out`: the newest output, for the bot to read.
//!
//! A change stays pending until the bot runs `bot-precheck ack <name>`, so a run
//! that fails (a rate limit, a crash) is retried on the next check instead of
//! the change being lost.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// A pending change is let through to a run.
    Changed,
    /// Same output as the last acknowledged run.
    Unchanged,
    /// Only whitespace; the acknowledged state still counts.
    Empty,
    /// The change is newer than the settle time; checked again next time.
    Settling,
    /// The change was let through `tries` times without an ack.
    GaveUp,
}

#[derive(Debug, Clone, Copy)]
pub struct Policy {
    /// Seconds an output must stay the same before a run is let through.
    pub settle_secs: u64,
    /// Runs let through for one change before it is given up on.
    pub tries: u32,
}

pub fn state_dir(xdg_state_home: Option<&str>, home: &str) -> PathBuf {
    match xdg_state_home {
        Some(d) if !d.is_empty() => PathBuf::from(d).join("bot-precheck"),
        _ => PathBuf::from(home).join(".local/state/bot-precheck"),
    }
}

fn digest(out: &[u8]) -> String {
    Sha256::digest(out)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

struct Pending {
    hash: String,
    first_seen: u64,
    let_through: u32,
}

fn pending_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.pending"))
}

fn read_pending(dir: &Path, name: &str) -> Option<Pending> {
    let text = std::fs::read_to_string(pending_path(dir, name)).ok()?;
    let mut parts = text.split_whitespace();
    Some(Pending {
        hash: parts.next()?.to_owned(),
        first_seen: parts.next()?.parse().ok()?,
        let_through: parts.next()?.parse().ok()?,
    })
}

fn write_pending(dir: &Path, name: &str, p: &Pending) -> std::io::Result<()> {
    std::fs::write(
        pending_path(dir, name),
        format!("{} {} {}", p.hash, p.first_seen, p.let_through),
    )
}

fn clear_pending(dir: &Path, name: &str) -> std::io::Result<()> {
    match std::fs::remove_file(pending_path(dir, name)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Compares `out` with the acknowledged state of `name` at time `now`.
pub fn record(
    dir: &Path,
    name: &str,
    out: &[u8],
    now: u64,
    policy: Policy,
) -> std::io::Result<Verdict> {
    if out.iter().all(u8::is_ascii_whitespace) {
        clear_pending(dir, name)?;
        return Ok(Verdict::Empty);
    }
    let hash = digest(out);
    if std::fs::read_to_string(dir.join(name)).ok().as_deref() == Some(hash.as_str()) {
        clear_pending(dir, name)?;
        return Ok(Verdict::Unchanged);
    }
    std::fs::create_dir_all(dir)?;
    let mut pending = match read_pending(dir, name) {
        Some(p) if p.hash == hash => p,
        _ => Pending {
            hash,
            first_seen: now,
            let_through: 0,
        },
    };
    if now.saturating_sub(pending.first_seen) < policy.settle_secs {
        write_pending(dir, name, &pending)?;
        return Ok(Verdict::Settling);
    }
    if pending.let_through >= policy.tries {
        return Ok(Verdict::GaveUp);
    }
    pending.let_through += 1;
    std::fs::write(output_path(dir, name), out)?;
    write_pending(dir, name, &pending)?;
    Ok(Verdict::Changed)
}

/// Marks the pending change of `name` as handled. Returns false when nothing was pending.
pub fn ack(dir: &Path, name: &str) -> std::io::Result<bool> {
    let Some(pending) = read_pending(dir, name) else {
        return Ok(false);
    };
    std::fs::write(dir.join(name), pending.hash)?;
    clear_pending(dir, name)?;
    Ok(true)
}

pub fn output_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.out"))
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
