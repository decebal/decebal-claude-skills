//! claude-guard — the guard-rail hooks as one binary.
//!
//! ```text
//! claude-guard infra-guard        # PreToolUse, Bash
//! claude-guard bash-hygiene       # PreToolUse, Bash
//! claude-guard prompt-number      # PreToolUse, Write|Edit
//! claude-guard comment-hygiene    # Stop (this turn's added comment lines)
//! claude-guard pr-guard           # PreToolUse, Bash
//! claude-guard stack-guard        # PreToolUse, Bash
//! claude-guard handoff-guard      # Stop (no command handed to the user to run)
//! claude-guard ask-gate           # Stop (questions go through AskUserQuestion)
//! claude-guard target-guard       # PreToolUse, Bash
//! claude-guard disk-guard         # PreToolUse + PostToolUse, every tool
//! claude-guard disk-watch         # launchd tick; `disk-watch install` loads it
//! claude-guard release-guard      # PreToolUse, Bash (waits while a release gate runs)
//! claude-guard trust '<command>'  # vet a wrapper chain, record the judgement
//! ```
//!
//! Each hook subcommand reads one JSON payload on stdin. Exit 0 with no output
//! is an allow, which is the common case and costs the model nothing.
//!
//! An unparseable payload allows. A guard that crashed on a surprising field
//! shape would fail closed on every tool call, and that blast radius is worse
//! than the miss.

mod ask_gate;
mod bash_hygiene;
mod comment_hygiene;
mod disk_guard;
mod handoff_guard;
mod hook;
mod infra;
mod pr_guard;
mod prompt_number;
mod release_guard;
mod stack_guard;
mod target_guard;
mod trust;

#[cfg(test)]
#[path = "payload_size_tests.rs"]
mod payload_size_tests;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let sub = args.first().map(String::as_str).unwrap_or("");

    if sub == "trust" {
        return trust::run(args.get(1).map(String::as_str).unwrap_or(""));
    }
    if sub == "disk-watch" {
        return match args.get(1).map(String::as_str) {
            Some("install") => disk_guard::install(),
            _ => disk_guard::watch(),
        };
    }

    let hookish = matches!(
        sub,
        "infra-guard"
            | "bash-hygiene"
            | "prompt-number"
            | "comment-hygiene"
            | "pr-guard"
            | "stack-guard"
            | "handoff-guard"
            | "target-guard"
            | "ask-gate"
            | "disk-guard"
            | "release-guard"
    );
    if !hookish {
        eprintln!(
            "usage: claude-guard <infra-guard|bash-hygiene|prompt-number|comment-hygiene|pr-guard|stack-guard|handoff-guard|target-guard|ask-gate|disk-guard|release-guard|disk-watch|trust>"
        );
        return ExitCode::from(2);
    }

    let Some(payload) = hook::read_payload() else {
        return ExitCode::SUCCESS;
    };

    match sub {
        "infra-guard" => infra::run(&payload),
        "bash-hygiene" => bash_hygiene::run(&payload),
        "prompt-number" => prompt_number::run(&payload),
        "comment-hygiene" => comment_hygiene::run(&payload),
        "pr-guard" => pr_guard::run(&payload),
        "stack-guard" => stack_guard::run(&payload),
        "handoff-guard" => handoff_guard::run(&payload),
        "target-guard" => target_guard::run(&payload),
        "ask-gate" => ask_gate::run(&payload),
        "disk-guard" => disk_guard::run(&payload),
        "release-guard" => release_guard::run(&payload),
        _ => unreachable!("checked above"),
    }
}
