//! `hc-route advise`: applies the policy to one lane, logs the decision and
//! writes the spool `launch` reads.

use std::path::Path;

use serde_json::{Value, json};

use crate::crypto;
use crate::ctx::Ctx;
use crate::lane;
use crate::policy::{self, Advice, Manual, Runtime};
use crate::providers;
use crate::spool::{self, Body};
use crate::store;

#[derive(Debug, Clone)]
pub struct Args {
    pub batch: String,
    pub lane: String,
    pub role: String,
    pub worktree: String,
    pub branch: String,
    pub tier: String,
    pub goal: String,
    pub done_when: String,
    pub task: String,
    pub lane_file: String,
    pub claude_argv: String,
    pub manual: String,
    pub writes: Vec<String>,
    pub private: bool,
    pub template: Option<String>,
}

fn origin_is_private(ctx: &Ctx, worktree: &Path) -> bool {
    let Ok(url) = lane::git(ctx, worktree, &["remote", "get-url", "origin"]) else {
        return false;
    };
    ctx.config
        .private_repos
        .iter()
        .any(|r| !r.is_empty() && url.contains(r.as_str()))
}

pub fn run(ctx: &Ctx, a: &Args, killed: bool) -> Result<Value, String> {
    let manual = Manual::parse(&a.manual)?;
    if manual_provider(&manual) == Some("google-ai-ultra") {
        return Err("google-ai-ultra is never a choice".into());
    }
    let claude_argv: Vec<String> = serde_json::from_str(&a.claude_argv)
        .map_err(|e| format!("--claude-argv must be a JSON array of strings: {e}"))?;
    if claude_argv.is_empty() {
        return Err("--claude-argv is empty".into());
    }
    let worktree = std::fs::canonicalize(&a.worktree)
        .map_err(|e| format!("--worktree {}: {e}", a.worktree))?;
    let private = a.private || origin_is_private(ctx, &worktree);
    let lane_brief = std::fs::read_to_string(&a.lane_file).ok();
    let ollama_model = match &manual {
        Manual::Pi { provider, model } if provider == "ollama" => model.clone(),
        _ => ctx
            .runtimes
            .provider
            .get("ollama")
            .and_then(|p| p.models.first())
            .map(|m| m.model.clone())
            .unwrap_or_default(),
    };
    let wants_ollama = private || manual_provider(&manual) == Some("ollama");
    let ollama = if wants_ollama {
        Some(providers::ollama_ready(
            ctx,
            &ctx.pi_agent_dir.join("models.json"),
            &ollama_model,
        ))
    } else {
        None
    };
    let advice = policy::decide(&policy::Input {
        killed,
        template: a.template.is_some(),
        private,
        role: &a.role,
        tier: &a.tier,
        writes: &a.writes,
        goal: &a.goal,
        done_when: &a.done_when,
        task: &a.task,
        lane_file: lane_brief.as_deref(),
        patterns: &ctx.runtimes.policy.shared_state_patterns,
        manual: &manual,
        ollama_ready: ollama.as_ref().is_some_and(|r| r.is_ready()),
    });
    let id = uuid::Uuid::new_v4().to_string();
    let key = store::key(ctx)?;
    let mac = |s: &str| crypto::hmac_hex(&key, s.as_bytes());
    let mut signals = json!({});
    if let Some(r) = &ollama {
        signals["ollama"] = json!(r.label());
    }
    let record = json!({
        "schema": 1, "type": "decision", "decision_id": id, "ts": store::rfc3339(ctx.now()),
        "mode": "shadow", "batch": a.batch, "lane": a.lane, "role": a.role, "tier": a.tier,
        "writes": a.writes, "private": private, "template": a.template,
        "goal_hmac": mac(&a.goal), "done_when_hmac": mac(&a.done_when),
        "task_hmac": mac(&a.task), "claude_argv_hmac": mac(&a.claude_argv),
        "manual": manual.label(), "agree": policy::agrees(&manual, &advice),
        "signals": signals, "jev": Value::Null,
        "advice": advice_json(&advice, ctx),
    });
    spool::write(
        ctx,
        &Body {
            decision_id: id.clone(),
            batch: a.batch.clone(),
            lane: a.lane.clone(),
            role: a.role.clone(),
            worktree: worktree.display().to_string(),
            branch: a.branch.clone(),
            private,
            claude_argv,
            manual: manual.label(),
            task: a.task.clone(),
            lane_brief: lane_brief.unwrap_or_default(),
            advice: advice.clone(),
            base: None,
            nonce: None,
            terminal: None,
        },
    )?;
    store::append(ctx, &record)?;
    Ok(json!({
        "decision_id": id,
        "runtime": advice.runtime,
        "provider": advice.provider,
        "model": advice.model,
        "band": advice.band,
        "reason": advice.reason,
    }))
}

fn manual_provider(m: &Manual) -> Option<&str> {
    match m {
        Manual::Pi { provider, .. } => Some(provider),
        Manual::Claude => None,
    }
}

fn advice_json(a: &Advice, ctx: &Ctx) -> Value {
    let thinking = match (&a.runtime, &a.provider, &a.model) {
        (Runtime::Pi, Some(p), Some(m)) => Some(ctx.runtimes.thinking_for(p, m)),
        _ => None,
    };
    json!({"runtime": a.runtime, "provider": a.provider, "model": a.model,
           "thinking": thinking, "band": a.band, "reason": a.reason})
}
