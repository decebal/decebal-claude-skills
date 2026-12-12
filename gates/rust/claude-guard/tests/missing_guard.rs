//! A hook naming a guard this build lacks asks instead of blocking.
//!
//! On 2026-12-12 a settings file registered `claude-guard release-guard` while the
//! installed build had no such guard. The usage line and exit 2 blocked every
//! Bash call, including the `cargo install` that would have fixed it.

use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_claude-guard"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn claude-guard");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(stdin.as_bytes())
        .expect("write payload");
    child.wait_with_output().expect("wait")
}

const PRE_TOOL_USE: &str =
    r#"{"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"git status"}}"#;

#[test]
fn pre_tool_use_hook_for_a_missing_guard_asks() {
    let out = run(&["future-guard"], PRE_TOOL_USE);
    assert_eq!(out.status.code(), Some(0));
    let decision: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("a JSON decision on stdout");
    let specific = &decision["hookSpecificOutput"];
    assert_eq!(specific["permissionDecision"], "ask");
    let reason = specific["permissionDecisionReason"].as_str().unwrap_or("");
    assert!(reason.contains("claude-guard future-guard"), "{reason}");
    assert!(reason.contains("claude-guard doctor"), "{reason}");
}

#[test]
fn other_events_for_a_missing_guard_do_not_block() {
    let out = run(&["future-guard"], r#"{"hook_event_name":"Stop"}"#);
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("future-guard"));
}

#[test]
fn a_typo_without_a_payload_is_a_usage_error() {
    let out = run(&["infra-gaurd"], "");
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).starts_with("usage: claude-guard <"));
}

#[test]
fn guards_lists_every_hook_subcommand() {
    let out = run(&["guards"], "");
    assert_eq!(out.status.code(), Some(0));
    let listed = String::from_utf8_lossy(&out.stdout);
    assert!(listed.lines().any(|l| l == "release-guard"));
    assert!(listed.lines().any(|l| l == "infra-guard"));
}

#[test]
fn version_carries_the_commit_stamp() {
    let out = run(&["--version"], "");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.starts_with("claude-guard "), "{text}");
    assert!(text.contains('(') && text.contains(')'), "{text}");
}
