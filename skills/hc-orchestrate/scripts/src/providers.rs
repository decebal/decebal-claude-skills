//! Provider readiness and the Build-check record (`checks.json`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

use crate::crypto;
use crate::ctx::Ctx;
use crate::proc;
use crate::store;

const CHECK_BUDGET: Duration = Duration::from_millis(1500);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Readiness {
    Ready,
    NotReady(String),
}

impl Readiness {
    pub fn is_ready(&self) -> bool {
        *self == Self::Ready
    }

    pub fn label(&self) -> String {
        match self {
            Self::Ready => "ready".into(),
            Self::NotReady(why) => format!("not_ready: {why}"),
        }
    }
}

/// Parses `pi auth check --json` stdout with its exit code.
pub fn parse_auth_check(code: Option<i32>, stdout: &str) -> Readiness {
    let status = serde_json::from_str::<Value>(stdout.trim())
        .ok()
        .and_then(|v| v["status"].as_str().map(String::from))
        .unwrap_or_default();
    match (code, status.as_str()) {
        (Some(0), "ready") => Readiness::Ready,
        (_, "") => Readiness::NotReady(format!("auth check exit {code:?}, no status")),
        (_, s) => Readiness::NotReady(s.into()),
    }
}

pub fn auth_ready(ctx: &Ctx, provider: &str, agent_dir: &Path) -> Readiness {
    let dir = agent_dir.display().to_string();
    let args = [
        "auth",
        "check",
        "--provider",
        provider,
        "--json",
        "--no-refresh",
        "--agent-dir",
        &dir,
    ];
    match proc::run(&ctx.bins.pi, &args, None, None, None, CHECK_BUDGET) {
        Ok(out) if out.timed_out => Readiness::NotReady("auth check timed out".into()),
        Ok(out) => parse_auth_check(out.code, &out.stdout),
        Err(e) => Readiness::NotReady(format!("pi: {e}")),
    }
}

/// `host:port` of a URL like `http://localhost:11434/v1`.
pub fn host_port(url: &str) -> Option<(String, u16)> {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let authority = rest.split('/').next()?;
    let (host, port) = authority.rsplit_once(':')?;
    Some((host.to_ascii_lowercase(), port.parse().ok()?))
}

pub fn ollama_base_ok(models_json: &Value) -> Result<(), String> {
    let url = models_json["providers"]["ollama"]["baseUrl"]
        .as_str()
        .ok_or("models.json has no providers.ollama.baseUrl")?;
    match host_port(url) {
        Some((h, 11434)) if h == "127.0.0.1" || h == "localhost" => Ok(()),
        _ => Err(format!(
            "ollama baseUrl `{url}` is not 127.0.0.1/localhost:11434"
        )),
    }
}

/// `ollama show <model>` output names a local model: it lists an
/// architecture and mentions no remote or cloud source.
pub fn ollama_show_is_local(code: Option<i32>, stdout: &str) -> Result<(), String> {
    if code != Some(0) {
        return Err("ollama show failed".into());
    }
    let lower = stdout.to_ascii_lowercase();
    if lower.contains("remote") || lower.contains("cloud") {
        return Err("ollama show reports a remote or cloud model".into());
    }
    if !lower.contains("architecture") {
        return Err("ollama show cannot tell whether the model is local".into());
    }
    Ok(())
}

pub fn ollama_ready(ctx: &Ctx, models_json: &Path, model: &str) -> Readiness {
    let check = || -> Result<(), String> {
        let v: Value = serde_json::from_slice(
            &std::fs::read(models_json).map_err(|e| format!("{}: {e}", models_json.display()))?,
        )
        .map_err(|e| format!("{}: {e}", models_json.display()))?;
        ollama_base_ok(&v)?;
        let mount = ctx.config.ollama_mount();
        if !mount.is_dir() {
            return Err(format!("{} is not mounted", mount.display()));
        }
        let out = proc::run(
            &ctx.bins.ollama,
            &["show", model],
            None,
            None,
            None,
            CHECK_BUDGET,
        )
        .map_err(|e| format!("ollama: {e}"))?;
        ollama_show_is_local(out.code, &out.stdout)
    };
    match check() {
        Ok(()) => Readiness::Ready,
        Err(e) => Readiness::NotReady(e),
    }
}

fn ancestor_package_json(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .skip(1)
        .map(|d| d.join("package.json"))
        .find(|p| p.is_file())
}

/// sha256 of the installed pi entry script, `srt`'s package.json and the
/// `claude-guard` binary. A pass recorded under another fingerprint does
/// not count.
pub fn fingerprint(ctx: &Ctx) -> Result<String, String> {
    let canon = |p: &Path| std::fs::canonicalize(p).map_err(|e| format!("{}: {e}", p.display()));
    let pi = canon(&ctx.bins.pi)?;
    let srt_pkg =
        ancestor_package_json(&canon(&ctx.bins.srt)?).ok_or("srt package.json not found")?;
    let guard = canon(&ctx.bins.claude_guard)?;
    let h = |p: &Path| crypto::sha256_file(p).map_err(|e| format!("{}: {e}", p.display()));
    Ok(crypto::sha256_hex(
        format!(
            "pi:{}\nsrt:{}\nclaude-guard:{}\n",
            h(&pi)?,
            h(&srt_pkg)?,
            h(&guard)?
        )
        .as_bytes(),
    ))
}

fn checks_path(ctx: &Ctx) -> PathBuf {
    ctx.state.join("checks.json")
}

pub fn checks(ctx: &Ctx) -> BTreeMap<String, BTreeMap<String, Value>> {
    std::fs::read(checks_path(ctx))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Required checks without a pass at the installed fingerprint.
pub fn missing_checks(ctx: &Ctx) -> Result<Vec<u32>, String> {
    let fp = fingerprint(ctx)?;
    let all = checks(ctx);
    let passed = all.get(&fp);
    Ok(ctx
        .config
        .required_checks()
        .into_iter()
        .filter(|n| passed.is_none_or(|m| !m.contains_key(&n.to_string())))
        .collect())
}

pub fn record_check(ctx: &Ctx, n: u32, evidence: &Path) -> Result<String, String> {
    if !evidence.is_file() {
        return Err(format!("evidence {} is not a file", evidence.display()));
    }
    let fp = fingerprint(ctx)?;
    let _guard = store::lock(ctx)?;
    let mut all = checks(ctx);
    all.entry(fp.clone()).or_default().insert(
        n.to_string(),
        json!({
            "evidence": evidence.display().to_string(),
            "evidence_sha256": crypto::sha256_file(evidence).map_err(|e| e.to_string())?,
            "ts": store::rfc3339(ctx.now()),
        }),
    );
    let data = serde_json::to_vec_pretty(&all).map_err(|e| e.to_string())?;
    store::write_private(&checks_path(ctx), &data).map_err(|e| e.to_string())?;
    Ok(fp)
}
