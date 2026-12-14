//! Session intervals from Claude Code and Codex JSONL logs.

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::stats::{Kind, Session};
use crate::timestamp::parse_rfc3339;

fn jsonl_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        match entry.file_type() {
            Ok(t) if t.is_dir() => jsonl_files(&path, out),
            Ok(t) if t.is_file() && path.extension().is_some_and(|e| e == "jsonl") => {
                out.push(path);
            }
            _ => {}
        }
    }
}

fn modified_secs(path: &Path) -> Option<i64> {
    let modified = fs::metadata(path).ok()?.modified().ok()?;
    i64::try_from(modified.duration_since(UNIX_EPOCH).ok()?.as_secs()).ok()
}

/// The earliest and latest `timestamp` field in one log.
fn interval(path: &Path) -> Option<(i64, i64)> {
    let file = fs::File::open(path).ok()?;
    let mut bounds: Option<(i64, i64)> = None;
    for line in BufReader::new(file).lines().map_while(Result::ok) {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&line) else {
            continue;
        };
        let Some(t) = value
            .get("timestamp")
            .and_then(|t| t.as_str())
            .and_then(parse_rfc3339)
        else {
            continue;
        };
        bounds = Some(bounds.map_or((t, t), |(a, b)| (a.min(t), b.max(t))));
    }
    bounds
}

/// Sessions that started in `[since, until)`. A file last written before
/// `since` is skipped without being read.
pub fn sessions(claude_dir: &Path, codex_dir: &Path, since: i64, until: i64) -> Vec<Session> {
    let mut out = Vec::new();
    for (dir, is_codex) in [(claude_dir, false), (codex_dir, true)] {
        let mut files = Vec::new();
        jsonl_files(dir, &mut files);
        for path in files {
            if modified_secs(&path).is_some_and(|m| m < since) {
                continue;
            }
            let Some((start, end)) = interval(&path) else {
                continue;
            };
            if start < since || start >= until {
                continue;
            }
            let kind = if is_codex {
                Kind::Codex
            } else if path.components().any(|c| c.as_os_str() == "subagents") {
                Kind::Subagent
            } else {
                Kind::Main
            };
            out.push(Session { start, end, kind });
        }
    }
    out
}
