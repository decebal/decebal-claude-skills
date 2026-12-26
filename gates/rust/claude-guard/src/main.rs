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
//! claude-guard disk-reclaim       # launchd job disk-watch kicks: one space-freeing session
//! claude-guard pi-lane           # pi-guard.ts, every pi lane tool call (fails closed)
//! claude-guard trust '<command>'  # vet a wrapper chain, record the judgement
//! claude-guard guards             # the hook subcommands this build has, one per line
//! claude-guard doctor             # registered hooks this build lacks, and where it came from
//! claude-guard --version          # version, commit and branch of this build
//! ```
//!
//! Each hook subcommand reads one JSON payload on stdin. Exit 0 with no output
//! is an allow, which is the common case and costs the model nothing.
//!
//! An unparseable payload allows. A guard that crashed on a surprising field
//! shape would fail closed on every tool call, and that blast radius is worse
//! than the miss.
//!
//! A hook naming a guard this build does not have asks rather than blocks: the
//! build cannot enforce a guard it lacks, and a block on every Bash call also
//! blocks the reinstall that fixes it.

mod ask_gate;
mod bash_hygiene;
mod comment_hygiene;
mod disk_guard;
mod disk_reclaim;
mod doctor;
mod handoff_guard;
mod hook;
mod infra;
mod pi_lane;
mod pr_guard;
mod prompt_number;
mod release_guard;
mod stack_guard;
mod target_guard;
mod trust;

#[cfg(test)]
#[path = "payload_size_tests.rs"]
mod payload_size_tests;

#[cfg(test)]
#[path = "doctor_tests.rs"]
mod doctor_tests;

use std::io::IsTerminal;
use std::process::ExitCode;

/// The hook subcommands, in the order the usage line lists them.
pub const GUARDS: &[&str] = &[
    "infra-guard",
    "bash-hygiene",
    "prompt-number",
    "comment-hygiene",
    "pr-guard",
    "stack-guard",
    "handoff-guard",
    "target-guard",
    "ask-gate",
    "disk-guard",
    "release-guard",
];

pub fn build_stamp() -> String {
    format!(
        "claude-guard {} ({})",
        env!("CARGO_PKG_VERSION"),
        env!("CLAUDE_GUARD_BUILD")
    )
}

fn usage() -> String {
    format!(
        "usage: claude-guard <{}|pi-lane|disk-watch|disk-reclaim|trust|guards|doctor|--version>",
        GUARDS.join("|")
    )
}

/// What a hook calling a guard this build lacks gets back.
pub fn missing_guard_reason(sub: &str) -> String {
    format!(
        "A hook calls `claude-guard {sub}`, but the installed {} has no such guard: \
         it predates the hook or was built from another branch. Approve to run this \
         call without that guard. `claude-guard doctor` names the fix.",
        build_stamp()
    )
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let sub = args.first().map(String::as_str).unwrap_or("");

    // Before the hook path: an unparseable request here must deny, not allow.
    if sub == "pi-lane" {
        return pi_lane::run();
    }
    if sub == "trust" {
        return trust::run(args.get(1).map(String::as_str).unwrap_or(""));
    }
    if sub == "disk-reclaim" {
        return disk_reclaim::run(&args[1..]);
    }
    if sub == "disk-watch" {
        return match args.get(1).map(String::as_str) {
            Some("install") => disk_guard::install(),
            _ => disk_guard::watch(),
        };
    }

    match sub {
        "guards" => {
            println!("{}", GUARDS.join("\n"));
            return ExitCode::SUCCESS;
        }
        "doctor" => return doctor::run(GUARDS),
        "--version" | "version" => {
            println!("{}", build_stamp());
            return ExitCode::SUCCESS;
        }
        _ => {}
    }

    if !GUARDS.contains(&sub) {
        // From a terminal this is a typo; from a hook it is a build that lacks a
        // registered guard.
        if std::io::stdin().is_terminal() {
            eprintln!("{}", usage());
            return ExitCode::from(2);
        }
        let Some(payload) = hook::read_payload() else {
            eprintln!("{}", usage());
            return ExitCode::from(2);
        };
        let reason = missing_guard_reason(sub);
        if hook::str_at(&payload, &["hook_event_name"]) == "PreToolUse" {
            hook::ask(&reason);
        }
        eprintln!("{reason}");
        return ExitCode::SUCCESS;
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
