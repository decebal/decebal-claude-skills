//! `disk-guard` (PreToolUse and PostToolUse, every tool) and `disk-watch`
//! (launchd, every 30 s): keep agents from filling a disk.
//!
//! Tiers, by free space on the fullest watched volume:
//!
//! - under `warn_pct`: a PostToolUse firing adds one line of context, at most
//!   once per ten minutes.
//! - under `reclaim_pct`: `disk-watch` starts one reclaim session
//!   (`disk_reclaim`), a headless Claude Code run whose only job is freeing
//!   space.
//! - under `floor_pct`: PreToolUse denies every tool except the read-only ones
//!   and a Bash command made only of space-freeing and inspecting commands, and
//!   the reason tells the agent to ask the user. A "Continue anyway" answer
//!   records an override for that volume, half a percentage point below where
//!   it stands, so the guard asks again if the agent keeps writing. The reclaim
//!   session is exempt.
//! - under `pause_pct`: `disk-watch` sends SIGSTOP to the configured build and
//!   install processes, except the reclaim session's own, and SIGCONT once
//!   every volume is a point above `pause_pct` again. Stopped, not killed.
//!
//! Hooks only fire on tool calls, and a build already running keeps writing
//! between them; that is why the reclaim and pause tiers run from launchd.
//!
//! A sparse disk image reports the free space of the disk that holds it, so
//! watching the host volumes covers images mounted elsewhere.
//!
//! Every failure to read a volume, the config or the state files allows.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};

use gates_config::Config;
use nix::sys::signal::{kill, Signal};
use nix::sys::statvfs::{statvfs, FsFlags};
use nix::unistd::Pid;
use serde_json::Value;

use crate::disk_reclaim;
use crate::hook;
use crate::infra::shell;

pub(crate) const CONTINUE: &str = "Continue anyway";
const ALWAYS_ALLOWED: &[&str] = &["AskUserQuestion", "Read", "Glob", "Grep"];

/// Commands that free space, or only look: the first word, then the next
/// words exactly (`git -C <dir>` aside). A Bash call made of nothing else passes
/// the floor, so a session can still clean up the disk that stopped it.
const FREEING_CMDS: &[&str] = &[
    "target-gc",
    "cargo clean",
    "git worktree remove",
    "git worktree prune",
    "git worktree list",
    "git status",
    "rm",
    "rmdir",
    "trash",
    "brew cleanup",
    "brew autoremove",
    "pnpm store prune",
    "npm cache clean",
    "yarn cache clean",
    "bun pm cache rm",
    "uv cache clean",
    "pip cache purge",
    "go clean",
    "docker system prune",
    "docker image prune",
    "docker builder prune",
    "docker container prune",
    "hdiutil compact",
    "hdiutil info",
    "tmutil deletelocalsnapshots",
    "tmutil listlocalsnapshots",
    "diskutil list",
    "diskutil info",
    "xcrun simctl delete",
    "df",
    "du",
    "ls",
    "find",
    "stat",
    "cd",
    "pwd",
    "ps",
    "pgrep",
    "sort",
    "grep",
    "head",
    "tail",
    "wc",
];

/// Flags, by prefix, that make an allowed command run or write something.
const FORBIDDEN_FLAGS: &[(&str, &[&str])] = &[
    ("find", &["-exec", "-ok", "-fprint", "-fls"]),
    (
        "sort",
        &[
            "-o",
            "--output",
            "-T",
            "--temporary-directory",
            "--compress",
        ],
    ),
];
/// Shell syntax that hides a command or a flag from a word-level check:
/// expansion and substitution, subshells, redirection and heredocs, escapes and
/// continuations, brace expansion, and more than one line.
const OPAQUE: &[&str] = &["$", "`", "(", ")", ">", "<", "\\", "{", "}", "\n"];
const WARN_EVERY_SECS: u64 = 600;
const OVERRIDE_STEP_PCT: f64 = 0.5;
const RESUME_MARGIN_PCT: f64 = 1.0;
const LABEL: &str = "com.claude-guard.disk-watch";
const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Volume {
    pub path: PathBuf,
    pub free: u64,
    pub total: u64,
}

impl Volume {
    pub fn pct_free(&self) -> f64 {
        if self.total == 0 {
            return 100.0;
        }
        self.free as f64 * 100.0 / self.total as f64
    }

    pub fn describe(&self) -> String {
        format!(
            "{} has {:.1} GiB free ({:.1}%)",
            self.path.display(),
            self.free as f64 / GIB,
            self.pct_free()
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Limits {
    pub warn: f64,
    pub reclaim: f64,
    pub floor: f64,
    pub pause: f64,
    pub pause_procs: Vec<String>,
    pub freeing_cmds: Vec<String>,
    pub volumes: Option<Vec<PathBuf>>,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            warn: 5.0,
            reclaim: 3.0,
            floor: 2.0,
            pause: 1.0,
            freeing_cmds: FREEING_CMDS.iter().map(|s| s.to_string()).collect(),
            pause_procs: [
                "cargo",
                "rustc",
                "clippy-driver",
                "sccache",
                "pnpm",
                "npm",
                "bun",
                "esbuild",
            ]
            .map(String::from)
            .to_vec(),
            volumes: None,
        }
    }
}

impl Limits {
    /// `~/.claude/disk-guard.toml`. Numbers are quoted (`floor_pct = "2"`): the
    /// shared reader takes strings only. A key that does not parse keeps its
    /// default.
    pub fn from_config(config: &Config) -> Limits {
        let mut limits = Limits::default();
        let pct = |key: &str| {
            config
                .string(key)
                .and_then(|s| s.trim().parse::<f64>().ok())
        };
        if let Some(v) = pct("warn_pct") {
            limits.warn = v;
        }
        if let Some(v) = pct("reclaim_pct") {
            limits.reclaim = v;
        }
        if let Some(v) = pct("floor_pct") {
            limits.floor = v;
        }
        if let Some(v) = pct("pause_pct") {
            limits.pause = v;
        }
        if let Some(procs) = config.list("pause_procs") {
            limits.pause_procs = procs;
        }
        if let Some(cmds) = config.list("freeing_cmds") {
            limits.freeing_cmds = cmds;
        }
        limits.volumes = config
            .list("volumes")
            .map(|v| v.into_iter().map(PathBuf::from).collect());
        limits
    }
}

/// `DISK_GUARD_CONFIG` points one session (or one test) at its own config, and
/// its state files then live beside it instead of in `~/.claude`.
pub(crate) fn config_path() -> Option<PathBuf> {
    match std::env::var_os("DISK_GUARD_CONFIG") {
        Some(path) => Some(PathBuf::from(path)),
        None => std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".claude/disk-guard.toml")),
    }
}

pub(crate) fn state_dir() -> Option<PathBuf> {
    config_path().and_then(|p| p.parent().map(Path::to_path_buf))
}

pub(crate) fn load_limits() -> Limits {
    let Some(path) = config_path() else {
        return Limits::default();
    };
    match Config::read(path) {
        Ok(Some(config)) => Limits::from_config(&config),
        _ => Limits::default(),
    }
}

fn stat(path: &Path) -> Option<Volume> {
    let s = statvfs(path).ok()?;
    if s.flags().contains(FsFlags::ST_RDONLY) {
        return None;
    }
    let unit = s.fragment_size() as u64;
    Some(Volume {
        path: path.to_path_buf(),
        free: s.blocks_available() as u64 * unit,
        total: s.blocks() as u64 * unit,
    })
}

/// The boot disk plus every writable mount point directly under `/Volumes`,
/// unless the config names the volumes. On macOS `/` is the sealed read-only
/// system volume, so the boot disk is read through its data volume. A symlink
/// (`Macintosh HD` -> `/`) is skipped, and so is a directory on the same device
/// as `/Volumes`, which is not a mount.
pub(crate) fn volumes(limits: &Limits) -> Vec<Volume> {
    if let Some(paths) = &limits.volumes {
        return paths.iter().filter_map(|p| stat(p)).collect();
    }
    let mut out: Vec<Volume> = ["/System/Volumes/Data", "/"]
        .iter()
        .find_map(|p| stat(Path::new(p)))
        .into_iter()
        .collect();
    let parent = Path::new("/Volumes");
    let Ok(parent_dev) = std::fs::metadata(parent).map(|m| m.dev()) else {
        return out;
    };
    let Ok(entries) = std::fs::read_dir(parent) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_dir() || meta.dev() == parent_dev {
            continue;
        }
        out.extend(stat(&path));
    }
    out
}

/// One line per override: `<pct>\t<path>`. The user said "continue" for that
/// volume while it stays at or above `<pct>` free.
pub(crate) fn parse_overrides(text: &str) -> BTreeMap<PathBuf, f64> {
    text.lines()
        .filter_map(|line| {
            let (pct, path) = line.split_once('\t')?;
            Some((PathBuf::from(path), pct.trim().parse().ok()?))
        })
        .collect()
}

pub(crate) fn format_overrides(overrides: &BTreeMap<PathBuf, f64>) -> String {
    overrides
        .iter()
        .fold(String::new(), |mut out, (path, pct)| {
            let _ = writeln!(out, "{pct:.2}\t{}", path.display());
            out
        })
}

fn read_overrides(dir: &Path) -> BTreeMap<PathBuf, f64> {
    std::fs::read_to_string(dir.join("disk-guard-override"))
        .map(|t| parse_overrides(&t))
        .unwrap_or_default()
}

/// Volumes under the floor that no override covers.
pub(crate) fn under_floor<'a>(
    vols: &'a [Volume],
    limits: &Limits,
    overrides: &BTreeMap<PathBuf, f64>,
) -> Vec<&'a Volume> {
    vols.iter()
        .filter(|v| v.pct_free() < limits.floor)
        .filter(|v| overrides.get(&v.path).is_none_or(|o| v.pct_free() < *o))
        .collect()
}

#[derive(Debug, PartialEq)]
pub(crate) enum Verdict {
    Allow,
    Warn(String),
    Deny(String),
}

pub(crate) fn decide(
    tool: &str,
    vols: &[Volume],
    limits: &Limits,
    overrides: &BTreeMap<PathBuf, f64>,
) -> Verdict {
    if let Some(v) = fullest(under_floor(vols, limits, overrides)) {
        if !ALWAYS_ALLOWED.contains(&tool) {
            return Verdict::Deny(deny_reason(v, limits));
        }
    }
    match fullest(vols.iter().filter(|v| v.pct_free() < limits.warn)) {
        Some(v) => Verdict::Warn(warning(v, limits)),
        None => Verdict::Allow,
    }
}

fn fullest<'a>(vols: impl IntoIterator<Item = &'a Volume>) -> Option<&'a Volume> {
    vols.into_iter()
        .min_by(|a, b| a.pct_free().total_cmp(&b.pct_free()))
}

/// A billed deny reason: it carries the question to ask and nothing else.
pub(crate) fn deny_reason(v: &Volume, limits: &Limits) -> String {
    format!(
        "disk-guard: {}, under the {}% floor. Bash made only of cleanup commands (target-gc, rm, git worktree remove, cargo clean, brew cleanup, du, df) still runs. Otherwise stop and call AskUserQuestion: header \"Disk floor\", a question naming the volume and containing \"disk-guard\", options \"Free space first (Recommended)\", \"{CONTINUE}\", \"Stop this session\".",
        v.describe(),
        limits.floor
    )
}

pub(crate) fn warning(v: &Volume, limits: &Limits) -> String {
    format!(
        "disk-guard: {}. Under {}% a reclaim session starts; under {}% every tool call but cleanup is blocked. Avoid large builds or installs there.",
        v.describe(),
        limits.reclaim,
        limits.floor
    )
}

/// Every command in this Bash line is in `freeing_cmds`. Fails closed: any
/// syntax a word-level check cannot see through rejects the whole line, and the
/// head is the literal first word, so `env`, `xargs` or `FOO=1` never pass.
pub(crate) fn frees_space(command: &str, limits: &Limits) -> bool {
    let quiet = ["2>/dev/null", "&>/dev/null", ">/dev/null"]
        .iter()
        .fold(command.to_string(), |c, r| c.replace(r, ""));
    if quiet.trim().is_empty() || OPAQUE.iter().any(|o| quiet.contains(o)) {
        return false;
    }
    let mut segs = shell::segments(&quiet).into_iter().peekable();
    segs.peek().is_some() && segs.all(|seg| segment_frees(&seg.words, &limits.freeing_cmds))
}

fn segment_frees(words: &[String], allowed: &[String]) -> bool {
    let Some(head) = words.first().map(String::as_str) else {
        return true;
    };
    let mut rest = &words[1..];
    while head == "git" && rest.first().is_some_and(|w| w == "-C") && rest.len() > 1 {
        rest = &rest[2..];
    }
    let forbidden = FORBIDDEN_FLAGS
        .iter()
        .filter(|(cmd, _)| *cmd == head)
        .flat_map(|(_, flags)| flags.iter());
    let globbed_flag = |w: &String| w.starts_with('-') && w.contains(['*', '?', '[']);
    if forbidden.clone().next().is_some() && rest.iter().any(globbed_flag) {
        return false;
    }
    if forbidden
        .clone()
        .any(|f| rest.iter().any(|w| w.starts_with(f)))
    {
        return false;
    }
    allowed.iter().any(|entry| {
        let mut parts = entry.split_whitespace();
        parts.next() == Some(head)
            && parts
                .enumerate()
                .all(|(i, want)| rest.get(i).is_some_and(|w| w == want))
    })
}

/// The user answered "Continue anyway" to a question this guard asked for.
pub(crate) fn chose_continue(payload: &Value) -> bool {
    let asked = payload["tool_input"]["questions"]
        .as_array()
        .is_some_and(|qs| {
            qs.iter().any(|q| {
                q["question"]
                    .as_str()
                    .is_some_and(|s| s.contains("disk-guard"))
            })
        });
    if !asked {
        return false;
    }
    let picked = |v: &Value| {
        v.as_object().is_some_and(|m| {
            m.values()
                .any(|a| a.as_str().is_some_and(|s| s.starts_with(CONTINUE)))
        })
    };
    picked(&payload["tool_input"]["answers"])
        || picked(&payload["tool_response"]["answers"])
        || payload["tool_response"]
            .as_str()
            .is_some_and(|s| s.contains(&format!("=\"{CONTINUE}")))
}

pub(crate) fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn run(payload: &Value) -> ! {
    let Some(dir) = state_dir() else {
        hook::allow()
    };
    let limits = load_limits();
    let vols = volumes(&limits);
    let mut overrides = read_overrides(&dir);
    let tool = hook::str_at(payload, &["tool_name"]);

    if disk_reclaim::is_reclaim_session() {
        hook::allow()
    }

    if hook::str_at(payload, &["hook_event_name"]) == "PreToolUse" {
        if tool == "Bash" && frees_space(hook::str_at(payload, &["tool_input", "command"]), &limits)
        {
            hook::allow()
        }
        match decide(tool, &vols, &limits, &overrides) {
            Verdict::Deny(reason) => hook::deny(&reason),
            _ => hook::allow(),
        }
    }

    if tool == "AskUserQuestion" && chose_continue(payload) {
        let mut notes = Vec::new();
        for v in under_floor(&vols, &limits, &overrides) {
            let until = (v.pct_free() - OVERRIDE_STEP_PCT).max(0.0);
            notes.push(format!(
                "{} allowed until it drops below {until:.1}% free",
                v.path.display()
            ));
            overrides.insert(v.path.clone(), until);
        }
        let _ = std::fs::write(
            dir.join("disk-guard-override"),
            format_overrides(&overrides),
        );
        if notes.is_empty() {
            hook::allow();
        }
        hook::additional_context(&format!("disk-guard: continuing; {}.", notes.join("; ")));
    }

    if let Verdict::Warn(text) = decide(tool, &vols, &limits, &overrides) {
        let stamp = dir.join("disk-guard-warned");
        let last = std::fs::read_to_string(&stamp)
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0);
        let now = now_secs();
        if now.saturating_sub(last) >= WARN_EVERY_SECS {
            let _ = std::fs::write(&stamp, now.to_string());
            hook::additional_context(&text);
        }
    }
    hook::allow()
}

pub(crate) fn notify(message: &str) {
    let script = format!(
        "display notification \"{}\" with title \"disk-watch\"",
        message.replace('"', "'")
    );
    let _ = Command::new("osascript").args(["-e", &script]).output();
}

fn pids_named(name: &str) -> Vec<i32> {
    Command::new("pgrep")
        .args(["-x", name])
        .output()
        .map(|o| parse_pids(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default()
}

pub(crate) fn parse_pids(text: &str) -> Vec<i32> {
    text.lines().filter_map(|l| l.trim().parse().ok()).collect()
}

/// `cargo clean` for `/Users/me/.rustup/toolchains/x/bin/cargo clean`, so a
/// rustup-launched cleanup matches `freeing_cmds`.
pub(crate) fn bare_argv0(args: &str) -> String {
    match args.split_once(' ') {
        Some((head, rest)) => format!("{} {rest}", head.rsplit('/').next().unwrap_or(head)),
        None => args.rsplit('/').next().unwrap_or(args).to_string(),
    }
}

/// One `ps -o <field>` value for `pid`, empty when it is gone.
fn ps_field(pid: i32, field: &str) -> String {
    Command::new("ps")
        .args(["-o", field, "-p", &pid.to_string()])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// `pid -> ppid` for every process, from one `ps` call.
fn parent_map() -> BTreeMap<i32, i32> {
    Command::new("ps")
        .args(["-axo", "pid=,ppid="])
        .output()
        .map(|o| parse_parents(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default()
}

pub(crate) fn parse_parents(text: &str) -> BTreeMap<i32, i32> {
    text.lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?))
        })
        .collect()
}

/// `pid` is `root` or descends from it.
pub(crate) fn descends_from(pid: i32, root: i32, parents: &BTreeMap<i32, i32>) -> bool {
    let mut at = pid;
    for _ in 0..64 {
        if at == root {
            return true;
        }
        match parents.get(&at) {
            Some(&p) if p > 1 && p != at => at = p,
            _ => return false,
        }
    }
    false
}

/// One launchd tick. Starts the reclaim session under `reclaim_pct`. Pauses
/// under `pause_pct`, sparing the reclaim session's tree and any process whose
/// own command line frees space (`cargo clean`); resumes what it
/// paused once every volume is `RESUME_MARGIN_PCT` above it, so it does not
/// flap.
pub fn watch() -> ExitCode {
    let Some(dir) = state_dir() else {
        return ExitCode::SUCCESS;
    };
    let limits = load_limits();
    let vols = volumes(&limits);
    let ledger = dir.join("disk-guard-paused");
    let mut paused = std::fs::read_to_string(&ledger)
        .map(|t| parse_pids(&t))
        .unwrap_or_default();

    if let Some(low) = fullest(vols.iter().filter(|v| v.pct_free() < limits.reclaim)) {
        disk_reclaim::kick(&dir, low);
    }

    if let Some(low) = vols.iter().find(|v| v.pct_free() < limits.pause) {
        let reclaimer = disk_reclaim::live_pid(&dir);
        let parents = if reclaimer.is_some() {
            parent_map()
        } else {
            BTreeMap::new()
        };
        let spared = |pid: i32| {
            reclaimer.is_some_and(|r| {
                descends_from(pid, r, &parents) || ps_field(pid, "pgid=").parse() == Ok(r)
            }) || frees_space(&bare_argv0(&ps_field(pid, "args=")), &limits)
        };
        let mut fresh = Vec::new();
        for name in &limits.pause_procs {
            for pid in pids_named(name) {
                if !paused.contains(&pid)
                    && !spared(pid)
                    && kill(Pid::from_raw(pid), Signal::SIGSTOP).is_ok()
                {
                    fresh.push(pid);
                }
            }
        }
        if !fresh.is_empty() {
            paused.extend(&fresh);
            let _ = std::fs::write(&ledger, pids_text(&paused));
            notify(&format!(
                "{}. Paused {} build processes; free space, they resume on their own.",
                low.describe(),
                fresh.len()
            ));
        }
        return ExitCode::SUCCESS;
    }

    let clear = vols
        .iter()
        .all(|v| v.pct_free() >= limits.pause + RESUME_MARGIN_PCT);
    if clear && !paused.is_empty() {
        for pid in paused
            .iter()
            .filter(|p| ps_field(**p, "stat=").starts_with('T'))
        {
            let _ = kill(Pid::from_raw(*pid), Signal::SIGCONT);
        }
        let _ = std::fs::remove_file(&ledger);
        notify(&format!("Resumed {} build processes.", paused.len()));
    }
    ExitCode::SUCCESS
}

fn pids_text(pids: &[i32]) -> String {
    pids.iter().fold(String::new(), |mut out, pid| {
        let _ = writeln!(out, "{pid}");
        out
    })
}

pub(crate) fn plist(exe: &Path, log: &Path) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{LABEL}</string>
  <key>ProgramArguments</key>
  <array><string>{}</string><string>disk-watch</string></array>
  <key>StartInterval</key><integer>30</integer>
  <key>RunAtLoad</key><true/>
  <key>StandardErrorPath</key><string>{}</string>
</dict>
</plist>
"#,
        exe.display(),
        log.display()
    )
}

/// `disk-watch install`: write both LaunchAgents, the 30 s watcher and the
/// on-demand reclaim job it kicks, and (re)load them.
pub fn install() -> ExitCode {
    let (Some(dir), Some(home), Ok(exe)) = (
        state_dir(),
        std::env::var_os("HOME").map(PathBuf::from),
        std::env::current_exe(),
    ) else {
        eprintln!("disk-watch install: no HOME or no path to this binary");
        return ExitCode::FAILURE;
    };
    let agents = home.join("Library/LaunchAgents");
    let path_env = std::env::var("PATH").unwrap_or_default();
    let jobs = [
        (LABEL, plist(&exe, &dir.join("disk-guard-watch.log"))),
        (
            disk_reclaim::LABEL,
            disk_reclaim::plist(&exe, &dir.join("disk-guard-reclaim.log"), &path_env),
        ),
    ];
    for (label, contents) in jobs {
        if let Err(e) = load_agent(&agents, label, &contents) {
            eprintln!("disk-watch install: {e}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

fn load_agent(agents: &Path, label: &str, contents: &str) -> Result<(), String> {
    let path = agents.join(format!("{label}.plist"));
    std::fs::create_dir_all(agents)
        .and_then(|()| std::fs::write(&path, contents))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let domain = format!("gui/{}", nix::unistd::getuid());
    let _ = Command::new("launchctl")
        .args(["bootout", &format!("{domain}/{label}")])
        .output();
    match Command::new("launchctl")
        .args(["bootstrap", &domain])
        .arg(&path)
        .status()
    {
        Ok(s) if s.success() => {
            println!("disk-watch: loaded {}", path.display());
            Ok(())
        }
        _ => Err(format!("launchctl bootstrap failed for {}", path.display())),
    }
}

#[cfg(test)]
#[path = "disk_guard_tests.rs"]
mod disk_guard_tests;
