//! `disk-reclaim`: the one Claude Code session that frees space.
//!
//! `disk-watch` kicks the `com.claude-guard.disk-reclaim` launchd job when a
//! watched volume drops under `reclaim_pct`. launchd runs at most one instance
//! of a job, so kicking a running job does nothing, and launchd is the parent
//! that reaps this process. This process in turn owns the `claude -p` tree: it
//! kills and reaps it at `reclaim_timeout_mins` or on SIGTERM.
//!
//! The session carries `CLAUDE_GUARD_RECLAIM=1`. Hooks inherit Claude Code's
//! environment, so `disk-guard` sees it and lets the session past the floor;
//! a `Bash` call cannot set it for the hooks, since they are not its children.
//!
//! The session runs `--permission-mode dontAsk` with an allowlist: a tool the
//! list does not name is denied without a prompt, because nobody is there to
//! answer one.

use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use gates_config::Config;
use nix::sys::signal::{kill, sigaction, SaFlags, SigAction, SigHandler, SigSet, Signal};
use nix::unistd::Pid;
use owned_process::{group_alive, kill_group, start_deadline_owned_process_tree, DeadlinePoll};

use crate::disk_guard::{self, Limits, Volume};

pub(crate) const LABEL: &str = "com.claude-guard.disk-reclaim";
pub(crate) const ENV: &str = "CLAUDE_GUARD_RECLAIM";
const PID_FILE: &str = "disk-guard-reclaim.pid";
const LAST_FILE: &str = "disk-guard-reclaim-last";
const REPORT_FILE: &str = "disk-guard-reclaim-report.md";
const POLL: Duration = Duration::from_secs(2);
const STALE_MARGIN_SECS: u64 = 300;

static TERMINATED: AtomicBool = AtomicBool::new(false);

/// The reclaim job's own knobs, from the same `disk-guard.toml`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Settings {
    pub every_mins: u64,
    pub timeout_mins: u64,
    pub claude: String,
    pub tools: Option<Vec<String>>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            every_mins: 60,
            timeout_mins: 20,
            claude: "claude".into(),
            tools: None,
        }
    }
}

impl Settings {
    pub fn from_config(config: &Config) -> Settings {
        let mut s = Settings::default();
        let mins = |key: &str| {
            config
                .string(key)
                .and_then(|v| v.trim().parse::<u64>().ok())
        };
        if let Some(v) = mins("reclaim_every_mins") {
            s.every_mins = v;
        }
        if let Some(v) = mins("reclaim_timeout_mins") {
            s.timeout_mins = v.max(1);
        }
        if let Some(v) = config.string("reclaim_claude") {
            s.claude = v.to_string();
        }
        s.tools = config.list("reclaim_tools");
        s
    }
}

fn load_settings() -> Settings {
    disk_guard::config_path()
        .and_then(|p| Config::read(p).ok().flatten())
        .map(|c| Settings::from_config(&c))
        .unwrap_or_default()
}

pub(crate) fn is_reclaim_session() -> bool {
    std::env::var(ENV).is_ok_and(|v| v == "1")
}

/// The reclaim session's process group, if one is alive. The pid file holds
/// `<pgid> <runner pid>`. The tree never outlives its runner: a group whose
/// runner is gone (SIGKILL, crash) or whose file is older than the deadline
/// plus a margin is killed here and reported as no session.
pub(crate) fn live_pid(dir: &Path) -> Option<i32> {
    let path = dir.join(PID_FILE);
    let text = std::fs::read_to_string(&path).ok()?;
    let (pgid, runner) = parse_pid_file(&text)?;
    let age = std::fs::metadata(&path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .map_or(u64::MAX, |d| d.as_secs());
    let stale = age > load_settings().timeout_mins * 60 + STALE_MARGIN_SECS;
    let alive = |pid: i32| pid > 1 && kill(Pid::from_raw(pid), None).is_ok();
    if !stale && alive(runner) && group_alive(pgid as u32) {
        return Some(pgid);
    }
    if pgid > 1 && runner != std::process::id() as i32 {
        kill_group(pgid as u32);
    }
    let _ = std::fs::remove_file(&path);
    None
}

pub(crate) fn parse_pid_file(text: &str) -> Option<(i32, i32)> {
    let mut it = text.split_whitespace().map(|w| w.parse::<i32>().ok());
    Some((it.next()??, it.next()??))
}

/// Seconds to wait before another reclaim may start, `0` when it may now.
pub(crate) fn cooldown_left(last: u64, now: u64, every_mins: u64) -> u64 {
    (last + every_mins * 60).saturating_sub(now)
}

fn last_start(dir: &Path) -> u64 {
    std::fs::read_to_string(dir.join(LAST_FILE))
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

/// Called from a `disk-watch` tick under `reclaim_pct`: start the job unless
/// one is running or one started inside the cooldown.
pub(crate) fn kick(dir: &Path, low: &Volume) {
    if live_pid(dir).is_some() {
        return;
    }
    let settings = load_settings();
    if cooldown_left(last_start(dir), disk_guard::now_secs(), settings.every_mins) > 0 {
        return;
    }
    let target = format!("gui/{}/{LABEL}", nix::unistd::getuid());
    let started = Command::new("launchctl")
        .args(["kickstart", &target])
        .output()
        .is_ok_and(|o| o.status.success());
    if started {
        let _ = std::fs::write(dir.join(LAST_FILE), disk_guard::now_secs().to_string());
        disk_guard::notify(&format!("{}. Starting a reclaim session.", low.describe()));
    } else {
        eprintln!("disk-watch: launchctl kickstart {target} failed; run `claude-guard disk-watch install`");
    }
}

/// The session's `--allowedTools`. A shell wrapper hook such as `rtk` rewrites
/// `df -h` to `rtk df -h` before the permission check, so each Bash rule also
/// gets an `rtk`-prefixed twin. No rule puts `*` before a git subcommand: that
/// would also admit `-c` and `--exec-path`. No `rm` rule: its `*` also matches
/// a second path, so deletion goes through tools that know what they delete.
pub(crate) fn default_tools(report: &Path, dry_run: bool) -> Vec<String> {
    let mut bash: Vec<String> = [
        "df *",
        "du *",
        "ls *",
        "stat *",
        "cd *",
        "ps *",
        "pgrep *",
        "target-gc scan*",
        "target-gc propose*",
        "git worktree list*",
        "git status*",
        "git branch -r --contains*",
        "gh pr list*",
        "hdiutil info*",
        "tmutil listlocalsnapshots*",
        "docker system df*",
        "grep *",
        "head *",
        "tail *",
        "wc *",
    ]
    .map(String::from)
    .to_vec();
    if !dry_run {
        bash.extend(
            [
                "target-gc run*",
                "target-gc evict *",
                "git worktree prune*",
                "git worktree remove *",
                "cargo clean*",
                "brew cleanup*",
                "pnpm store prune*",
                "npm cache clean*",
                "docker builder prune*",
                "docker image prune*",
                "hdiutil compact *",
                "tmutil deletelocalsnapshots *",
            ]
            .map(String::from),
        );
    }
    let mut tools: Vec<String> = ["Read", "Glob", "Grep"].map(String::from).to_vec();
    tools.push(format!("Edit(/{})", report.display()));
    for rule in bash {
        tools.push(format!("Bash(rtk {rule})"));
        tools.push(format!("Bash({rule})"));
    }
    tools
}

pub(crate) fn prompt(low: &Volume, limits: &Limits, report: &Path, dry_run: bool) -> String {
    let mut p = format!(
        "You are the disk reclaim session, started by claude-guard disk-watch because {low}, under the {reclaim}% reclaim line. \
Free space on that volume until it is above {target}% free. No human is watching: a tool you are not allowed is denied, never asked.

Delete only what regenerates. Never touch source files, documents, repositories with uncommitted or unpushed work, databases, \
~/.claude (except the report below), ~/Documents, ~/Desktop, ~/Pictures, keychains, or a disk image that is mounted. Never pass --force, except to `npm cache clean`.

Work in this order, measuring with `df -h` after each step and stopping once above {target}%:
1. `target-gc run`, the eviction policy that already skips held build directories. Then `target-gc propose --json` and `target-gc evict` \
only proposals inside a git worktree whose branch has a MERGED PR (`gh pr list --head <branch> --state all`) or whose HEAD is on a remote branch.
2. Run git as `cd <repo> && git ...`; `git -C` is not allowed. `git worktree prune` for repos under ~/Projects. \
`git worktree remove <path>` only for a worktree whose `git status --porcelain` is empty, whose HEAD is on a remote branch \
(`git branch -r --contains HEAD`) or whose PR is MERGED, and whose git index (`stat` of `<repo>/.git/worktrees/<name>/index`) \
is older than 24 hours: a recently touched worktree may belong to a live session.
3. Package and build caches: `brew cleanup -s`, `pnpm store prune`, `npm cache clean --force`, `docker builder prune -f`, \
`docker image prune -f` (no volumes). Size Xcode DerivedData and ~/Library/Caches with `du` and list them as candidates.
4. `hdiutil compact` for a sparse image that `hdiutil info` does not list as attached.

Anything large you are unsure about goes in the report as a candidate for a human, not in the trash.
Finish by writing {report}: free space before and after, each action with the space it returned, and the candidates. \
Return five lines: before, after, the top three actions.",
        low = low.describe(),
        reclaim = limits.reclaim,
        target = limits.warn,
        report = report.display(),
    );
    if dry_run {
        p.push_str("\n\nDRY RUN: delete nothing. Measure, then write the report as the list of what you would free and how much.");
    }
    p
}

extern "C" fn on_term(_: nix::libc::c_int) {
    TERMINATED.store(true, Ordering::SeqCst);
}

fn trap_term() {
    let action = SigAction::new(
        SigHandler::Handler(on_term),
        SaFlags::empty(),
        SigSet::empty(),
    );
    for sig in [Signal::SIGTERM, Signal::SIGINT, Signal::SIGHUP] {
        // SAFETY: the handler only stores to an atomic.
        let _ = unsafe { sigaction(sig, &action) };
    }
}

fn worst(limits: &Limits) -> Option<Volume> {
    disk_guard::volumes(limits)
        .into_iter()
        .min_by(|a, b| a.pct_free().total_cmp(&b.pct_free()))
}

/// `claude-guard disk-reclaim [--dry-run]`: run one reclaim session to the end
/// or the deadline. Exits 0 without starting when one is already running.
pub fn run(args: &[String]) -> ExitCode {
    let dry_run = args.iter().any(|a| a == "--dry-run");
    let (Some(dir), Some(home)) = (disk_guard::state_dir(), std::env::var("HOME").ok()) else {
        eprintln!("disk-reclaim: no HOME");
        return ExitCode::FAILURE;
    };
    if let Some(pid) = live_pid(&dir) {
        println!("disk-reclaim: session {pid} already running");
        return ExitCode::SUCCESS;
    }
    let limits = disk_guard::load_limits();
    let settings = load_settings();
    let Some(before) = worst(&limits) else {
        eprintln!("disk-reclaim: no watched volume readable");
        return ExitCode::FAILURE;
    };
    let report = dir.join(REPORT_FILE);
    let tools = match (&settings.tools, dry_run) {
        (Some(tools), false) => tools.clone(),
        _ => default_tools(&report, dry_run),
    };

    let mut cmd = Command::new(&settings.claude);
    cmd.arg("-p")
        .arg(prompt(&before, &limits, &report, dry_run))
        .args(["--permission-mode", "dontAsk", "--output-format", "text"])
        .arg("--allowedTools")
        .arg(tools.join(","))
        .env(ENV, "1")
        .current_dir(&home)
        .stdin(Stdio::null());
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("disk-guard-reclaim.log"));
    if let Ok(mut log) = log {
        let _ = writeln!(
            log,
            "--- {} start: {}",
            disk_guard::now_secs(),
            before.describe()
        );
        if let (Ok(out), Ok(err)) = (log.try_clone(), log.try_clone()) {
            cmd.stdout(out).stderr(err);
        }
    }

    if !dry_run {
        let _ = std::fs::write(dir.join(LAST_FILE), disk_guard::now_secs().to_string());
    }
    trap_term();
    let deadline = Instant::now() + Duration::from_secs(settings.timeout_mins * 60);
    let mut tree = match start_deadline_owned_process_tree(cmd, deadline) {
        Ok(tree) => tree,
        Err(e) => {
            eprintln!("disk-reclaim: could not start {}: {e}", settings.claude);
            return ExitCode::FAILURE;
        }
    };
    let pid_file = dir.join(PID_FILE);
    let _ = std::fs::write(
        &pid_file,
        format!("{} {}", tree.group_id(), std::process::id()),
    );

    let outcome = loop {
        if TERMINATED.load(Ordering::SeqCst) {
            tree.kill_group();
            break "stopped by signal".to_string();
        }
        match tree.poll() {
            Ok(DeadlinePoll::Running) => std::thread::sleep(POLL),
            Ok(DeadlinePoll::Exited(status)) => {
                // What the session left running in the background has no
                // owner once this process exits.
                tree.kill_group();
                break format!("exited {status}");
            }
            Ok(DeadlinePoll::DeadlinePassed) => {
                tree.kill_group();
                break format!("killed at the {} min deadline", settings.timeout_mins);
            }
            Err(e) => {
                tree.kill_group();
                break format!("poll failed: {e}");
            }
        }
    };
    let _ = std::fs::remove_file(&pid_file);

    let after = worst(&limits).map_or_else(|| "unreadable".into(), |v| v.describe());
    let summary = format!(
        "Reclaim {outcome}. Before: {}. After: {after}.",
        before.describe()
    );
    if let Ok(mut log) = OpenOptions::new()
        .append(true)
        .open(dir.join("disk-guard-reclaim.log"))
    {
        let _ = writeln!(log, "--- {} end: {summary}", disk_guard::now_secs());
    }
    disk_guard::notify(&summary);
    println!("disk-reclaim: {summary} Report: {}", report.display());
    ExitCode::SUCCESS
}

pub(crate) fn plist(exe: &Path, log: &Path, path_env: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{LABEL}</string>
  <key>ProgramArguments</key>
  <array><string>{}</string><string>disk-reclaim</string></array>
  <key>EnvironmentVariables</key>
  <dict><key>PATH</key><string>{}</string></dict>
  <key>ExitTimeOut</key><integer>30</integer>
  <key>StandardOutPath</key><string>{}</string>
  <key>StandardErrorPath</key><string>{}</string>
</dict>
</plist>
"#,
        exe.display(),
        xml_escape(path_env),
        log.display(),
        log.display()
    )
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
#[path = "disk_reclaim_tests.rs"]
mod disk_reclaim_tests;
