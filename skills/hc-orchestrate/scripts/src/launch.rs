//! `hc-route launch`: starts the decided runtime. A pi lane gets its clone,
//! sandbox and guard, and is killed unless pi-guard reports in with this
//! start's nonce within `guard_wait`.

use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::argv::{self, PiLane};
use crate::crypto;
use crate::ctx::Ctx;
use crate::lane;
use crate::policy::Runtime;
use crate::proc;
use crate::providers;
use crate::spool::{self, Body};
use crate::store;

pub const EXIT_NONE: i32 = 3;
pub const EXIT_GUARD: i32 = 4;
pub const EXIT_REFUSED: i32 = 5;

const HC_BUDGET: Duration = Duration::from_secs(60);

pub struct Done {
    pub exit: i32,
    pub out: Value,
}

fn log(
    ctx: &Ctx,
    body: &Body,
    launched: &str,
    status: &str,
    extra: Value,
) -> Result<Value, String> {
    let mut rec = json!({
        "schema": 1, "type": "launch", "decision_id": body.decision_id,
        "ts": store::rfc3339(ctx.now()), "launched": launched,
        "provider": body.advice.provider, "model": body.advice.model,
        "followed": false, "terminal": body.terminal, "status": status,
    });
    if let (Value::Object(m), Value::Object(e)) = (&mut rec, extra) {
        m.extend(e);
    }
    store::append(ctx, &rec)?;
    Ok(rec)
}

fn refused(ctx: &Ctx, body: &Body, why: String) -> Result<Done, String> {
    let rec = log(ctx, body, "pi", "launch_failed", json!({"error": why}))?;
    Ok(Done {
        exit: EXIT_REFUSED,
        out: rec,
    })
}

/// The terminal address from `hc run --json` output.
pub fn terminal_of(stdout: &str) -> Option<String> {
    let v: Value = serde_json::from_str(stdout.trim()).ok()?;
    ["address", "id", "terminal"]
        .iter()
        .find_map(|k| v[k].as_str().map(String::from))
        .or_else(|| v["terminal"]["address"].as_str().map(String::from))
}

pub fn hc(ctx: &Ctx, args: &[&str]) -> Result<proc::Output, String> {
    proc::run(&ctx.bins.hc, args, None, None, None, HC_BUDGET).map_err(|e| format!("hc: {e}"))
}

fn has_file(dir: &Path) -> bool {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| {
            let p = e.path();
            match e.file_type() {
                Ok(t) if t.is_dir() => has_file(&p),
                Ok(t) => t.is_file(),
                Err(_) => false,
            }
        })
}

/// Waits for `guard.ready` holding `nonce` and a session file.
pub fn guard_loaded(ctx: &Ctx, lane: &Path, nonce: &str) -> bool {
    let deadline = Instant::now() + ctx.guard_wait;
    loop {
        let ready = std::fs::read_to_string(lane.join("guard.ready"))
            .is_ok_and(|s| crypto::digest_eq(s.trim(), nonce));
        if ready && has_file(&lane.join("sessions")) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(ctx.poll);
    }
}

fn launch_claude(ctx: &Ctx, mut body: Body) -> Result<Done, String> {
    let (program, args) = body.claude_argv.split_first().ok_or("empty claude argv")?;
    let program = if program.contains('/') {
        program.into()
    } else {
        crate::ctx::which(program).ok_or_else(|| format!("`{program}` not on PATH"))?
    };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = proc::run(&program, &args, None, None, None, HC_BUDGET).map_err(|e| e.to_string())?;
    body.terminal = terminal_of(&out.stdout);
    spool::write(ctx, &body)?;
    let status = if out.ok() {
        "launched"
    } else {
        "launch_failed"
    };
    let rec = log(ctx, &body, "claude", status, json!({}))?;
    Ok(Done {
        exit: if out.ok() { 0 } else { 1 },
        out: rec,
    })
}

pub fn run(ctx: &Ctx, id: &str, resume: bool) -> Result<Done, String> {
    let mut body = spool::read(ctx, id)?;
    let prior = store::records_for(ctx, id);
    if !resume && store::latest(&prior, "launch").is_some_and(|r| r["status"] == "launched") {
        return Err(format!("{id} is already launched; use --resume"));
    }
    match body.advice.runtime {
        Runtime::None => {
            let rec = log(ctx, &body, "none", "not_launched", json!({}))?;
            return Ok(Done {
                exit: EXIT_NONE,
                out: rec,
            });
        }
        Runtime::Claude => return launch_claude(ctx, body),
        Runtime::Pi => {}
    }
    let provider = body
        .advice
        .provider
        .clone()
        .ok_or("pi advice without provider")?;
    let model = body.advice.model.clone().ok_or("pi advice without model")?;
    if body.private && provider != "ollama" {
        return Err("a private lane runs only on ollama".into());
    }
    match providers::missing_checks(ctx) {
        Ok(missing) if missing.is_empty() => {}
        Ok(missing) => return refused(ctx, &body, format!("build checks not passed: {missing:?}")),
        Err(e) => return refused(ctx, &body, e),
    }
    if !argv::valid_hc_name(&body.lane) {
        return Err(format!("lane name `{}` is not a valid hc name", body.lane));
    }
    let Some(path_env) = ctx.config.path.clone() else {
        return Err("no lane PATH in config; run `hc-route install`".into());
    };
    let pi_guard = ctx.pi_guard_path();
    let rules = lane::rules_file(ctx, &provider);
    for f in [&pi_guard, &rules] {
        if !f.is_file() {
            return refused(ctx, &body, format!("{} is missing", f.display()));
        }
    }
    let nonce = crypto::nonce();
    let lane_dir = ctx.lane_dir(id);
    if resume {
        if !lane_dir.join("repo").is_dir() {
            return Err(format!("{} has no lane to resume", lane_dir.display()));
        }
        lane::arm(ctx, &lane_dir, &body, &provider, &nonce)?;
    } else {
        let base = lane::git(ctx, Path::new(&body.worktree), &["rev-parse", "HEAD"])?;
        lane::build(ctx, &body, &provider, &model, &base, &nonce)?;
        body.base = Some(base);
    }
    let ready = if provider == "ollama" {
        providers::ollama_ready(ctx, &lane_dir.join("agent/models.json"), &model)
    } else {
        providers::auth_ready(ctx, &provider, &lane_dir.join("agent"))
    };
    if !ready.is_ready() {
        if !resume {
            let _ = std::fs::remove_dir_all(&lane_dir);
        }
        return refused(ctx, &body, format!("{provider} {}", ready.label()));
    }
    body.nonce = Some(nonce.clone());
    let term = std::env::var("TERM").unwrap_or_else(|_| "xterm-256color".into());
    let lang = std::env::var("LANG").unwrap_or_else(|_| "en_US.UTF-8".into());
    let args = argv::hc_run(&PiLane {
        hc_name: &body.lane,
        batch: &body.batch,
        role: &body.role,
        decision_id: id,
        lane: &lane_dir,
        home: &ctx.home,
        path_env: &path_env,
        term: &term,
        lang: &lang,
        srt: &ctx.bins.srt,
        pi: &ctx.bins.pi,
        pi_guard: &pi_guard,
        claude_guard: &ctx.bins.claude_guard,
        rules: &rules,
        provider: &provider,
        model: &model,
        thinking: &ctx.runtimes.thinking_for(&provider, &model),
        resume,
    });
    let args_ref: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = hc(ctx, &args_ref)?;
    if !out.ok() {
        spool::write(ctx, &body)?;
        return refused(ctx, &body, format!("hc run failed: {}", out.stderr.trim()));
    }
    body.terminal = Some(terminal_of(&out.stdout).unwrap_or_else(|| body.lane.clone()));
    spool::write(ctx, &body)?;
    if !guard_loaded(ctx, &lane_dir, &nonce) {
        let t = body.terminal.clone().unwrap_or_default();
        let _ = hc(ctx, &["kill", &t]);
        let _ = hc(ctx, &["rm", &t]);
        let rec = log(
            ctx,
            &body,
            "pi",
            "guard_not_loaded",
            json!({"resume": resume}),
        )?;
        return Ok(Done {
            exit: EXIT_GUARD,
            out: rec,
        });
    }
    let rec = log(ctx, &body, "pi", "launched", json!({"resume": resume}))?;
    Ok(Done { exit: 0, out: rec })
}
