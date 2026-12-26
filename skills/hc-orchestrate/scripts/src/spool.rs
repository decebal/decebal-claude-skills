//! `spool/<id>.json`: what `launch` needs that the log stores only as HMACs.
//! It lives outside the lane directory, so no lane can read it, and its MAC
//! is checked before every use.

use serde::{Deserialize, Serialize};

use crate::crypto;
use crate::ctx::Ctx;
use crate::policy::Advice;
use crate::store;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Body {
    pub decision_id: String,
    pub batch: String,
    pub lane: String,
    pub role: String,
    pub worktree: String,
    pub branch: String,
    pub private: bool,
    pub claude_argv: Vec<String>,
    pub manual: String,
    pub task: String,
    pub lane_brief: String,
    pub advice: Advice,
    /// Worktree HEAD at launch; the base of `collect`.
    pub base: Option<String>,
    /// Fresh per start; also in `policy.json` and `guard.ready`.
    pub nonce: Option<String>,
    pub terminal: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Envelope {
    body: Body,
    mac: String,
}

pub fn write(ctx: &Ctx, body: &Body) -> Result<(), String> {
    let key = store::key(ctx)?;
    let bytes = serde_json::to_vec(body).map_err(|e| e.to_string())?;
    let env = Envelope {
        body: body.clone(),
        mac: crypto::hmac_hex(&key, &bytes),
    };
    let path = ctx.spool_path(&body.decision_id);
    store::mkdir_private(path.parent().expect("spool has a parent")).map_err(|e| e.to_string())?;
    let data = serde_json::to_vec_pretty(&env).map_err(|e| e.to_string())?;
    store::write_private(&path, &data).map_err(|e| e.to_string())
}

pub fn read(ctx: &Ctx, id: &str) -> Result<Body, String> {
    let path = ctx.spool_path(id);
    let data = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let env: Envelope =
        serde_json::from_slice(&data).map_err(|e| format!("{}: {e}", path.display()))?;
    let key = store::key(ctx)?;
    let bytes = serde_json::to_vec(&env.body).map_err(|e| e.to_string())?;
    if !crypto::digest_eq(&crypto::hmac_hex(&key, &bytes), &env.mac) {
        return Err(format!("{}: HMAC mismatch, refusing", path.display()));
    }
    if env.body.decision_id != id {
        return Err(format!("{}: decision id mismatch", path.display()));
    }
    Ok(env.body)
}
