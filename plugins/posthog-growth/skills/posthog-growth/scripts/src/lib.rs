//! `posthog-growth-doctor`: checks that a repository reaches the right PostHog
//! account, that its posthog-js init follows the consent-gated contract, and
//! that the PostHog project keeps the settings baseline.
//!
//! No check ever prints a key. The API key is read from the environment
//! variable the account registry names, placed in one request header, and
//! never formatted into output or errors.

use serde_json::Value;
use std::fmt::Write as _;
use std::fs;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub const DEFAULT_REGISTRY: &str = include_str!("../../references/accounts.json");

const CLI_TIMEOUT: Duration = Duration::from_mins(1);
const HTTP_TIMEOUT: Duration = Duration::from_secs(15);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub name: String,
    pub region: String,
    pub mcp_url: String,
    pub api_host: String,
    pub key_env: String,
    pub project_id: Option<u64>,
    pub repos: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Registry {
    pub default: String,
    pub accounts: Vec<Account>,
}

impl Registry {
    pub fn parse(text: &str) -> Result<Self, String> {
        let root: Value = serde_json::from_str(text).map_err(|e| format!("registry: {e}"))?;
        let default = str_field(&root, "default")?;
        let list = root
            .get("accounts")
            .and_then(Value::as_array)
            .ok_or("registry: `accounts` must be an array")?;
        let mut accounts = Vec::new();
        for item in list {
            accounts.push(Account {
                name: str_field(item, "name")?,
                region: str_field(item, "region")?,
                mcp_url: str_field(item, "mcp_url")?,
                api_host: str_field(item, "api_host")?,
                key_env: str_field(item, "key_env")?,
                project_id: item.get("project_id").and_then(Value::as_u64),
                repos: match item.get("repos").and_then(Value::as_array) {
                    Some(r) => r
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_lowercase)
                        .collect(),
                    None => Vec::new(),
                },
            });
        }
        let registry = Self { default, accounts };
        registry.by_name(&registry.default)?;
        Ok(registry)
    }

    pub fn by_name(&self, name: &str) -> Result<&Account, String> {
        self.accounts
            .iter()
            .find(|a| a.name == name)
            .ok_or_else(|| format!("registry has no account named `{name}`"))
    }

    /// The account a repo uses: an explicit name, else the account listing the
    /// repo's `origin` as `owner/name`, else the default.
    pub fn resolve(
        &self,
        explicit: Option<&str>,
        origin: Option<&str>,
    ) -> Result<&Account, String> {
        if let Some(name) = explicit {
            return self.by_name(name);
        }
        if let Some(slug) = origin.and_then(repo_slug) {
            if let Some(account) = self.accounts.iter().find(|a| a.repos.contains(&slug)) {
                return Ok(account);
            }
        }
        self.by_name(&self.default)
    }
}

fn str_field(value: &Value, key: &str) -> Result<String, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| format!("registry: missing string `{key}`"))
}

/// `owner/name`, lowercased, from an SSH or HTTPS git remote URL.
pub fn repo_slug(remote: &str) -> Option<String> {
    let trimmed = remote.trim().trim_end_matches('/');
    let trimmed = trimmed.strip_suffix(".git").unwrap_or(trimmed);
    let path = match trimmed.split_once("://") {
        Some((_, rest)) => rest.split_once('/')?.1,
        None => trimmed.split_once(':')?.1,
    };
    let mut parts = path.rsplit('/');
    let name = parts.next()?;
    let owner = parts.next()?;
    if owner.is_empty() || name.is_empty() {
        return None;
    }
    Some(format!("{owner}/{name}").to_lowercase())
}

/// The `origin` URL from the repo's git config, read from disk. A worktree's
/// `.git` file points at its gitdir, whose `commondir` holds the shared config.
pub fn origin_url(repo: &Path) -> Option<String> {
    let dot_git = repo.join(".git");
    let git_dir = if dot_git.is_file() {
        let text = fs::read_to_string(&dot_git).ok()?;
        let dir = PathBuf::from(text.trim().strip_prefix("gitdir:")?.trim());
        let dir = if dir.is_absolute() {
            dir
        } else {
            repo.join(dir)
        };
        match fs::read_to_string(dir.join("commondir")) {
            Ok(common) => {
                let common = PathBuf::from(common.trim());
                if common.is_absolute() {
                    common
                } else {
                    dir.join(common)
                }
            }
            Err(_) => dir,
        }
    } else {
        dot_git
    };
    parse_origin(&fs::read_to_string(git_dir.join("config")).ok()?)
}

pub fn parse_origin(config: &str) -> Option<String> {
    let mut in_origin = false;
    for line in config.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_origin = line == "[remote \"origin\"]";
        } else if in_origin {
            if let Some((key, value)) = line.split_once('=') {
                if key.trim() == "url" {
                    return Some(value.trim().to_string());
                }
            }
        }
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Pass,
    Fail,
    Warn,
    Skip,
}

impl Status {
    fn label(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Fail => "FAIL",
            Self::Warn => "WARN",
            Self::Skip => "SKIP",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Check {
    pub id: String,
    pub status: Status,
    pub detail: String,
}

fn check(id: &str, status: Status, detail: impl Into<String>) -> Check {
    Check {
        id: id.to_string(),
        status,
        detail: detail.into(),
    }
}

// ---------------------------------------------------------------- routing

/// What a CLI's `mcp get posthog` output says, reduced to the fields the
/// doctor compares. Header values are never kept: only the name of the
/// variable a `${NAME}` reference points at, or the fact that a literal is there.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct McpView {
    pub url: Option<String>,
    pub key_env: Option<String>,
    pub literal_secret: bool,
}

pub fn parse_mcp_get(output: &str) -> McpView {
    let mut view = McpView::default();
    for line in output.lines() {
        let line = line.trim();
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim().to_lowercase();
        let value = value.trim();
        match key.as_str() {
            "url" if view.url.is_none() => view.url = Some(value.to_string()),
            "bearer_token_env_var" => view.key_env = Some(value.to_string()),
            "bearer_token" => view.literal_secret = true,
            "authorization" => match bearer_reference(value) {
                Some(name) => view.key_env = Some(name),
                None => view.literal_secret = true,
            },
            // A stdio proxy (`mcp-remote <url> --header Authorization:Bearer ...`).
            "args" => {
                if view.url.is_none() {
                    view.url = value
                        .split_whitespace()
                        .find(|t| t.starts_with("https://") || t.starts_with("http://"))
                        .map(str::to_string);
                }
                let lower = value.to_lowercase();
                if let Some(at) = lower.find("authorization:") {
                    let rest = value[at + "authorization:".len()..].trim_start();
                    let rest = rest.strip_prefix("Bearer").unwrap_or(rest).trim_start();
                    let token = rest.split_whitespace().next().unwrap_or("");
                    match bearer_reference(token) {
                        Some(name) => view.key_env = Some(name),
                        None => view.literal_secret = true,
                    }
                }
            }
            _ => {}
        }
    }
    view
}

fn bearer_reference(value: &str) -> Option<String> {
    let token = value.strip_prefix("Bearer").unwrap_or(value).trim();
    let inner = token.strip_prefix("${")?.strip_suffix('}')?;
    let name = inner.split_once(":-").map_or(inner, |(n, _)| n);
    let valid = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    valid.then(|| name.to_string())
}

fn normalize_url(url: &str) -> String {
    url.trim().trim_end_matches('/').to_lowercase()
}

pub fn judge_routing(cli: &str, view: &McpView, account: &Account) -> Vec<Check> {
    let id = format!("routing.{cli}");
    let mut checks = Vec::new();
    match &view.url {
        None => checks.push(check(
            &id,
            Status::Fail,
            format!(
                "{cli} resolves no `posthog` MCP server here; expected {}",
                account.mcp_url
            ),
        )),
        Some(url) if normalize_url(url) == normalize_url(&account.mcp_url) => checks.push(check(
            &id,
            Status::Pass,
            format!("{cli} `posthog` -> {url} (account {})", account.name),
        )),
        Some(url) => checks.push(check(
            &id,
            Status::Fail,
            format!(
                "{cli} `posthog` -> {url}, account {} expects {}",
                account.name, account.mcp_url
            ),
        )),
    }
    if view.literal_secret {
        checks.push(check(
            &format!("{id}.secret"),
            Status::Fail,
            format!(
                "{cli} config holds a literal token; reference ${{{}}} instead",
                account.key_env
            ),
        ));
    } else if let Some(env) = &view.key_env {
        let status = if *env == account.key_env {
            Status::Pass
        } else {
            Status::Fail
        };
        checks.push(check(
            &format!("{id}.key_env"),
            status,
            format!(
                "{cli} reads the key from {env}; account expects {}",
                account.key_env
            ),
        ));
    }
    checks
}

/// Runs a program under a deadline and returns its stdout and exit code. The
/// caller owns the child, polls it, and kills then reaps it on timeout, so no
/// process outlives the doctor. `stdin` is written by a helper thread and the
/// pipe closed, so a secret passed this way never appears in the argument list.
pub fn run_with_deadline(
    program: &Path,
    args: &[&str],
    cwd: &Path,
    timeout: Duration,
    stdin: Option<String>,
) -> Result<(String, Option<i32>), String> {
    let mut child = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{}: {e}", program.display()))?;
    if let (Some(input), Some(mut pipe)) = (stdin, child.stdin.take()) {
        thread::spawn(move || {
            let _ = pipe.write_all(input.as_bytes());
        });
    }
    let mut stdout = child.stdout.take().ok_or("no stdout")?;
    let reader = thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let deadline = Instant::now() + timeout;
    let code = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.code(),
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "{} timed out after {}s",
                    program.display(),
                    timeout.as_secs()
                ));
            }
            Ok(None) => thread::sleep(Duration::from_millis(50)),
            Err(e) => return Err(e.to_string()),
        }
    };
    let text = reader
        .join()
        .map_err(|_| "stdout reader panicked".to_string())?;
    Ok((text, code))
}

pub fn routing_checks(
    repo: &Path,
    account: &Account,
    claude_bin: &Path,
    codex_bin: &Path,
) -> Vec<Check> {
    let mut checks = Vec::new();
    for (cli, bin) in [("claude", claude_bin), ("codex", codex_bin)] {
        match run_with_deadline(bin, &["mcp", "get", "posthog"], repo, CLI_TIMEOUT, None) {
            Ok((out, _)) => checks.extend(judge_routing(cli, &parse_mcp_get(&out), account)),
            Err(e) => checks.push(check(&format!("routing.{cli}"), Status::Skip, e)),
        }
    }
    let present = std::env::var_os(&account.key_env).is_some_and(|v| !v.is_empty());
    checks.push(check(
        "routing.key_present",
        if present { Status::Pass } else { Status::Warn },
        format!(
            "{} is {} in this environment",
            account.key_env,
            if present { "set" } else { "unset" }
        ),
    ));
    checks
}

// ----------------------------------------------------------------- client

/// Options the consent-gated `posthog.init` call must carry, as they appear
/// with whitespace removed and single quotes read as double.
pub const REQUIRED_INIT: &[(&str, &str)] = &[
    (
        "autocapture:false",
        "no DOM autocapture; events are explicit",
    ),
    (
        "cookieless_mode:\"on_reject\"",
        "cookieless until consent, persistent after",
    ),
    (
        "opt_out_capturing_by_default:true",
        "pending visitors start opted out",
    ),
    (
        "person_profiles:\"identified_only\"",
        "no anonymous person profiles",
    ),
    (
        "advanced_disable_feature_flags:true",
        "/flags off until consent and verdict",
    ),
    (
        "advanced_disable_feature_flags_on_first_load:true",
        "no /flags on page load",
    ),
    (
        "disable_session_recording:true",
        "replay starts only by code, with consent",
    ),
    (
        "disable_surveys_automatic_display:true",
        "surveys rendered by the app, choice-only",
    ),
    (
        "mask_personal_data_properties:true",
        "posthog-js masks known personal fields",
    ),
    (
        "disable_conversations:true",
        "conversations send the distinct id outside before_send",
    ),
    (
        "remote_config_refresh_interval_ms:0",
        "background flag refresh would outlive a verdict",
    ),
    (
        "captureConsoleLogs:false",
        "console logs send the distinct id outside before_send",
    ),
    ("before_send:", "URL scrub and workspace verdict run here"),
];

pub const FORBIDDEN_INIT: &[(&str, &str)] = &[
    (
        "disable_surveys:true",
        "kills getActiveMatchingSurveys; use disable_surveys_automatic_display",
    ),
    (
        "cookieless_mode:\"always\"",
        "no persistence even after consent",
    ),
    ("autocapture:true", "captures DOM text and attributes"),
    (
        "enable_recording_console_log:true",
        "replay records console output",
    ),
];

/// Repo-wide: the replay config may live in a constant spread into init.
pub const REQUIRED_ANYWHERE: &[(&str, &str)] =
    &[("maskAllInputs:true", "replay masks every input")];

const SOURCE_EXTENSIONS: &[&str] = &["ts", "tsx", "js", "jsx", "mjs", "cjs", "svelte", "vue"];
const SKIP_DIRS: &[&str] = &[
    "node_modules",
    ".git",
    ".next",
    "dist",
    "build",
    "target",
    "out",
    "coverage",
    ".turbo",
    ".svelte-kit",
    "vendor",
    "__tests__",
    "tests",
    "e2e",
];

pub fn normalize_source(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| if c == '\'' { '"' } else { c })
        .collect()
}

fn source_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if !SKIP_DIRS.contains(&name.as_ref()) {
                source_files(&path, out);
            }
        } else if kind.is_file()
            && path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| SOURCE_EXTENSIONS.contains(&e))
            && !name.contains(".test.")
            && !name.contains(".spec.")
        {
            out.push(path);
        }
    }
}

pub fn client_checks(repo: &Path) -> Vec<Check> {
    let mut files = Vec::new();
    source_files(repo, &mut files);
    files.sort();
    let mut init_files = Vec::new();
    let mut everything = String::new();
    for file in &files {
        let Ok(text) = fs::read_to_string(file) else {
            continue;
        };
        let normalized = normalize_source(&text);
        if normalized.contains("posthog.init(") {
            init_files.push((file.clone(), normalized.clone()));
        }
        everything.push_str(&normalized);
    }
    if init_files.is_empty() {
        return vec![check(
            "client.init",
            Status::Fail,
            "no posthog.init( call found outside tests; a browser bet needs the consent-gated client (skip with --only for server-only repos)",
        )];
    }
    let mut checks = Vec::new();
    for (file, text) in &init_files {
        let shown = file
            .strip_prefix(repo)
            .unwrap_or(file)
            .display()
            .to_string();
        let missing: Vec<&str> = REQUIRED_INIT
            .iter()
            .filter(|(needle, _)| !text.contains(needle))
            .map(|(needle, _)| *needle)
            .collect();
        if missing.is_empty() {
            checks.push(check(
                "client.init",
                Status::Pass,
                format!("{shown}: every required option present"),
            ));
        } else {
            for needle in missing {
                let why = REQUIRED_INIT
                    .iter()
                    .find(|(n, _)| *n == needle)
                    .map_or("", |(_, w)| w);
                checks.push(check(
                    "client.init",
                    Status::Fail,
                    format!("{shown}: missing `{needle}` ({why})"),
                ));
            }
        }
        for (needle, why) in FORBIDDEN_INIT {
            if text.contains(needle) {
                checks.push(check(
                    "client.forbidden",
                    Status::Fail,
                    format!("{shown}: `{needle}` ({why})"),
                ));
            }
        }
    }
    for (needle, why) in REQUIRED_ANYWHERE {
        let status = if everything.contains(needle) {
            Status::Pass
        } else {
            Status::Fail
        };
        checks.push(check(
            "client.replay",
            status,
            format!("`{needle}` ({why})"),
        ));
    }
    checks
}

// --------------------------------------------------------------- settings

#[derive(Debug, Clone, Copy)]
pub enum Expect {
    True,
    False,
    /// `null`, `false` or absent-as-null: the product stays off.
    Off,
}

/// The project settings baseline, as fields of PostHog's project (team) API.
pub const SETTINGS_BASELINE: &[(&str, Expect, &str)] = &[
    (
        "session_recording_opt_in",
        Expect::True,
        "replay allowed; the client decides which sessions record",
    ),
    (
        "capture_console_log_opt_in",
        Expect::False,
        "console logs leave the browser outside before_send",
    ),
    (
        "capture_performance_opt_in",
        Expect::False,
        "network timing in recordings carries URLs",
    ),
    (
        "autocapture_web_vitals_opt_in",
        Expect::True,
        "web vitals are the cookieless-safe page signal",
    ),
    (
        "conversations_enabled",
        Expect::Off,
        "conversations send the distinct id outside before_send",
    ),
    (
        "logs_settings",
        Expect::Off,
        "the logs product captures console output remotely",
    ),
];

pub fn judge_settings(project: &Value) -> Vec<Check> {
    let mut checks = Vec::new();
    for (field, expect, why) in SETTINGS_BASELINE {
        let id = format!("settings.{field}");
        let value = project.get(*field);
        let (status, shown) = match (expect, value) {
            (Expect::Off, None | Some(Value::Null | Value::Bool(false))) => {
                (Status::Pass, "off".to_string())
            }
            (Expect::Off, Some(Value::Object(map))) if map.is_empty() => {
                (Status::Pass, "off".to_string())
            }
            (Expect::Off, Some(Value::Object(map))) => (
                Status::Warn,
                format!(
                    "set (keys: {}); confirm console capture is off",
                    map.keys().cloned().collect::<Vec<_>>().join(", ")
                ),
            ),
            (Expect::Off, Some(_)) => (Status::Fail, "on".to_string()),
            (_, None) => (Status::Fail, "absent from the project response".to_string()),
            (Expect::True, Some(Value::Bool(true))) | (Expect::False, Some(Value::Bool(false))) => {
                (
                    Status::Pass,
                    match value {
                        Some(v) => v.to_string(),
                        None => String::new(),
                    },
                )
            }
            (_, Some(v)) => (Status::Fail, format!("{v}")),
        };
        let wanted = match expect {
            Expect::True => "true",
            Expect::False => "false",
            Expect::Off => "off",
        };
        checks.push(check(
            &id,
            status,
            format!("{shown} (want {wanted}: {why})"),
        ));
    }
    checks
}

/// Reads the project through `curl`, with the URL and the Authorization
/// header passed as a curl config on stdin (`-K -`), so the key is never in
/// any process's argument list. Errors carry the URL and status, never the key.
pub fn fetch_project(api_host: &str, project_id: u64, key: &str) -> Result<Value, String> {
    fetch_project_within(api_host, project_id, key, HTTP_TIMEOUT)
}

/// [`fetch_project`] with its time budget: curl stops at `budget` on its own,
/// and the doctor kills and reaps it two seconds later if it has not.
pub fn fetch_project_within(
    api_host: &str,
    project_id: u64,
    key: &str,
    budget: Duration,
) -> Result<Value, String> {
    let url = format!(
        "{}/api/projects/{project_id}/",
        api_host.trim_end_matches('/')
    );
    let config = format!(
        "url = \"{}\"\nheader = \"Authorization: Bearer {}\"\n",
        curl_quote(&url),
        curl_quote(key)
    );
    let max_time = budget.as_secs().max(1).to_string();
    let connect_time = CONNECT_TIMEOUT.min(budget).as_secs().max(1).to_string();
    let (out, code) = run_with_deadline(
        Path::new("curl"),
        &[
            "--silent",
            "--show-error",
            "--connect-timeout",
            &connect_time,
            "--max-time",
            &max_time,
            "--write-out",
            "\n%{http_code}",
            "-K",
            "-",
        ],
        Path::new("."),
        budget + Duration::from_secs(2),
        Some(config),
    )?;
    let (body, status) = out.rsplit_once('\n').unwrap_or(("", out.as_str()));
    let status = status.trim();
    if code != Some(0) || status == "000" {
        return Err(format!(
            "GET {url}: request failed (curl exit {})",
            code.map_or_else(|| "signal".to_string(), |c| c.to_string())
        ));
    }
    if status != "200" {
        return Err(format!("GET {url}: HTTP {status}"));
    }
    serde_json::from_str(body).map_err(|e| format!("GET {url}: not JSON: {e}"))
}

fn curl_quote(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn settings_checks(
    account: &Account,
    project_id: Option<u64>,
    api_host: Option<&str>,
) -> Vec<Check> {
    let Some(project_id) = project_id.or(account.project_id) else {
        return vec![check(
            "settings",
            Status::Skip,
            format!(
                "setup required: account {} has no project id; pass --project-id",
                account.name
            ),
        )];
    };
    let key = match std::env::var(&account.key_env) {
        Ok(k) if !k.is_empty() => k,
        _ => {
            return vec![check(
                "settings",
                Status::Skip,
                format!(
                    "setup required: {} is unset; project settings not read",
                    account.key_env
                ),
            )]
        }
    };
    match fetch_project(api_host.unwrap_or(&account.api_host), project_id, &key) {
        Ok(project) => judge_settings(&project),
        Err(e) => vec![check("settings", Status::Fail, e)],
    }
}

// -------------------------------------------------------------------- cli

pub struct Outcome {
    pub output: String,
    pub exit_code: u8,
}

const USAGE: &str = "usage: posthog-growth-doctor [check] [--repo PATH] [--account NAME] \
[--project-id N] [--only routing,client,settings] [--registry FILE] [--api-host URL] \
[--claude-bin PATH] [--codex-bin PATH] [--json]\n       posthog-growth-doctor accounts [--registry FILE]";

struct Options {
    command: String,
    repo: PathBuf,
    account: Option<String>,
    project_id: Option<u64>,
    only: Vec<String>,
    registry: Option<PathBuf>,
    api_host: Option<String>,
    claude_bin: PathBuf,
    codex_bin: PathBuf,
    json: bool,
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Options, String> {
    let mut options = Options {
        command: "check".to_string(),
        repo: PathBuf::from("."),
        account: None,
        project_id: None,
        only: vec!["routing".into(), "client".into(), "settings".into()],
        registry: None,
        api_host: None,
        claude_bin: PathBuf::from("claude"),
        codex_bin: PathBuf::from("codex"),
        json: false,
    };
    let mut args = args.into_iter();
    let mut first = true;
    while let Some(arg) = args.next() {
        let mut value = |name: &str| {
            args.next()
                .ok_or_else(|| format!("{name} needs a value\n{USAGE}"))
        };
        match arg.as_str() {
            "check" | "accounts" if first => options.command = arg,
            "--repo" => options.repo = PathBuf::from(value("--repo")?),
            "--account" => options.account = Some(value("--account")?),
            "--project-id" => {
                options.project_id = Some(
                    value("--project-id")?
                        .parse()
                        .map_err(|_| "--project-id must be a number")?,
                );
            }
            "--only" => {
                options.only = value("--only")?
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .collect();
            }
            "--registry" => options.registry = Some(PathBuf::from(value("--registry")?)),
            "--api-host" => options.api_host = Some(value("--api-host")?),
            "--claude-bin" => options.claude_bin = PathBuf::from(value("--claude-bin")?),
            "--codex-bin" => options.codex_bin = PathBuf::from(value("--codex-bin")?),
            "--json" => options.json = true,
            "-h" | "--help" => return Err(USAGE.to_string()),
            other => return Err(format!("unknown argument `{other}`\n{USAGE}")),
        }
        first = false;
    }
    for name in &options.only {
        if !["routing", "client", "settings"].contains(&name.as_str()) {
            return Err(format!("--only: unknown check `{name}`"));
        }
    }
    Ok(options)
}

pub fn run_cli(args: impl IntoIterator<Item = String>) -> Result<Outcome, String> {
    let options = parse_args(args)?;
    let registry_text = match &options.registry {
        Some(path) => fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?,
        None => DEFAULT_REGISTRY.to_string(),
    };
    let registry = Registry::parse(&registry_text)?;

    if options.command == "accounts" {
        let mut out = String::new();
        for a in &registry.accounts {
            let default = if a.name == registry.default {
                " (default)"
            } else {
                ""
            };
            let project = a
                .project_id
                .map_or_else(|| "unset".to_string(), |p| p.to_string());
            let _ = writeln!(
                out,
                "{}{default}: region {} mcp {} key ${} project {project} repos [{}]",
                a.name,
                a.region,
                a.mcp_url,
                a.key_env,
                a.repos.join(", ")
            );
        }
        return Ok(Outcome {
            output: out.trim_end().to_string(),
            exit_code: 0,
        });
    }

    let origin = origin_url(&options.repo);
    let account = registry.resolve(options.account.as_deref(), origin.as_deref())?;
    let mut checks = vec![check(
        "account",
        Status::Pass,
        format!(
            "{} ({}, {}) for origin {}",
            account.name,
            account.region,
            account.mcp_url,
            origin.as_deref().map_or_else(
                || "unknown".to_string(),
                |o| repo_slug(o).unwrap_or_else(|| o.to_string())
            )
        ),
    )];
    let wants = |name: &str| options.only.iter().any(|o| o == name);
    if wants("routing") {
        checks.extend(routing_checks(
            &options.repo,
            account,
            &options.claude_bin,
            &options.codex_bin,
        ));
    }
    if wants("client") {
        checks.extend(client_checks(&options.repo));
    }
    if wants("settings") {
        checks.extend(settings_checks(
            account,
            options.project_id,
            options.api_host.as_deref(),
        ));
    }

    let failed = checks.iter().any(|c| c.status == Status::Fail);
    let output = if options.json {
        let list: Vec<Value> = checks
            .iter()
            .map(
                |c| serde_json::json!({"id": c.id, "status": c.status.label(), "detail": c.detail}),
            )
            .collect();
        serde_json::to_string_pretty(&serde_json::json!({
            "account": account.name,
            "ok": !failed,
            "checks": list,
        }))
        .map_err(|e| e.to_string())?
    } else {
        checks
            .iter()
            .map(|c| format!("{} {}: {}", c.status.label(), c.id, c.detail))
            .collect::<Vec<_>>()
            .join("\n")
    };
    Ok(Outcome {
        output,
        exit_code: if failed { 2 } else { 0 },
    })
}
