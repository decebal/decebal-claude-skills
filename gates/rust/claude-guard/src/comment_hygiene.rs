//! Stop — hand back the comment lines this turn's edits added, once, when the
//! work is finished.
//!
//! Reads the turn's Edit/Write/MultiEdit calls from the transcript rather than
//! the working tree, so another session's uncommitted changes are never
//! attributed to this one. `stop_hook_active` lets the second stop through, so
//! a finding the model has already weighed cannot loop.

use std::io::{BufRead, BufReader};

use serde_json::{json, Value};

use crate::hook;

/// Comment openers per language. `#` opens a comment in shell and Python but
/// names a private field in TypeScript, so the marker set is chosen by
/// extension rather than tried universally.
pub fn markers_for(path: &str) -> Option<&'static [&'static str]> {
    const SLASH: &[&str] = &["//", "/*", "*"];
    const HASH: &[&str] = &["#"];
    const PUG: &[&str] = &["//-", "//"];
    let ext = path.rsplit('.').next()?;
    match ext {
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" => Some(SLASH),
        "rs" | "go" | "java" | "kt" | "swift" => Some(SLASH),
        "c" | "h" | "cpp" | "hpp" | "cc" | "css" | "scss" => Some(SLASH),
        "pug" => Some(PUG),
        "py" | "rb" | "sh" | "bash" | "zsh" => Some(HASH),
        _ => None,
    }
}

/// Doc comments are API surface, not the narration this targets.
const DOC_OPENERS: &[&str] = &["#!", "///", "//!", "/**"];

const MAX_LINES: usize = 40;

const EDIT_TOOLS: &[&str] = &["Edit", "Write", "MultiEdit"];

/// Every text an edit's input added: a single replacement, a whole-file write,
/// or each edit of a multi-edit.
pub fn added_text(input: &Value) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for key in ["new_string", "content"] {
        let s = hook::str_at(input, &[key]);
        if !s.is_empty() {
            parts.push(s);
        }
    }
    if let Some(edits) = input.get("edits").and_then(|e| e.as_array()) {
        for edit in edits {
            if let Some(s) = edit.get("new_string").and_then(|v| v.as_str()) {
                parts.push(s);
            }
        }
    }
    parts.join("\n")
}

/// Comment lines in `text`, capped at [`MAX_LINES`].
///
/// Line-leading markers only, so a URL or a `//` inside a string literal is not
/// flagged. Deliberately unnumbered: an offset into the edit reads as a file
/// line number and is not one.
pub fn comment_lines(text: &str, markers: &[&str]) -> Vec<String> {
    text.lines()
        .filter(|line| {
            let t = line.trim_start();
            markers.iter().any(|m| t.starts_with(m))
                && !DOC_OPENERS.iter().any(|d| t.starts_with(d))
        })
        .take(MAX_LINES)
        .map(str::to_string)
        .collect()
}

/// A user entry the human typed, as opposed to one carrying tool results.
fn is_prompt(entry: &Value) -> bool {
    match entry.pointer("/message/content") {
        Some(Value::String(_)) => true,
        Some(Value::Array(items)) => !items
            .iter()
            .any(|c| c.get("type").and_then(Value::as_str) == Some("tool_result")),
        _ => false,
    }
}

/// `(file_path, added text)` for every edit since the last prompt.
pub fn turn_edits(reader: impl BufRead) -> Vec<(String, String)> {
    let mut edits = Vec::new();
    for line in reader.lines().map_while(Result::ok) {
        let Ok(entry) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        match entry.get("type").and_then(Value::as_str) {
            Some("user") if is_prompt(&entry) => edits.clear(),
            Some("assistant") => {
                let blocks = entry
                    .pointer("/message/content")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten();
                for block in blocks {
                    if block.get("type").and_then(Value::as_str) != Some("tool_use") {
                        continue;
                    }
                    let name = block.get("name").and_then(Value::as_str).unwrap_or("");
                    if !EDIT_TOOLS.contains(&name) {
                        continue;
                    }
                    let input = block.get("input").unwrap_or(&Value::Null);
                    let path = hook::str_at(input, &["file_path"]).to_owned();
                    edits.push((path, added_text(input)));
                }
            }
            _ => {}
        }
    }
    edits
}

/// Comment lines per file, in edit order, capped at [`MAX_LINES`] overall.
pub fn findings(edits: &[(String, String)]) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    let mut budget = MAX_LINES;
    for (path, text) in edits {
        let Some(markers) = markers_for(path) else {
            continue;
        };
        let mut lines = comment_lines(text, markers);
        lines.truncate(budget);
        if lines.is_empty() {
            continue;
        }
        budget -= lines.len();
        match out.iter_mut().find(|(p, _)| p == path) {
            Some((_, existing)) => existing.extend(lines),
            None => out.push((path.clone(), lines)),
        }
        if budget == 0 {
            break;
        }
    }
    out
}

/// The tests themselves live in rules/comments.md, already in context; restating
/// them would re-bill them on every later turn.
pub fn reason(found: &[(String, Vec<String>)]) -> String {
    let total: usize = found.iter().map(|(_, l)| l.len()).sum();
    let mut out = format!("comment-hygiene: this turn added {total} comment line(s).\n");
    for (path, lines) in found {
        out.push_str(&format!("\n{path}\n{}\n", lines.join("\n")));
    }
    out.push_str(
        "\nRe-check each against the three comment tests (rules/comments.md). Delete any that fail all three, then finish.",
    );
    out
}

pub fn run(payload: &Value) -> ! {
    // `skillsync hooks install` never moves an existing registration, so an
    // install that still fires this on PostToolUse must stay silent there.
    if hook::str_at(payload, &["hook_event_name"]) != "Stop" {
        hook::allow();
    }
    if payload.get("stop_hook_active").and_then(Value::as_bool) == Some(true) {
        hook::allow();
    }
    let path = hook::str_at(payload, &["transcript_path"]);
    let Ok(file) = std::fs::File::open(path) else {
        hook::allow()
    };
    let found = findings(&turn_edits(BufReader::new(file)));
    if found.is_empty() {
        hook::allow();
    }
    let out = json!({ "decision": "block", "reason": reason(&found) });
    println!("{out}");
    std::process::exit(0)
}

#[cfg(test)]
#[path = "comment_hygiene_tests.rs"]
mod comment_hygiene_tests;
