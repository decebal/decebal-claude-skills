//! `claude-guard pi-lane` — the per-call guard for a pi lane, called by the
//! `pi-guard.ts` extension before every tool call.
//!
//! Unlike the hooks, this one fails CLOSED: an unknown tool, an unreadable
//! policy or a shape it cannot read is a deny, and an internal error exits
//! non-zero, which pi-guard also treats as a deny. The OS sandbox is the
//! boundary; this guard gives the model a readable refusal and leaves a log.
//! Files written by a command's own arguments (`cp`, `tee`, `sed -i`, `ln`)
//! are left to the sandbox; only redirects and the write/edit tools are
//! path-checked here.
//!
//! stdin: `{"tool":<name>,"input":<pi tool input>,"lane":<absolute lane dir>}`.
//! stdout: one line, `{"decision":"allow"|"deny","reason":...}`.
//! Each call appends `{"ts","tool","decision","rule"}` to `<lane>/guard.jsonl`;
//! the command text never reaches the log.

use crate::infra::{self, shell};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

/// Lane files the lane itself must never write: the launcher's inputs and the
/// guard's own outputs.
const LANE_PROTECTED: [&str; 5] = [
    "policy.json",
    "sandbox.json",
    "task.md",
    "guard.jsonl",
    "guard.ready",
];

const SHELLS: [&str; 9] = [
    "bash", "sh", "zsh", "dash", "ksh", "fish", "csh", "tcsh", "mksh",
];

/// Builtins that run a string or a file as shell code.
const EVALUATORS: [&str; 5] = ["eval", "source", ".", "trap", "fc"];

/// Commands that leave the lane: forge, terminals, other agents, the tracker,
/// the keychain, the desktop and the network.
const DENIED: [&str; 23] = [
    "gh",
    "hc",
    "hc-route",
    "claude",
    "codex",
    "pi",
    "cn",
    "security",
    "osascript",
    "open",
    "ssh",
    "scp",
    "sftp",
    "rsync",
    "nc",
    "ncat",
    "netcat",
    "telnet",
    "curl",
    "wget",
    "ftp",
    "launchctl",
    "defaults",
];

const GIT_ALLOWED: [&str; 25] = [
    "status",
    "diff",
    "log",
    "show",
    "add",
    "commit",
    "rev-parse",
    "ls-files",
    "grep",
    "blame",
    "mv",
    "rm",
    "restore",
    "checkout",
    "switch",
    "branch",
    "merge-base",
    "describe",
    "shortlog",
    "cat-file",
    "rev-list",
    "reset",
    "apply",
    "format-patch",
    "help",
];

/// Global options that change nothing about which repository or config git
/// reads. Every other option before the subcommand is denied.
const GIT_GLOBAL_OK: [&str; 3] = ["--no-pager", "-P", "--no-optional-locks"];

/// Variables that redirect what git, the shell or the loader reads.
const ENV_DENIED_PREFIX: [&str; 3] = ["GIT_", "DYLD_", "LD_"];
const ENV_DENIED: [&str; 9] = [
    "PAGER",
    "EDITOR",
    "VISUAL",
    "BASH_ENV",
    "ENV",
    "PROMPT_COMMAND",
    "HOME",
    "XDG_CONFIG_HOME",
    "ZDOTDIR",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub allow: bool,
    pub rule: &'static str,
    pub reason: String,
}

fn allow() -> Outcome {
    Outcome {
        allow: true,
        rule: "allow",
        reason: "allowed".into(),
    }
}

fn deny(rule: &'static str, reason: impl Into<String>) -> Outcome {
    Outcome {
        allow: false,
        rule,
        reason: format!("{} (claude-guard pi-lane)", reason.into()),
    }
}

/// `<lane>/policy.json`, with every root resolved the way a target is, so a
/// `/tmp` → `/private/tmp` symlink cannot make an inside path look outside.
#[derive(Debug, Clone)]
pub struct Policy {
    pub lane: PathBuf,
    pub repo: PathBuf,
    pub writable: Vec<PathBuf>,
    pub read_allow: Vec<PathBuf>,
    pub deny_prefixes: Vec<String>,
    pub infra_guard: bool,
}

impl Policy {
    pub fn load(lane: &Path) -> Result<Policy, String> {
        let text = std::fs::read_to_string(lane.join("policy.json"))
            .map_err(|e| format!("policy.json unreadable: {e}"))?;
        let v: Value =
            serde_json::from_str(&text).map_err(|e| format!("policy.json unparseable: {e}"))?;
        if v.get("schema").and_then(Value::as_u64) != Some(1) {
            return Err("policy.json schema is not 1".into());
        }
        let root = |s: &str| -> Result<PathBuf, String> {
            if !Path::new(s).is_absolute() {
                return Err(format!("policy.json path is not absolute: {s}"));
            }
            resolve(Path::new("/"), s).ok_or_else(|| format!("policy.json path unresolvable: {s}"))
        };
        let roots = |key: &str| -> Result<Vec<PathBuf>, String> {
            v.get(key)
                .and_then(Value::as_array)
                .ok_or_else(|| format!("policy.json has no {key} list"))?
                .iter()
                .map(|p| {
                    p.as_str()
                        .ok_or_else(|| format!("{key} holds a non-string"))
                })
                .map(|p| p.and_then(root))
                .collect()
        };
        let repo = v
            .get("repo")
            .and_then(Value::as_str)
            .ok_or("policy.json has no repo")?;
        Ok(Policy {
            lane: root(&lane.to_string_lossy())?,
            repo: root(repo)?,
            writable: roots("writable")?,
            read_allow: roots("read_allow")?,
            deny_prefixes: v
                .get("deny_prefixes")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .filter(|s| !s.trim().is_empty())
                        .map(|s| s.trim().to_string())
                        .collect()
                })
                .unwrap_or_default(),
            infra_guard: v
                .get("infra_guard")
                .and_then(Value::as_bool)
                .unwrap_or(true),
        })
    }
}

/// The guard's entry point; never returns into `main`'s allow-on-garbage path.
pub fn run() -> ExitCode {
    let mut buf = String::new();
    if let Err(e) = std::io::stdin().read_to_string(&mut buf) {
        eprintln!("claude-guard pi-lane: stdin: {e}");
        return ExitCode::from(1);
    }
    match handle(&buf) {
        Ok(out) => {
            let decision = if out.allow { "allow" } else { "deny" };
            println!("{}", json!({"decision": decision, "reason": out.reason}));
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("claude-guard pi-lane: {e}");
            ExitCode::from(1)
        }
    }
}

/// Parse, decide and log one call. `Err` is an internal error: the caller
/// exits non-zero and pi-guard blocks.
pub fn handle(stdin: &str) -> Result<Outcome, String> {
    let req: Value =
        serde_json::from_str(stdin).map_err(|e| format!("request unparseable: {e}"))?;
    let lane = req
        .get("lane")
        .and_then(Value::as_str)
        .filter(|l| Path::new(l).is_absolute())
        .ok_or("request has no absolute lane")?;
    let lane = Path::new(lane);
    let tool = req.get("tool").and_then(Value::as_str).unwrap_or("");
    let out = match Policy::load(lane) {
        Ok(policy) => decide(tool, req.get("input").unwrap_or(&Value::Null), &policy),
        Err(e) => deny("policy", format!("lane policy missing or invalid: {e}")),
    };
    log(lane, tool, &out)?;
    Ok(out)
}

fn log(lane: &Path, tool: &str, out: &Outcome) -> Result<(), String> {
    use std::os::unix::fs::OpenOptionsExt;
    let tool: String = tool.chars().take(64).collect();
    let line = json!({
        "ts": rfc3339_now(),
        "tool": tool,
        "decision": if out.allow { "allow" } else { "deny" },
        "rule": out.rule,
    });
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .custom_flags(nix::fcntl::OFlag::O_NOFOLLOW.bits())
        .open(lane.join("guard.jsonl"))
        .map_err(|e| format!("guard.jsonl: {e}"))?;
    f.write_all(format!("{line}\n").as_bytes())
        .map_err(|e| format!("guard.jsonl: {e}"))
}

pub fn decide(tool: &str, input: &Value, policy: &Policy) -> Outcome {
    match tool {
        "bash" | "user_bash" => match input.get("command").and_then(Value::as_str) {
            Some(cmd) => check_bash(cmd, policy),
            None => deny("input", "bash call has no command"),
        },
        "write" | "edit" => match path_input(input) {
            Some(p) => check_write(p, policy),
            None => deny("input", format!("{tool} call has no path")),
        },
        "read" => match path_input(input) {
            Some(p) => check_read(p, policy),
            None => deny("input", "read call has no path"),
        },
        _ => deny(
            "unknown-tool",
            format!("tool `{tool}` is not one of read, bash, edit, write"),
        ),
    }
}

fn path_input(input: &Value) -> Option<&str> {
    input
        .get("path")
        .or_else(|| input.get("file_path"))
        .and_then(Value::as_str)
        .filter(|p| !p.is_empty())
}

fn check_write(raw: &str, policy: &Policy) -> Outcome {
    match write_target(&policy.repo, raw, policy) {
        Ok(()) => allow(),
        Err(o) => o,
    }
}

fn check_read(raw: &str, policy: &Policy) -> Outcome {
    match resolve(&policy.repo, raw) {
        Some(p) if policy.read_allow.iter().any(|r| p.starts_with(r)) => allow(),
        Some(_) => deny(
            "read-outside",
            format!("`{raw}` is outside the lane's read allowlist"),
        ),
        None => deny("read-unresolvable", format!("`{raw}` cannot be resolved")),
    }
}

fn write_target(base: &Path, raw: &str, policy: &Policy) -> Result<(), Outcome> {
    let Some(p) = resolve(base, raw) else {
        return Err(deny(
            "write-unresolvable",
            format!("`{raw}` cannot be resolved"),
        ));
    };
    if !policy.writable.iter().any(|w| p.starts_with(w)) {
        return Err(deny(
            "write-outside",
            format!("`{raw}` is outside the lane's writable paths"),
        ));
    }
    let lc = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
    let target = lc(&p);
    let in_meta = target.strip_prefix(lc(&policy.repo)).is_ok_and(|rest| {
        rest.components()
            .any(|c| matches!(c, Component::Normal(n) if n == ".git" || n == ".pi"))
    });
    if in_meta {
        return Err(deny(
            "write-git-meta",
            format!("`{raw}` is under a .git or .pi directory"),
        ));
    }
    if LANE_PROTECTED
        .iter()
        .any(|f| target == lc(&policy.lane.join(f)))
    {
        return Err(deny(
            "write-protected",
            format!("`{raw}` is a lane control file"),
        ));
    }
    Ok(())
}

/// Resolve `raw` against `base` the way the kernel would: each existing
/// component canonicalized (symlinks followed), `..` applied to the real
/// parent, and a missing tail taken literally. A dangling symlink is `None`,
/// since writing through it would create its target.
pub fn resolve(base: &Path, raw: &str) -> Option<PathBuf> {
    let joined = if raw == "~" || raw.starts_with("~/") {
        let home = std::env::var("HOME").ok()?;
        PathBuf::from(home).join(raw.trim_start_matches('~').trim_start_matches('/'))
    } else if raw.starts_with('~') {
        return None;
    } else {
        base.join(raw)
    };
    let mut cur = PathBuf::from("/");
    for comp in joined.components() {
        match comp {
            Component::RootDir | Component::Prefix(_) | Component::CurDir => {}
            Component::ParentDir => {
                cur.pop();
            }
            Component::Normal(c) => {
                let next = cur.join(c);
                cur = match std::fs::symlink_metadata(&next) {
                    Ok(_) => std::fs::canonicalize(&next).ok()?,
                    Err(_) => next,
                };
            }
        }
    }
    Some(cur)
}

/// The text a parse cannot see through: substitutions run wherever they
/// appear, and a heredoc body hides quote state, so with a heredoc present
/// every `$(` and backtick counts.
fn substitution(cmd: &str) -> Option<&'static str> {
    let heredoc = cmd
        .match_indices("<<")
        .any(|(i, _)| !cmd[i..].starts_with("<<<"));
    let chars: Vec<char> = cmd.chars().collect();
    let mut quote: Option<char> = None;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        let single = quote == Some('\'') && !heredoc;
        if !single {
            if c == '`' {
                return Some("backtick command substitution");
            }
            if c == '$' && next == Some('(') {
                return Some("`$( )` command substitution");
            }
        }
        if quote.is_none() && (c == '<' || c == '>') && next == Some('(') {
            return Some("process substitution");
        }
        match (quote, c) {
            (None, '\\') | (Some('"'), '\\') => i += 1,
            (None, '\'' | '"') => quote = Some(c),
            (Some(q), _) if c == q => quote = None,
            _ => {}
        }
        i += 1;
    }
    None
}

pub fn check_bash(cmd: &str, policy: &Policy) -> Outcome {
    if cmd.trim().is_empty() {
        return deny("input", "empty command");
    }
    if let Some(what) = substitution(cmd) {
        return deny(
            "substitution",
            format!("{what} is not allowed in a pi lane"),
        );
    }

    // Every directory a relative redirect may land in: the repo, then each
    // `cd` target in order. `None` is a `cd` the parse cannot follow.
    let mut bases: Vec<Option<PathBuf>> = vec![Some(policy.repo.clone())];
    for line in shell::logical_lines(cmd) {
        for seg in &line {
            if seg.background {
                return deny("background", "a background `&` is not allowed in a pi lane");
            }
            if let Err(o) = check_segment(seg, policy, &mut bases) {
                return o;
            }
        }
    }
    for prefix in &policy.deny_prefixes {
        if cmd.trim_start().starts_with(prefix.as_str()) {
            return deny(
                "deny-prefix",
                format!("command matches the lane deny prefix `{prefix}`"),
            );
        }
    }

    if policy.infra_guard {
        let payload = json!({
            "hook_event_name": "PreToolUse",
            "tool_name": "Bash",
            "cwd": policy.repo.to_string_lossy(),
            "tool_input": {"command": cmd},
        });
        match infra::decide(&payload) {
            infra::Decision::Allow => {}
            infra::Decision::Deny(r) | infra::Decision::Ask(r) => {
                return deny(
                    "infra-guard",
                    format!("infra-guard refuses this command: {r}"),
                );
            }
        }
    }
    allow()
}

fn check_segment(
    seg: &shell::Segment,
    policy: &Policy,
    bases: &mut Vec<Option<PathBuf>>,
) -> Result<(), Outcome> {
    for target in &seg.writes {
        check_redirect(target, true, policy, bases)?;
    }
    if let Some(src) = &seg.stdin {
        check_redirect(src, false, policy, bases)?;
    }
    let words = strip_wrappers(&seg.words)?;
    if let Some(head) = words.first().map(String::as_str) {
        let runs_code = SHELLS.contains(&head) || is_interpreter(head);
        if runs_code && (seg.heredoc.is_some() || seg.raw.contains("<<<")) {
            return Err(deny(
                "shell-c",
                format!("`{head}` fed a heredoc or here-string runs text, not a file"),
            ));
        }
        let script = words[1..].iter().any(|a| !a.starts_with('-'));
        if is_interpreter(head) && seg.piped && !script {
            return Err(deny(
                "shell-c",
                format!("`{head}` reading a pipe runs text, not a file"),
            ));
        }
    }
    if let Some(prefix) = policy.deny_prefixes.iter().find(|p| {
        let joined = words.join(" ");
        joined.starts_with(p.as_str()) || seg.raw.starts_with(p.as_str())
    }) {
        return Err(deny(
            "deny-prefix",
            format!("command matches the lane deny prefix `{prefix}`"),
        ));
    }
    check_command(&words, policy, bases)
}

fn check_redirect(
    target: &str,
    write: bool,
    policy: &Policy,
    bases: &[Option<PathBuf>],
) -> Result<(), Outcome> {
    if ["/dev/null", "/dev/stdout", "/dev/stderr"].contains(&target) {
        return Ok(());
    }
    if target.is_empty() || target.contains(['$', '*', '?', '[', '{', '`']) {
        return Err(deny(
            "redirect",
            format!("redirect target `{target}` needs expansion; name the file literally"),
        ));
    }
    let candidates: Vec<&Path> = if Path::new(target).is_absolute() || target.starts_with('~') {
        vec![Path::new("/")]
    } else {
        let known: Vec<&Path> = bases.iter().flatten().map(PathBuf::as_path).collect();
        if known.len() != bases.len() {
            return Err(deny(
                "redirect",
                format!("relative redirect `{target}` after a `cd` the guard cannot follow"),
            ));
        }
        known
    };
    for base in candidates {
        if write {
            write_target(base, target, policy).map_err(|o| {
                deny(
                    "redirect",
                    format!("redirect to `{target}` refused: {}", o.reason),
                )
            })?;
        } else {
            match resolve(base, target) {
                Some(p) if policy.read_allow.iter().any(|r| p.starts_with(r)) => {}
                _ => {
                    return Err(deny(
                        "redirect",
                        format!("input redirect from `{target}` is outside the read allowlist"),
                    ))
                }
            }
        }
    }
    Ok(())
}

fn is_assignment(w: &str) -> bool {
    infra::classify::cached(r"^[A-Za-z_][A-Za-z0-9_]*=").is_match(w)
}

fn denied_variable(name: &str) -> bool {
    ENV_DENIED.contains(&name) || ENV_DENIED_PREFIX.iter().any(|p| name.starts_with(p))
}

fn check_assignment(w: &str) -> Result<(), Outcome> {
    let name = w.split('=').next().unwrap_or("");
    if denied_variable(name) {
        return Err(deny(
            "env",
            format!("setting `{name}` changes what git or the shell loads; not allowed"),
        ));
    }
    Ok(())
}

fn basename(w: &str) -> String {
    match w.rsplit_once('/') {
        Some((_, b)) if !b.is_empty() => b.to_string(),
        _ => w.to_string(),
    }
}

/// Past flags; a flag in `with_arg` also takes the next word.
fn skip_flags(words: &[String], mut i: usize, with_arg: &[&str]) -> usize {
    while i < words.len() && words[i].starts_with('-') && words[i] != "-" {
        if words[i] == "--" {
            return i + 1;
        }
        if with_arg.contains(&words[i].as_str()) {
            i += 1;
        }
        i += 1;
    }
    i
}

const KEYWORDS: [&str; 13] = [
    "if", "then", "else", "elif", "do", "while", "until", "!", "{", "}", "function", "[[", "]]",
];

/// The command a segment really runs: wrapper heads (`env`, `command`,
/// `exec`, `builtin`, `time`, `timeout`, `nohup`, `nice`, `xargs`, `sudo`,
/// `cos lock run --`) and assignments removed, recursively, and the head
/// reduced to its basename so `/usr/bin/git` is `git`.
pub fn strip_wrappers(words: &[String]) -> Result<Vec<String>, Outcome> {
    let mut i = 0;
    while i < words.len() {
        let w = words[i].as_str();
        if is_assignment(w) {
            check_assignment(w)?;
            i += 1;
            continue;
        }
        if KEYWORDS.contains(&w) {
            i += 1;
            continue;
        }
        let head = basename(w);
        i = match head.as_str() {
            "env" => {
                let mut j = i + 1;
                while j < words.len() {
                    let a = words[j].as_str();
                    if a == "--" {
                        j += 1;
                        break;
                    }
                    if is_assignment(a) {
                        check_assignment(a)?;
                    } else if a.starts_with("--split-string")
                        || (a.starts_with('-') && !a.starts_with("--") && a.contains('S'))
                    {
                        return Err(deny("shell-c", "`env -S` runs a string as a command"));
                    } else if ["-u", "-C", "--unset", "--chdir", "-P"].contains(&a) {
                        j += 1;
                    } else if !a.starts_with('-') {
                        break;
                    }
                    j += 1;
                }
                j
            }
            "command" | "builtin" | "nohup" => skip_flags(words, i + 1, &[]),
            "exec" => skip_flags(words, i + 1, &["-a"]),
            "time" => skip_flags(words, i + 1, &["-o", "-f"]),
            "nice" => skip_flags(words, i + 1, &["-n"]),
            "sudo" | "doas" => skip_flags(
                words,
                i + 1,
                &["-u", "-g", "-C", "-p", "-U", "-D", "-T", "-r", "-t", "-h"],
            ),
            "timeout" | "gtimeout" => skip_flags(words, i + 1, &["-s", "-k"]) + 1,
            "xargs" => skip_flags(
                words,
                i + 1,
                &[
                    "-n", "-P", "-I", "-L", "-d", "-s", "-E", "-a", "-J", "-R", "-S",
                ],
            ),
            "cos" => {
                let lock_run = words.get(i + 1).map(String::as_str) == Some("lock")
                    && words.get(i + 2).map(String::as_str) == Some("run");
                let sep = words[i..].iter().position(|w| w == "--");
                match (lock_run, sep) {
                    (true, Some(p)) => i + p + 1,
                    _ => {
                        return Err(deny(
                            "cos",
                            "only `cos lock run [flags] -- <cmd>` is allowed in a pi lane",
                        ))
                    }
                }
            }
            _ => break,
        };
    }
    let mut out: Vec<String> = words[i.min(words.len())..].to_vec();
    if let Some(h) = out.first_mut() {
        *h = basename(h);
    }
    Ok(out)
}

fn subcommand(args: &[String]) -> Option<&str> {
    args.iter()
        .map(String::as_str)
        .find(|a| !a.starts_with('-') && !a.starts_with('+'))
}

fn check_command(
    words: &[String],
    policy: &Policy,
    bases: &mut Vec<Option<PathBuf>>,
) -> Result<(), Outcome> {
    let Some(head) = words.first().map(String::as_str) else {
        return Ok(());
    };
    let args = &words[1..];
    let safe_head = head == "["
        || infra::classify::cached(r"^[A-Za-z0-9._+~@:%-][A-Za-z0-9._+~@:%/-]*$").is_match(head);
    if !safe_head {
        return Err(deny(
            "command-name",
            format!("command name `{head}` needs expansion; name the command literally"),
        ));
    }
    if SHELLS.contains(&head) {
        return check_shell(args);
    }
    if is_interpreter(head) && inline_code(head, args) {
        return Err(deny(
            "shell-c",
            format!("`{head}` given inline code runs text, not a file"),
        ));
    }
    if EVALUATORS.contains(&head) {
        return Err(deny(
            "eval",
            format!("`{head}` runs text as shell code; run the command directly"),
        ));
    }
    if DENIED.contains(&head) {
        return Err(deny(
            "denied-command",
            format!("`{head}` reaches outside the lane; the orchestrator does that step"),
        ));
    }
    match head {
        "cd" | "pushd" => {
            let target = args.iter().find(|a| !a.starts_with('-'));
            let next = match target {
                Some(t) if !t.contains(['$', '*', '?', '`']) => {
                    let base = bases.last().cloned().flatten();
                    base.and_then(|b| resolve(&b, t))
                }
                _ => None,
            };
            bases.push(next);
        }
        "popd" => bases.push(None),
        "export" | "declare" | "typeset" | "readonly" | "local" => {
            for a in args {
                let name = a.split('=').next().unwrap_or("");
                if denied_variable(name) {
                    return Err(deny(
                        "env",
                        format!(
                            "setting `{name}` changes what git or the shell loads; not allowed"
                        ),
                    ));
                }
            }
        }
        "cargo"
            if matches!(
                subcommand(args),
                Some("publish" | "login" | "owner" | "yank")
            ) =>
        {
            return Err(deny(
                "denied-command",
                "cargo registry writes are not allowed in a pi lane",
            ));
        }
        "npm" | "pnpm" | "yarn" | "bun"
            if matches!(
                subcommand(args),
                Some("publish" | "login" | "adduser" | "add-user" | "unpublish" | "deprecate")
            ) =>
        {
            return Err(deny(
                "denied-command",
                "package registry writes are not allowed in a pi lane",
            ));
        }
        "git" => return check_git(args, policy, bases),
        "find" => {
            let mut k = 0;
            while k < args.len() {
                if ["-exec", "-execdir", "-ok", "-okdir"].contains(&args[k].as_str()) {
                    let end = args[k + 1..]
                        .iter()
                        .position(|a| a == ";" || a == "+")
                        .map_or(args.len(), |p| k + 1 + p);
                    let sub = strip_wrappers(&args[k + 1..end])?;
                    check_command(&sub, policy, bases)?;
                    k = end;
                }
                k += 1;
            }
        }
        _ => {}
    }
    Ok(())
}

fn is_interpreter(head: &str) -> bool {
    matches!(head, "node" | "perl" | "ruby" | "deno" | "bun")
        || infra::classify::cached(r"^python[0-9.]*$").is_match(head)
}

/// Inline code among the options before the script: `python -c`, `node
/// -e/-p/--eval/--print`, `perl -e/-E`, `ruby -e`, `bun -e/--eval`,
/// `deno eval`.
fn inline_code(head: &str, args: &[String]) -> bool {
    if head == "deno" {
        return args
            .iter()
            .find(|a| !a.starts_with('-'))
            .map(String::as_str)
            == Some("eval");
    }
    for a in args {
        let a = a.as_str();
        if a == "--" || !a.starts_with('-') {
            return false;
        }
        if a.starts_with("--") {
            if matches!(head, "node" | "bun")
                && ["--eval", "--print"]
                    .iter()
                    .any(|f| a == *f || a.starts_with(&format!("{f}=")))
            {
                return true;
            }
            continue;
        }
        // Short clusters: stop at the first letter that takes the rest as its
        // argument, so `-Ilib/test` is not read as `-e`.
        let (code, takes_arg): (&str, &str) = match head {
            "node" | "bun" => ("ep", "r"),
            "perl" => ("eE", "IMmxilC0dDF"),
            "ruby" => ("e", "IrEFCTxW0"),
            _ => ("c", "mWX"),
        };
        for c in a[1..].chars() {
            if code.contains(c) {
                return true;
            }
            if takes_arg.contains(c) {
                break;
            }
        }
        if head.starts_with("python") && a == "-m" {
            return false;
        }
    }
    false
}

/// A shell may run a script file; one fed a `-c` string or reading commands
/// from stdin (a pipe, heredoc or here-string) is denied.
fn check_shell(args: &[String]) -> Result<(), Outcome> {
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if a == "--" {
            i += 1;
            break;
        }
        if a.starts_with("--") {
            if a == "--rcfile" || a == "--init-file" {
                i += 1;
            }
        } else if a.starts_with('-') || a.starts_with('+') {
            let flags = &a[1..];
            if flags.contains(['c', 's', 'i']) {
                return Err(deny(
                    "shell-c",
                    "a shell given `-c`, `-s` or `-i` runs text, not a file",
                ));
            }
            if flags.contains('o') {
                i += 1;
            }
        } else {
            break;
        }
        i += 1;
    }
    if i >= args.len() {
        return Err(deny(
            "shell-stdin",
            "a shell with no script file reads commands from its input",
        ));
    }
    Ok(())
}

fn check_git(args: &[String], policy: &Policy, bases: &[Option<PathBuf>]) -> Result<(), Outcome> {
    let mut i = 0;
    while i < args.len() && args[i].starts_with('-') {
        if !GIT_GLOBAL_OK.contains(&args[i].as_str()) {
            return Err(deny(
                "git-global-option",
                format!(
                    "git option `{}` before the subcommand is not allowed",
                    args[i]
                ),
            ));
        }
        i += 1;
    }
    let Some(sub) = args.get(i).map(String::as_str) else {
        return Err(deny("git-subcommand", "git needs a subcommand"));
    };
    if !GIT_ALLOWED.contains(&sub) {
        return Err(deny(
            "git-subcommand",
            format!("`git {sub}` is not allowed in a pi lane; the orchestrator does that step"),
        ));
    }
    let rest = &args[i + 1..];
    for (k, a) in rest.iter().enumerate() {
        if a == "-c" || a == "--config" || a.starts_with("--config=") {
            return Err(deny(
                "git-config",
                "git config overrides are not allowed in a pi lane",
            ));
        }
        if sub == "grep" && (a.starts_with("-O") || a.starts_with("--open-files-in-pager")) {
            return Err(deny("git-pager", "`git grep -O` runs a command"));
        }
        let output = if let Some(v) = a
            .strip_prefix("--output=")
            .or_else(|| a.strip_prefix("--output-directory="))
        {
            Some(v.to_string())
        } else if a == "--output"
            || a == "--output-directory"
            || (sub == "format-patch" && a == "-o")
        {
            rest.get(k + 1).cloned()
        } else {
            None
        };
        if let Some(target) = output {
            check_redirect(&target, true, policy, bases)?;
        }
    }
    Ok(())
}

fn rfc3339_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (days, rem) = ((secs / 86_400) as i64, secs % 86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// Days since 1970-01-01 to a proleptic Gregorian date (Hinnant's algorithm).
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
#[path = "pi_lane_tests.rs"]
mod pi_lane_tests;
