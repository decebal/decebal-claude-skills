//! The `hc run` argv of a pi lane (ADR 0001 § The pi lane). The only place a
//! pi command line is built.

use std::path::Path;

pub struct PiLane<'a> {
    pub hc_name: &'a str,
    pub batch: &'a str,
    pub role: &'a str,
    pub decision_id: &'a str,
    pub lane: &'a Path,
    pub home: &'a Path,
    pub path_env: &'a str,
    pub term: &'a str,
    pub lang: &'a str,
    pub srt: &'a Path,
    pub pi: &'a Path,
    pub pi_guard: &'a Path,
    pub claude_guard: &'a Path,
    pub rules: &'a Path,
    pub provider: &'a str,
    pub model: &'a str,
    pub thinking: &'a str,
    /// `--resume` restarts the same session without the task.
    pub resume: bool,
}

fn d(p: &Path) -> String {
    p.display().to_string()
}

/// Arguments after the `hc` binary.
pub fn hc_run(l: &PiLane) -> Vec<String> {
    let lane = l.lane;
    let s = |x: &str| x.to_string();
    let mut v: Vec<String> = vec![
        s("run"),
        s("--json"),
        s("--bg"),
        s("--outlive-parent"),
        s("--name"),
        s(l.hc_name),
        s("--label"),
        format!("group={}", l.batch),
        s("--label"),
        format!("role={}", l.role),
        s("--label"),
        format!("harness=pi-{}", l.provider),
        s("--label"),
        format!("decision={}", l.decision_id),
        s("--cwd"),
        d(&lane.join("repo")),
    ];
    let tmp = d(&lane.join("tmp"));
    v.extend([
        s("/usr/bin/env"),
        s("-i"),
        format!("HOME={}", d(l.home)),
        format!("PATH={}", l.path_env),
        format!("TERM={}", l.term),
        format!("LANG={}", l.lang),
        format!("TMPDIR={tmp}"),
        s("CARGO_BUILD_RUSTC_WRAPPER="),
        s("RUSTC_WRAPPER="),
        s("CARGO_NET_OFFLINE=true"),
        // pi itself runs outside srt: its terminal UI needs tty ioctls that
        // the sandbox only grants for every terminal at once. pi-guard runs
        // each shell command under srt instead (pi-guard.ts).
        d(l.pi),
        s("--agent-dir"),
        d(&lane.join("agent")),
        s("--tools"),
        s("read,bash,edit,write"),
        s("-ne"),
        s("-na"),
        s("--no-mcp"),
        s("--offline"),
        // The owner's global skills (hc-orchestrate, ritual) tell an agent
        // to delegate and ship, which a lane must not do.
        s("-ns"),
    ]);
    v.extend([
        s("-e"),
        d(l.pi_guard),
        s("--pi-guard-bin"),
        d(l.claude_guard),
        s("--pi-guard-lane"),
        d(lane),
        s("--pi-guard-srt"),
        d(l.srt),
        s("--append-system-prompt"),
        d(l.rules),
        s("--tui-mode"),
        s("regular"),
        s("--session-dir"),
        d(&lane.join("sessions")),
        s("--session-id"),
        s(l.decision_id),
        s("--provider"),
        s(l.provider),
        s("--model"),
        s(l.model),
        s("--thinking"),
        s(l.thinking),
    ]);
    if !l.resume {
        v.push(format!("@{}", d(&lane.join("task.md"))));
    }
    v
}

/// Name rule of `hc run --name`: 1-32 of `a-z 0-9 - _`.
pub fn valid_hc_name(name: &str) -> bool {
    (1..=32).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}
