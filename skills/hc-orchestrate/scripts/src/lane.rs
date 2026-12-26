//! The lane directory (ADR 0001 § The lane directory), built outside the
//! sandbox before pi starts.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

use crate::ctx::Ctx;
use crate::proc;
use crate::sandbox::{self, Vars};
use crate::spool::Body;
use crate::store;

const GIT_BUDGET: Duration = Duration::from_secs(120);

pub fn git(ctx: &Ctx, dir: &Path, args: &[&str]) -> Result<String, String> {
    let d = dir.display().to_string();
    let mut full = vec!["-C", d.as_str()];
    full.extend_from_slice(args);
    let out = proc::run(&ctx.bins.git, &full, None, None, None, GIT_BUDGET)
        .map_err(|e| format!("git: {e}"))?;
    if !out.ok() {
        return Err(format!("git {}: {}", args.join(" "), out.stderr.trim()));
    }
    Ok(out.stdout.trim().to_string())
}

fn io(path: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("{}: {e}", path.display())
}

pub fn git_objects(ctx: &Ctx, worktree: &Path) -> Result<PathBuf, String> {
    let common = git(
        ctx,
        worktree,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )?;
    Ok(PathBuf::from(common).join("objects"))
}

pub fn rules_file(ctx: &Ctx, provider: &str) -> PathBuf {
    if provider == "ollama" {
        ctx.config.rules_file_local(&ctx.share)
    } else {
        ctx.config.rules_file(&ctx.share)
    }
}

pub fn vars(ctx: &Ctx, lane: &Path, body: &Body, provider: &str) -> Result<Vars, String> {
    let git_objects = if body.private {
        None
    } else {
        Some(git_objects(ctx, Path::new(&body.worktree))?)
    };
    let guard =
        std::fs::canonicalize(&ctx.bins.claude_guard).map_err(io(&ctx.bins.claude_guard))?;
    Ok(Vars {
        home: ctx.home.clone(),
        lane: lane.to_path_buf(),
        git_objects,
        share: ctx.share.clone(),
        rules: rules_file(ctx, provider),
        guard_dir: guard.parent().map(Path::to_path_buf).unwrap_or_default(),
        lock: ctx.config.cos_lock_path.clone(),
    })
}

pub fn task_text(body: &Body, lane: &Path) -> String {
    format!(
        "{}\n\n## Lane brief\n\n{}\n\n## Finish\n\nCommit your work in this clone; never push. \
         Write your report to {}, then stop.\n",
        body.task.trim_end(),
        body.lane_brief.trim_end(),
        lane.join("report.md").display()
    )
}

fn agent_dir(ctx: &Ctx, lane: &Path, provider: &str, model: &str) -> Result<(), String> {
    let agent = lane.join("agent");
    store::mkdir_private(&agent.join("extensions")).map_err(io(&agent))?;
    let owner_auth = ctx.pi_agent_dir.join("auth.json");
    let auth: Value = match std::fs::read(&owner_auth) {
        Ok(b) => {
            serde_json::from_slice(&b).map_err(|e| format!("{}: {e}", owner_auth.display()))?
        }
        Err(_) => json!({}),
    };
    let mut mine = serde_json::Map::new();
    if let Some(entry) = auth.get(provider) {
        mine.insert(provider.into(), entry.clone());
    }
    let p = agent.join("auth.json");
    store::write_private(&p, &serde_json::to_vec_pretty(&mine).expect("json")).map_err(io(&p))?;
    if provider == "ollama" {
        let owner_models = ctx.pi_agent_dir.join("models.json");
        let models: Value =
            serde_json::from_slice(&std::fs::read(&owner_models).map_err(io(&owner_models))?)
                .map_err(|e| format!("{}: {e}", owner_models.display()))?;
        let only = json!({"providers": {"ollama": models["providers"]["ollama"].clone()}});
        let p = agent.join("models.json");
        store::write_private(&p, &serde_json::to_vec_pretty(&only).expect("json"))
            .map_err(io(&p))?;
    }
    let settings = json!({"defaultProvider": provider, "defaultModel": model});
    let p = agent.join("settings.json");
    store::write_private(&p, &serde_json::to_vec_pretty(&settings).expect("json")).map_err(io(&p))
}

fn clone_repo(ctx: &Ctx, lane: &Path, body: &Body, base: &str) -> Result<(), String> {
    let repo = lane.join("repo");
    let repo_s = repo.display().to_string();
    let mode = if body.private {
        "--no-local"
    } else {
        "--shared"
    };
    git(
        ctx,
        lane,
        &[
            "clone",
            "--template=",
            "--no-checkout",
            mode,
            &body.worktree,
            &repo_s,
        ],
    )?;
    git(ctx, &repo, &["checkout", "--quiet", "--detach", base])?;
    git(ctx, &repo, &["remote", "remove", "origin"])?;
    git(ctx, &repo, &["config", "commit.gpgsign", "false"])?;
    git(ctx, &repo, &["config", "tag.gpgsign", "false"])?;
    let wt = Path::new(&body.worktree);
    for key in ["user.name", "user.email"] {
        if let Ok(v) = git(ctx, wt, &["config", key]) {
            git(ctx, &repo, &["config", key, &v])?;
        }
    }
    let hooks = repo.join(".git/hooks");
    let _ = std::fs::remove_dir_all(&hooks);
    std::fs::create_dir_all(&hooks).map_err(io(&hooks))?;
    let target = wt.join("target");
    if target.is_dir() {
        let dst = repo.join("target");
        let out = proc::run(
            Path::new("/bin/cp"),
            &[
                "-Rc",
                &target.display().to_string(),
                &dst.display().to_string(),
            ],
            None,
            None,
            None,
            Duration::from_secs(280),
        )
        .map_err(|e| format!("cp: {e}"))?;
        if !out.ok() {
            return Err(format!("cp -Rc target: {}", out.stderr.trim()));
        }
    }
    Ok(())
}

/// Writes the nonce into `policy.json` and removes any old `guard.ready`.
pub fn arm(ctx: &Ctx, lane: &Path, body: &Body, provider: &str, nonce: &str) -> Result<(), String> {
    let v = vars(ctx, lane, body, provider)?;
    let ready = lane.join("guard.ready");
    match std::fs::remove_file(&ready) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("{}: {e}", ready.display())),
    }
    let policy = sandbox::policy(nonce, &v, &ctx.runtimes.guard.deny_prefixes);
    let p = lane.join("policy.json");
    store::write_private(&p, &serde_json::to_vec_pretty(&policy).expect("json")).map_err(io(&p))?;
    // pi-guard runs each shell command under this policy; the model calls are
    // pi's own, outside it, so the shell needs no network.
    let settings = sandbox::offline(provider, &v)?;
    let p = lane.join("sandbox.json");
    store::write_private(&p, &serde_json::to_vec_pretty(&settings).expect("json")).map_err(io(&p))
}

/// Builds a fresh lane directory. Refuses one that already exists.
pub fn build(
    ctx: &Ctx,
    body: &Body,
    provider: &str,
    model: &str,
    base: &str,
    nonce: &str,
) -> Result<PathBuf, String> {
    let lane = ctx.lane_dir(&body.decision_id);
    if lane.exists() {
        return Err(format!("{} already exists; use --resume", lane.display()));
    }
    store::mkdir_private(&lane).map_err(io(&lane))?;
    for sub in ["tmp", "sessions"] {
        store::mkdir_private(&lane.join(sub)).map_err(io(&lane))?;
    }
    clone_repo(ctx, &lane, body, base)?;
    agent_dir(ctx, &lane, provider, model)?;
    let p = lane.join("task.md");
    store::write_private(&p, task_text(body, &lane).as_bytes()).map_err(io(&p))?;
    arm(ctx, &lane, body, provider, nonce)?;
    Ok(lane)
}
