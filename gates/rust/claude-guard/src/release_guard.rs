//! `PreToolUse` on Bash: while a release gate run holds the machine, builds,
//! test runs, `task` and pushes wait.
//!
//! A gate coordinator in release mode writes `~/.local/state/release-freeze.json`
//! (`RELEASE_FREEZE_FILE` overrides) and removes it when the run ends. Under
//! load the release run starved: of 30 full runs on one 12-core machine, 15 were
//! killed at the one-hour cap while other sessions' builds held the load at 66.
//! Only new work is held back; builds already running finish.
//!
//! A push is held only from the frozen checkout (the file's `checkout`): other
//! repos' pushes start no build here, and holding them stalled every session
//! for the length of the run. A freeze that names no checkout holds every push.
//!
//! The file names its expiry, so one a crashed coordinator left behind stops
//! blocking on its own. A missing, unreadable or expired file allows.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::hook;

pub fn run(payload: &Value) -> ! {
    let command = hook::str_at(payload, &["tool_input", "command"]);
    let cwd = match hook::str_at(payload, &["cwd"]) {
        "" => std::env::current_dir().unwrap_or_default(),
        dir => PathBuf::from(dir),
    };
    let Some(freeze) = read(&freeze_file()) else {
        hook::allow()
    };
    let now = now_secs();
    if freeze.expires_at > now {
        let frozen = Some(Path::new(&freeze.checkout)).filter(|p| !p.as_os_str().is_empty());
        if let Some(what) = held(command, &cwd, frozen) {
            hook::deny(&reason(&freeze, &what, now));
        }
    }
    hook::allow()
}

#[derive(Debug, PartialEq)]
pub(crate) struct Freeze {
    pub holder: String,
    pub checkout: String,
    pub sha: String,
    pub expires_at: u64,
}

pub(crate) fn parse(text: &str) -> Option<Freeze> {
    let v: Value = serde_json::from_str(text).ok()?;
    Some(Freeze {
        holder: hook::str_at(&v, &["holder"]).to_owned(),
        checkout: hook::str_at(&v, &["checkout"]).to_owned(),
        sha: hook::str_at(&v, &["sha"]).to_owned(),
        expires_at: v.get("expires_at")?.as_u64()?,
    })
}

fn read(path: &PathBuf) -> Option<Freeze> {
    parse(&std::fs::read_to_string(path).ok()?)
}

fn freeze_file() -> PathBuf {
    if let Some(file) = std::env::var_os("RELEASE_FREEZE_FILE").filter(|v| !v.is_empty()) {
        return PathBuf::from(file);
    }
    let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("/tmp"), PathBuf::from);
    home.join(".local/state/release-freeze.json")
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

const CARGO_HEAVY: &[&str] = &[
    "build", "b", "test", "t", "check", "c", "clippy", "nextest", "run", "r", "install", "bench",
    "doc",
];
const BUN_HEAVY: &[&str] = &["run", "test", "build", "x", "install", "i", "add"];
const ALWAYS_HEAVY: &[&str] = &[
    "task",
    "bunx",
    "npm",
    "npx",
    "pnpm",
    "yarn",
    "vitest",
    "playwright",
    "tauri",
];
/// Words that run the next word as the real command, and the flags of theirs
/// that take a value.
const WRAPPERS: &[&str] = &["env", "nice", "time", "command", "exec", "sudo"];
const WRAPPER_VALUE_FLAGS: &[&str] = &["-n", "-u", "-g", "-C"];
/// `rtk <sub> cmd...` runs `cmd`; any other `rtk <word>` is rtk's own tool.
const RTK_PASSTHROUGH: &[&str] = &["err", "proxy", "run"];
/// Global options that take a value and come before the subcommand.
const GIT_VALUE_FLAGS: &[&str] = &["-C", "-c", "--git-dir", "--work-tree", "--namespace"];
const CARGO_VALUE_FLAGS: &[&str] = &["-C", "-Z", "--config", "--color"];
const BUN_VALUE_FLAGS: &[&str] = &["--cwd", "--config", "-c"];

/// What the command, run in `cwd`, would start that the freeze holds back, if
/// anything. A `git push` is held only when its repo is the `frozen` checkout,
/// or when either cannot be resolved.
pub(crate) fn held(command: &str, cwd: &Path, frozen: Option<&Path>) -> Option<String> {
    let frozen = frozen.map(|f| checkout_of(f).unwrap_or_else(|| f.to_path_buf()));
    let mut dir = cwd.to_path_buf();
    for words in segments(&without_heredocs(command)) {
        if let [cd, to] = words.as_slice() {
            if cd == "cd" {
                dir = dir.join(expand_home(to));
                continue;
            }
        }
        let Some((what, git_args)) = held_segment(&words) else {
            continue;
        };
        let elsewhere = what == "git push"
            && frozen.as_ref().is_some_and(|frozen| {
                checkout_of(&git_repo(git_args, &dir)).is_some_and(|repo| &repo != frozen)
            });
        if !elsewhere {
            return Some(what);
        }
    }
    None
}

fn expand_home(path: &str) -> PathBuf {
    match path.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => {
            let home = std::env::var_os("HOME").map_or_else(PathBuf::new, PathBuf::from);
            home.join(rest.trim_start_matches('/'))
        }
        _ => PathBuf::from(path),
    }
}

/// The directory git acts on: `--work-tree`, else `--git-dir` (its parent when
/// it is a `.git`), else the cwd after any `-C`.
fn git_repo(args: &[String], cwd: &Path) -> PathBuf {
    let mut dir = cwd.to_path_buf();
    let (mut git_dir, mut work_tree) = (None, None);
    let mut i = 0;
    while let Some(word) = args.get(i) {
        let (flag, inline) = match word.split_once('=') {
            Some((flag, value)) if flag.starts_with("--") => (flag, Some(value.to_owned())),
            _ => (word.as_str(), None),
        };
        if !GIT_VALUE_FLAGS.contains(&flag) {
            if !word.starts_with('-') {
                break;
            }
            i += 1;
            continue;
        }
        let value = match inline {
            Some(value) => value,
            None => {
                i += 1;
                args.get(i).cloned().unwrap_or_default()
            }
        };
        i += 1;
        let path = dir.join(expand_home(&value));
        match flag {
            "-C" => dir = path,
            "--git-dir" => git_dir = Some(path),
            "--work-tree" => work_tree = Some(path),
            _ => {}
        }
    }
    let from_git_dir = git_dir.map(|g| match g.file_name() {
        Some(name) if name == ".git" => g.parent().map_or(g.clone(), Path::to_path_buf),
        _ => g,
    });
    work_tree.or(from_git_dir).unwrap_or(dir)
}

/// The checkout holding `path`: the nearest ancestor with a `.git`, after
/// symlinks resolve. `None` when the path does not exist or is in no checkout.
fn checkout_of(path: &Path) -> Option<PathBuf> {
    let path = path.canonicalize().ok()?;
    path.ancestors()
        .find(|dir| dir.join(".git").exists())
        .map(Path::to_path_buf)
}

/// Drops heredoc bodies: their lines are data, not commands.
fn without_heredocs(command: &str) -> String {
    let mut out = String::new();
    let mut terminator: Option<String> = None;
    for line in command.lines() {
        if let Some(end) = &terminator {
            if line.trim() == end {
                terminator = None;
            }
            continue;
        }
        if let Some(at) = line.find("<<") {
            let word: String = line[at + 2..]
                .trim_start_matches('-')
                .trim_start()
                .chars()
                .take_while(|c| !c.is_whitespace() && !matches!(c, ';' | '|' | '&' | ')'))
                .filter(|c| !matches!(c, '\'' | '"'))
                .collect();
            if !word.is_empty() {
                terminator = Some(word);
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Splits on `;`, `|`, `&`, parentheses and newlines outside quotes, then into
/// words with the quotes removed, so `X="-D warnings" cargo` stays two words.
fn segments(command: &str) -> Vec<Vec<String>> {
    let mut all = Vec::new();
    let mut words = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut quote: Option<char> = None;
    for c in command.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => word.push(c),
            None => match c {
                '\'' | '"' => {
                    quote = Some(c);
                    in_word = true;
                }
                '\n' | ';' | '|' | '&' | '(' | ')' => {
                    if in_word {
                        words.push(std::mem::take(&mut word));
                        in_word = false;
                    }
                    if !words.is_empty() {
                        all.push(std::mem::take(&mut words));
                    }
                }
                c if c.is_whitespace() => {
                    if in_word {
                        words.push(std::mem::take(&mut word));
                        in_word = false;
                    }
                }
                c => {
                    word.push(c);
                    in_word = true;
                }
            },
        }
    }
    if in_word {
        words.push(word);
    }
    if !words.is_empty() {
        all.push(words);
    }
    all
}

/// What the segment would start, and the arguments of its program.
fn held_segment(words: &[String]) -> Option<(String, &[String])> {
    let mut rest = words;
    while let Some((first, tail)) = rest.split_first() {
        let program = first.rsplit('/').next().unwrap_or(first);
        let assignment = first.contains('=') && !first.starts_with('-');
        if assignment {
            rest = tail;
        } else if WRAPPERS.contains(&program) {
            rest = skip_flags(tail, WRAPPER_VALUE_FLAGS);
        } else if program == "rtk" {
            rest = match tail.split_first() {
                Some((sub, cmd)) if RTK_PASSTHROUGH.contains(&sub.as_str()) => cmd,
                _ => tail,
            };
        } else if program == "timeout" || program == "gtimeout" {
            rest = skip_timeout_args(tail);
        } else {
            return classify(program, tail).map(|what| (what, tail));
        }
    }
    None
}

/// Leading `-x` words, and the value after any in `value_flags`.
fn skip_flags<'a>(words: &'a [String], value_flags: &[&str]) -> &'a [String] {
    let mut i = 0;
    while let Some(word) = words.get(i) {
        if value_flags.contains(&word.as_str()) {
            i += 2;
        } else if word.starts_with('-') || word.starts_with('+') {
            i += 1;
        } else {
            break;
        }
    }
    words.get(i..).unwrap_or(&[])
}

/// `timeout [-k N] [--foreground] [-s SIG] DURATION cmd...` → `cmd...`.
fn skip_timeout_args(tail: &[String]) -> &[String] {
    let rest = skip_flags(tail, &["-k", "-s", "--kill-after", "--signal"]);
    rest.get(1..).unwrap_or(&[])
}

fn classify(program: &str, args: &[String]) -> Option<String> {
    let value_flags = match program {
        "git" => GIT_VALUE_FLAGS,
        "cargo" => CARGO_VALUE_FLAGS,
        "bun" => BUN_VALUE_FLAGS,
        _ => &[],
    };
    let sub = skip_flags(args, value_flags).first().map(String::as_str);
    let heavy = match program {
        "cargo" => sub.is_some_and(|s| CARGO_HEAVY.contains(&s)),
        "bun" => sub.is_some_and(|s| BUN_HEAVY.contains(&s)),
        "git" => sub == Some("push"),
        p => ALWAYS_HEAVY.contains(&p),
    };
    heavy.then(|| match sub {
        Some(s) if matches!(program, "cargo" | "bun" | "git" | "task") => format!("{program} {s}"),
        _ => program.to_owned(),
    })
}

pub(crate) fn reason(freeze: &Freeze, what: &str, now: u64) -> String {
    let minutes = freeze.expires_at.saturating_sub(now).div_ceil(60);
    let sha: String = freeze.sha.chars().take(9).collect();
    format!(
        "release-guard: a release gate run holds this machine ({}, commit {sha}), so `{what}` waits. \
         The freeze ends when the run does, at the latest in {minutes} min. Meanwhile do work that does \
         not build or test (read, edit, plan) and retry after. If this cannot wait, ask the user.",
        freeze.holder
    )
}

#[cfg(test)]
#[path = "release_guard_tests.rs"]
mod release_guard_tests;
