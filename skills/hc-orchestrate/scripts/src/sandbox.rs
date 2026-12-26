//! `srt` settings and the guard's `policy.json` for one lane. Templates are
//! compiled in; `install` copies them to the share dir for reading.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

pub const TEMPLATES: [(&str, &str); 4] = [
    ("openai-codex", include_str!("../sandbox/openai-codex.json")),
    ("xai", include_str!("../sandbox/xai.json")),
    ("openrouter", include_str!("../sandbox/openrouter.json")),
    ("ollama", include_str!("../sandbox/ollama.json")),
];

/// Absolute paths substituted into a template. An entry naming a variable
/// that is `None` is dropped (a private lane has no shared git objects).
pub struct Vars {
    pub home: PathBuf,
    pub lane: PathBuf,
    pub git_objects: Option<PathBuf>,
    pub share: PathBuf,
    pub rules: PathBuf,
    pub guard_dir: PathBuf,
    pub lock: Option<PathBuf>,
}

impl Vars {
    fn map(&self) -> BTreeMap<&'static str, Option<String>> {
        let s = |p: &Path| Some(p.display().to_string());
        BTreeMap::from([
            ("HOME", s(&self.home)),
            ("LANE", s(&self.lane)),
            ("GIT_OBJECTS", self.git_objects.as_deref().and_then(s)),
            ("SHARE", s(&self.share)),
            ("RULES", s(&self.rules)),
            ("GUARD_DIR", s(&self.guard_dir)),
            ("LOCK", self.lock.as_deref().and_then(s)),
        ])
    }
}

fn substitute(entry: &str, vars: &BTreeMap<&'static str, Option<String>>) -> Option<String> {
    let mut out = entry.to_string();
    for (name, value) in vars {
        let token = format!("${{{name}}}");
        if out.contains(&token) {
            out = out.replace(&token, value.as_deref()?);
        }
    }
    (!out.contains("${")).then_some(out)
}

fn walk(v: &mut Value, vars: &BTreeMap<&'static str, Option<String>>) {
    match v {
        Value::Array(items) => {
            let kept: Vec<Value> = items
                .iter()
                .filter_map(|i| match i {
                    Value::String(s) => substitute(s, vars).map(Value::String),
                    other => Some(other.clone()),
                })
                .collect();
            *items = kept;
        }
        Value::Object(map) => map.values_mut().for_each(|x| walk(x, vars)),
        _ => {}
    }
}

pub fn template(provider: &str) -> Result<&'static str, String> {
    TEMPLATES
        .iter()
        .find(|(p, _)| *p == provider)
        .map(|(_, t)| *t)
        .ok_or_else(|| format!("no sandbox template for provider `{provider}`"))
}

/// The lane's `sandbox.json`.
pub fn settings(provider: &str, vars: &Vars) -> Result<Value, String> {
    let mut v: Value = serde_json::from_str(template(provider)?)
        .map_err(|e| format!("sandbox/{provider}.json: {e}"))?;
    walk(&mut v, &vars.map());
    Ok(v)
}

/// The same policy with no network at all, for `collect` and `gate`.
pub fn offline(provider: &str, vars: &Vars) -> Result<Value, String> {
    let mut v = settings(provider, vars)?;
    v["network"] = json!({"allowedDomains": [], "deniedDomains": [], "allowLocalBinding": false});
    Ok(v)
}

/// The guard's `policy.json` (contract in the batch brief).
pub fn policy(nonce: &str, vars: &Vars, deny_prefixes: &[String]) -> Value {
    let lane = &vars.lane;
    let p = |x: PathBuf| x.display().to_string();
    let mut read_allow = vec![p(lane.clone())];
    if let Some(obj) = &vars.git_objects {
        read_allow.push(p(obj.clone()));
    }
    for sub in [".rustup", ".cargo/bin", ".cargo/registry", ".cargo/git"] {
        read_allow.push(p(vars.home.join(sub)));
    }
    read_allow.push(p(vars.share.clone()));
    read_allow.push(p(vars.rules.clone()));
    read_allow.push(p(vars.home.join(".claude/prod-guard-tokens.txt")));
    read_allow.push(p(vars.home.join(".claude/infra-guard-kosher.txt")));
    read_allow.push(p(vars.guard_dir.clone()));
    for sys in [
        "/usr",
        "/bin",
        "/sbin",
        "/opt/homebrew",
        "/System",
        "/Library",
    ] {
        read_allow.push(sys.into());
    }
    json!({
        "schema": 1,
        "nonce": nonce,
        "repo": p(lane.join("repo")),
        "report": p(lane.join("report.md")),
        "writable": [p(lane.join("repo")), p(lane.join("report.md")), p(lane.join("tmp"))],
        "read_allow": read_allow,
        "deny_prefixes": deny_prefixes,
        "infra_guard": true,
    })
}
