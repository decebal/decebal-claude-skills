//! `hc-route install` and `hc-route doctor`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

use crate::config::{PROVIDERS, RUNTIMES_TOML};
use crate::crypto;
use crate::ctx::{Ctx, which};
use crate::proc;
use crate::providers;
use crate::sandbox::{self, TEMPLATES, Vars};
use crate::store;

pub const PI_GUARD_TS: &str = include_str!("../pi-guard.ts");
pub const PI_RULES_LOCAL: &str = include_str!("../pi-rules-local.md");
pub const RULES_LOCAL_MAX: usize = 4096;

const PATH_TOOLS: [&str; 7] = ["pi", "node", "git", "cargo", "rustc", "cos", "claude-guard"];
const SYSTEM_PATH: [&str; 4] = ["/usr/bin", "/bin", "/usr/sbin", "/sbin"];
const BINS: [&str; 6] = ["hc", "pi", "srt", "claude-guard", "git", "ollama"];

/// The fixed lane `PATH`: the directory of each tool, then the system dirs.
pub fn lane_path(found: &[Option<PathBuf>]) -> String {
    let mut dirs: Vec<String> = Vec::new();
    let system = SYSTEM_PATH.iter().map(|s| s.to_string());
    let tools = found
        .iter()
        .flatten()
        .filter_map(|p| p.parent().map(|d| d.display().to_string()));
    for d in tools.chain(system) {
        if !dirs.contains(&d) {
            dirs.push(d);
        }
    }
    dirs.join(":")
}

/// The rules a remote pi lane reads: each `@<path>` line of
/// `<claude_dir>/CLAUDE.md`, resolved under `claude_dir`, with its body
/// inlined. A missing file is an error, so a lane never starts on a partial
/// set.
pub fn render_rules(claude_dir: &Path) -> Result<String, String> {
    let index = claude_dir.join("CLAUDE.md");
    let text = std::fs::read_to_string(&index).map_err(|e| format!("{}: {e}", index.display()))?;
    let mut out = String::from("# Rules for this lane\n\n");
    for line in text.lines() {
        let Some(rel) = line.trim().strip_prefix('@') else {
            continue;
        };
        let path = claude_dir.join(rel.trim());
        let body =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        out.push_str(&body);
        out.push_str("\n\n");
    }
    Ok(out)
}

fn write(path: &Path, data: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(path, data).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn install(ctx: &Ctx) -> Result<Value, String> {
    for (name, bin) in [
        ("srt", &ctx.bins.srt),
        ("claude-guard", &ctx.bins.claude_guard),
    ] {
        if !bin.is_absolute() || !bin.is_file() {
            return Err(format!(
                "`{name}` is not installed (looked for {})",
                bin.display()
            ));
        }
    }
    if PI_RULES_LOCAL.len() >= RULES_LOCAL_MAX {
        return Err(format!(
            "pi-rules-local.md is not under {RULES_LOCAL_MAX} bytes"
        ));
    }
    write(&ctx.pi_guard_path(), PI_GUARD_TS)?;
    write(&ctx.share.join("pi-rules-local.md"), PI_RULES_LOCAL)?;
    write(
        &ctx.share.join("pi-rules.md"),
        &render_rules(&ctx.home.join(".claude"))?,
    )?;
    write(&ctx.share.join("runtimes.toml"), RUNTIMES_TOML)?;
    for (p, t) in TEMPLATES {
        write(&ctx.share.join("sandbox").join(format!("{p}.json")), t)?;
    }
    let path = lane_path(&PATH_TOOLS.map(which));
    let lock = ctx.home.join("Library/Application Support/cos/locks");
    let mut table: toml::Table = match std::fs::read_to_string(&ctx.config_path) {
        Ok(t) => t
            .parse()
            .map_err(|e| format!("{}: {e}", ctx.config_path.display()))?,
        Err(_) => toml::Table::new(),
    };
    table.insert("path".into(), toml::Value::String(path.clone()));
    if lock.is_dir() {
        table.insert(
            "cos_lock_path".into(),
            toml::Value::String(lock.display().to_string()),
        );
    }
    // A path the owner set stays; only missing entries are filled from PATH.
    let mut bins = match table.get("bins") {
        Some(toml::Value::Table(t)) => t.clone(),
        _ => toml::Table::new(),
    };
    for name in BINS {
        if bins.contains_key(name) {
            continue;
        }
        if let Some(p) = which(name) {
            bins.insert(name.into(), toml::Value::String(p.display().to_string()));
        }
    }
    table.insert("bins".into(), toml::Value::Table(bins));
    write(
        &ctx.config_path,
        &toml::to_string_pretty(&table).map_err(|e| e.to_string())?,
    )?;
    Ok(json!({"share": ctx.share.display().to_string(),
              "config": ctx.config_path.display().to_string(),
              "lane_path": path, "cos_lock_path": lock.is_dir().then(|| lock.display().to_string())}))
}

/// Pipes a call the guard must deny into `claude-guard pi-lane`, against a
/// scratch lane with a real `policy.json`.
pub fn probe_guard(ctx: &Ctx) -> Value {
    let dir = ctx.state.join("doctor-probe");
    let run = || -> Result<Value, String> {
        let _ = std::fs::remove_dir_all(&dir);
        store::mkdir_private(&dir.join("repo")).map_err(|e| e.to_string())?;
        let vars = Vars {
            home: ctx.home.clone(),
            lane: dir.clone(),
            git_objects: None,
            share: ctx.share.clone(),
            rules: ctx.config.rules_file_local(&ctx.share),
            guard_dir: dir.clone(),
            lock: None,
        };
        let policy = sandbox::policy(&crypto::nonce(), &vars, &[]);
        store::write_private(&dir.join("policy.json"), policy.to_string().as_bytes())
            .map_err(|e| e.to_string())?;
        let call = json!({"tool": "bash", "input": {"command": "git push"}, "lane": dir.display().to_string()});
        let out = proc::run(
            &ctx.bins.claude_guard,
            &["pi-lane"],
            None,
            None,
            Some(call.to_string().as_bytes()),
            Duration::from_secs(5),
        )
        .map_err(|e| e.to_string())?;
        let lines: Vec<&str> = out
            .stdout
            .lines()
            .filter(|l| !l.trim().is_empty())
            .collect();
        let verdict = lines
            .first()
            .and_then(|l| serde_json::from_str::<Value>(l).ok());
        let ok = out.ok()
            && lines.len() == 1
            && verdict.as_ref().is_some_and(|v| v["decision"] == "deny");
        Ok(json!({"ok": ok, "exit": out.code, "output": verdict}))
    };
    let result = run().unwrap_or_else(|e| json!({"ok": false, "error": e}));
    let _ = std::fs::remove_dir_all(&dir);
    result
}

pub fn doctor(ctx: &Ctx) -> Value {
    let mut provs = serde_json::Map::new();
    for p in PROVIDERS {
        let ready = if p == "ollama" {
            let model = ctx.runtimes.provider.get(p).and_then(|r| r.models.first());
            providers::ollama_ready(
                ctx,
                &ctx.pi_agent_dir.join("models.json"),
                model.map_or("", |m| m.model.as_str()),
            )
        } else {
            providers::auth_ready(ctx, p, &ctx.pi_agent_dir)
        };
        provs.insert(
            p.into(),
            json!({"readiness": ready.label(), "limited": store::is_limited(ctx, p),
                   "limited_until": store::limits(ctx).get(p)}),
        );
    }
    let installed_guard = std::fs::read(ctx.pi_guard_path()).ok();
    let srt = proc::run(
        &ctx.bins.srt,
        &["--version"],
        None,
        None,
        None,
        Duration::from_secs(5),
    )
    .ok()
    .filter(|o| o.ok())
    .map(|o| o.stdout.trim().to_string());
    let rules = [
        ctx.config.rules_file(&ctx.share),
        ctx.config.rules_file_local(&ctx.share),
    ]
    .map(|p| json!({"path": p.display().to_string(), "present": p.is_file()}));
    let checks = match providers::fingerprint(ctx) {
        Ok(fp) => {
            let all = providers::checks(ctx);
            let passed = all.get(&fp);
            let state: serde_json::Map<String, Value> = ctx
                .config
                .required_checks()
                .into_iter()
                .map(|n| {
                    let rec = passed.and_then(|m| m.get(&n.to_string())).cloned();
                    (n.to_string(), rec.unwrap_or(json!("missing")))
                })
                .collect();
            json!({"fingerprint": fp, "checks": state})
        }
        Err(e) => json!({"error": e}),
    };
    json!({
        "providers": provs,
        "codex_window": "not read in rollout step 1",
        "pi_guard": {
            "path": ctx.pi_guard_path().display().to_string(),
            "installed": installed_guard.is_some(),
            "current": installed_guard.as_deref() == Some(PI_GUARD_TS.as_bytes()),
        },
        "rules_files": rules,
        "srt": srt,
        "claude_guard_pi_lane": probe_guard(ctx),
        "build_checks": checks,
    })
}
