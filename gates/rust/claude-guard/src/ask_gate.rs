//! `Stop` hook: the agent may not end its turn on a question typed into the
//! reply. A sentence ending in `?`, or a decision handed over in prose ("want
//! me to", "your call"), blocks the stop once, with the reason sent back to the
//! model: ask through AskUserQuestion, options first, recommendation marked.
//! An inline question gets no picker in the UI, so the user has to type the
//! answer the tool would have offered as a click.
//!
//! Code (fenced and inline), double-quoted phrases and quoted lines (`>`) are
//! skipped: a `?` there is
//! the user's or the program's, not the agent's. `stop_hook_active` lets the
//! second stop through, so a reply the check misreads cannot loop.

use std::io::BufReader;

use serde_json::{json, Value};

use crate::handoff_guard::last_assistant_text;
use crate::hook;

/// Prose that hands the user a decision without a `?`. Lowercase.
const HANDOVER: &[&str] = &[
    "want me to",
    "should i ",
    "shall i ",
    "do you want",
    "would you like",
    "let me know",
    "your call",
    "decision for you",
    "decisions for you",
    "decisions and actions for you",
    "need your decision",
    "needs your decision",
    "say the word",
    "pick one",
    "which do you prefer",
    "up to you",
];

pub fn run(payload: &Value) -> ! {
    if payload.get("stop_hook_active").and_then(Value::as_bool) == Some(true) {
        hook::allow();
    }
    let text = match payload
        .get("last_assistant_message")
        .and_then(Value::as_str)
    {
        Some(t) => t.to_owned(),
        None => {
            let path = hook::str_at(payload, &["transcript_path"]);
            match std::fs::File::open(path) {
                Ok(f) => last_assistant_text(BufReader::new(f)),
                Err(_) => hook::allow(),
            }
        }
    };
    match inline_question(&text) {
        Some(line) => {
            let out = json!({ "decision": "block", "reason": reason(&line) });
            println!("{out}");
            std::process::exit(0)
        }
        None => hook::allow(),
    }
}

/// The first prose line that asks the user something, if any.
pub(crate) fn inline_question(text: &str) -> Option<String> {
    let mut fenced = false;
    for line in text.lines() {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced || t.starts_with('>') {
            continue;
        }
        let prose = strip_spans(&strip_spans(t, '`'), '"');
        if ends_a_sentence_with_question(&prose) {
            return Some(line.trim().to_owned());
        }
        let lower = prose.to_lowercase();
        if HANDOVER.iter().any(|p| lower.contains(p)) {
            return Some(line.trim().to_owned());
        }
    }
    None
}

/// Drop text between paired `delim`s: inline code, or a phrase quoted to
/// mention it rather than ask it.
fn strip_spans(line: &str, delim: char) -> String {
    let mut out = String::with_capacity(line.len());
    let mut inside = false;
    for c in line.chars() {
        if c == delim {
            inside = !inside;
            continue;
        }
        if !inside {
            out.push(c);
        }
    }
    out
}

/// A `?` closing a sentence: followed by the end of the line, whitespace, or
/// closing markup. A `?` inside a URL query (`?a=1`) is followed by a word
/// character and does not count.
fn ends_a_sentence_with_question(prose: &str) -> bool {
    let chars: Vec<char> = prose.chars().collect();
    chars.iter().enumerate().any(|(i, &c)| {
        if c != '?' {
            return false;
        }
        let rest = &chars[i + 1..];
        let after = rest
            .iter()
            .find(|ch| !matches!(ch, '*' | '_' | ')' | '"' | '\'' | ']'));
        after.is_none_or(|ch| ch.is_whitespace())
    })
}

pub(crate) fn reason(line: &str) -> String {
    format!(
        "Your reply asks the user a question in prose: \"{line}\". Ask it with AskUserQuestion instead: one question per decision, each with a line of context, 2-4 options with the recommended one first and marked \"(Recommended)\", or yes/no. Keep the rest of the report as statements. If the line was not a question for the user, rewrite it as a statement."
    )
}

#[cfg(test)]
#[path = "ask_gate_tests.rs"]
mod ask_gate_tests;
