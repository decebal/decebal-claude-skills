//! `hc-route collect`: ends the lane, bundles its commits inside an offline
//! sandbox, and fetches only the bundle into `refs/hc-route/<id>`. Nothing
//! outside the sandbox runs git against the lane's repository.

use std::fs::File;
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rustix::fs::OFlags;
use serde_json::{Value, json};

use crate::ctx::Ctx;
use crate::lane;
use crate::launch;
use crate::proc;
use crate::sandbox;
use crate::sensitive;
use crate::spool::{self, Body};
use crate::store;
use crate::wait;

const BUNDLE_BUDGET: Duration = Duration::from_secs(120);

/// Reads a regular file without following a symlink. `Ok(None)` when absent.
pub fn read_capped(path: &Path, max: u64) -> Result<Option<Vec<u8>>, String> {
    let file = match File::options()
        .read(true)
        .custom_flags(OFlags::NOFOLLOW.bits() as i32)
        .open(path)
    {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: refused ({e})", path.display())),
    };
    let meta = file.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err(format!("{}: not a regular file, refused", path.display()));
    }
    if meta.len() > max {
        return Err(format!(
            "{}: {} bytes is over {max}",
            path.display(),
            meta.len()
        ));
    }
    let mut data = Vec::new();
    file.take(max + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() as u64 > max {
        return Err(format!("{}: grew past {max} bytes", path.display()));
    }
    Ok(Some(data))
}

fn end_terminal(ctx: &Ctx, terminal: &str) {
    let _ = launch::hc(ctx, &["kill", terminal]);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !wait::terminal_exited(ctx, terminal) && Instant::now() < deadline {
        std::thread::sleep(ctx.poll);
    }
    let _ = launch::hc(ctx, &["rm", terminal]);
}

fn offline_settings(
    ctx: &Ctx,
    body: &Body,
    lane_dir: &Path,
    provider: &str,
) -> Result<PathBuf, String> {
    let vars = lane::vars(ctx, lane_dir, body, provider)?;
    let v = sandbox::offline(provider, &vars)?;
    let path = ctx
        .state
        .join("spool")
        .join(format!("{}.offline.json", body.decision_id));
    store::write_private(&path, &serde_json::to_vec_pretty(&v).expect("json"))
        .map_err(|e| e.to_string())?;
    Ok(path)
}

/// Runs `argv` under `srt` with `settings`, a scrubbed environment and
/// `TMPDIR` inside `tmp`.
pub fn sandboxed(
    ctx: &Ctx,
    settings: &Path,
    tmp: &Path,
    cwd: &Path,
    argv: &[String],
    budget: Duration,
) -> Result<proc::Output, String> {
    let path_env = ctx
        .config
        .path
        .clone()
        .unwrap_or_else(|| "/usr/bin:/bin:/usr/sbin:/sbin".into());
    let tmp_s = format!("TMPDIR={}", tmp.display());
    let mut args: Vec<String> = vec![
        "--settings".into(),
        settings.display().to_string(),
        "--".into(),
        "/usr/bin/env".into(),
        "-i".into(),
        format!("HOME={}", ctx.home.display()),
        format!("PATH={path_env}"),
        tmp_s,
        "GIT_CONFIG_GLOBAL=/dev/null".into(),
        "GIT_CONFIG_NOSYSTEM=1".into(),
        "CARGO_NET_OFFLINE=true".into(),
        "RUSTC_WRAPPER=".into(),
        "CARGO_BUILD_RUSTC_WRAPPER=".into(),
    ];
    args.extend(argv.iter().cloned());
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    proc::run(&ctx.bins.srt, &refs, Some(cwd), None, None, budget).map_err(|e| format!("srt: {e}"))
}

fn changed_files(ctx: &Ctx, wt: &Path, base: &str, refname: &str) -> Result<Vec<String>, String> {
    let out = lane::git(ctx, wt, &["diff", "--name-only", base, refname])?;
    Ok(out
        .lines()
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect())
}

pub fn sensitive_paths(
    ctx: &Ctx,
    wt: &Path,
    base: &str,
    refname: &str,
    files: &[String],
) -> Vec<String> {
    files
        .iter()
        .filter(|f| {
            if sensitive::by_pattern(f, &ctx.runtimes.collect.sensitive_paths) {
                return true;
            }
            if f.rsplit('/').next() == Some("Cargo.toml") {
                let diff = lane::git(ctx, wt, &["diff", "-U100000", base, refname, "--", f]);
                return diff.map_or(true, |d| sensitive::cargo_toml_diff_is_sensitive(&d));
            }
            false
        })
        .cloned()
        .collect()
}

pub fn run(ctx: &Ctx, id: &str) -> Result<Value, String> {
    let body = spool::read(ctx, id)?;
    let provider = body.advice.provider.clone().ok_or("not a pi lane")?;
    let base = body.base.clone().ok_or("lane was never launched")?;
    let lane_dir = ctx.lane_dir(id);
    if let Some(t) = &body.terminal {
        end_terminal(ctx, t);
    }
    let settings = offline_settings(ctx, &body, &lane_dir, &provider)?;
    let bundle = lane_dir.join("out.bundle");
    let _ = std::fs::remove_file(&bundle);
    let argv: Vec<String> = vec![
        ctx.bins.git.display().to_string(),
        "-c".into(),
        "core.fsmonitor=false".into(),
        "-c".into(),
        "core.hooksPath=/dev/null".into(),
        "-C".into(),
        lane_dir.join("repo").display().to_string(),
        "bundle".into(),
        "create".into(),
        bundle.display().to_string(),
        format!("{base}..HEAD"),
    ];
    let out = sandboxed(
        ctx,
        &settings,
        &lane_dir.join("tmp"),
        &lane_dir,
        &argv,
        BUNDLE_BUDGET,
    )?;
    let max = ctx.runtimes.collect.max_bytes;
    let dest = ctx.state.join("collected");
    store::mkdir_private(&dest).map_err(|e| e.to_string())?;
    let report = read_capped(&lane_dir.join("report.md"), max)?;
    let guard_log = read_capped(&lane_dir.join("guard.jsonl"), max)?;
    for (name, data) in [("report.md", &report), ("guard.jsonl", &guard_log)] {
        if let Some(d) = data {
            store::write_private(&dest.join(format!("{id}.{name}")), d)
                .map_err(|e| e.to_string())?;
        }
    }
    let wt = PathBuf::from(&body.worktree);
    let refname = format!("refs/hc-route/{id}");
    let (commits, files) = if out.ok() {
        let data = read_capped(&bundle, max)?.ok_or("bundle missing after create")?;
        let copy = dest.join(format!("{id}.bundle"));
        store::write_private(&copy, &data).map_err(|e| e.to_string())?;
        let copy_s = copy.display().to_string();
        lane::git(ctx, &wt, &["bundle", "verify", "--quiet", &copy_s])?;
        lane::git(
            ctx,
            &wt,
            &[
                "fetch",
                "--no-tags",
                "--quiet",
                &copy_s,
                &format!("+HEAD:{refname}"),
            ],
        )?;
        let log = lane::git(
            ctx,
            &wt,
            &["log", "--format=%H %s", &format!("{base}..{refname}")],
        )?;
        let commits: Vec<String> = log.lines().map(String::from).collect();
        (commits, changed_files(ctx, &wt, &base, &refname)?)
    } else if out.stderr.contains("empty bundle") {
        (Vec::new(), Vec::new())
    } else {
        return Err(format!("bundle create failed: {}", out.stderr.trim()));
    };
    let sensitive = if commits.is_empty() {
        Vec::new()
    } else {
        sensitive_paths(ctx, &wt, &base, &refname, &files)
    };
    let summary = json!({
        "decision_id": id,
        "ref": if commits.is_empty() { Value::Null } else { json!(refname) },
        "base": base,
        "commits": commits,
        "files": files,
        "sensitive_paths": sensitive,
        "report": report.as_ref().map(|_| dest.join(format!("{id}.report.md")).display().to_string()),
    });
    store::write_private(
        &ctx.collected_path(id),
        &serde_json::to_vec_pretty(&summary).expect("json"),
    )
    .map_err(|e| e.to_string())?;
    store::append(
        ctx,
        &json!({"schema": 1, "type": "collect", "decision_id": id, "ts": store::rfc3339(ctx.now()),
                "commits": summary["commits"].as_array().map_or(0, Vec::len),
                "sensitive_paths": summary["sensitive_paths"]}),
    )?;
    Ok(summary)
}
