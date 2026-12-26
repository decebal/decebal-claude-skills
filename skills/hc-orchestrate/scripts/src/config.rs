//! `~/.config/hc-route/config.toml` and the runtimes table.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const RUNTIMES_TOML: &str = include_str!("../runtimes.toml");
pub const REMOTE_PROVIDERS: [&str; 3] = ["openai-codex", "xai", "openrouter"];
pub const PROVIDERS: [&str; 4] = ["openai-codex", "xai", "openrouter", "ollama"];

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
    pub enabled: Option<bool>,
    pub private_repos: Vec<String>,
    pub pi_rules_file: Option<PathBuf>,
    pub pi_rules_file_local: Option<PathBuf>,
    pub ollama_models_mount: Option<PathBuf>,
    /// Fixed `PATH` for lanes, written by `install`.
    pub path: Option<String>,
    /// The `cos` lock directory, writable inside a lane; written by `install`.
    pub cos_lock_path: Option<PathBuf>,
    /// Build checks that must pass before a pi lane starts.
    pub required_checks: Option<Vec<u32>>,
    pub limit_cooldown_min: Option<i64>,
    pub bins: BTreeMap<String, PathBuf>,
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled.unwrap_or(true)
    }

    /// `install` renders `pi-rules.md` with every rule body inlined: pi reads
    /// an `@path` line as text, so a file of includes gives a lane no rules.
    pub fn rules_file(&self, share: &Path) -> PathBuf {
        self.pi_rules_file
            .clone()
            .unwrap_or_else(|| share.join("pi-rules.md"))
    }

    pub fn rules_file_local(&self, share: &Path) -> PathBuf {
        self.pi_rules_file_local
            .clone()
            .unwrap_or_else(|| share.join("pi-rules-local.md"))
    }

    pub fn ollama_mount(&self) -> PathBuf {
        self.ollama_models_mount
            .clone()
            .unwrap_or_else(|| PathBuf::from("/Volumes/OllamaModels"))
    }

    pub fn required_checks(&self) -> Vec<u32> {
        self.required_checks
            .clone()
            .unwrap_or_else(|| (1..=8).collect())
    }

    pub fn cooldown_min(&self) -> i64 {
        self.limit_cooldown_min.unwrap_or(300)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModelRow {
    pub model: String,
    pub thinking: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProviderRow {
    pub models: Vec<ModelRow>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PolicyCfg {
    pub shared_state_patterns: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GuardCfg {
    pub deny_prefixes: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CollectCfg {
    pub max_bytes: u64,
    pub sensitive_paths: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Runtimes {
    pub provider: BTreeMap<String, ProviderRow>,
    pub policy: PolicyCfg,
    pub guard: GuardCfg,
    pub collect: CollectCfg,
}

impl Runtimes {
    pub fn parse(text: &str) -> Result<Self, String> {
        let rt: Runtimes = toml::from_str(text).map_err(|e| format!("runtimes: {e}"))?;
        if rt.provider.contains_key("google-ai-ultra") {
            return Err("runtimes: google-ai-ultra is never a choice".into());
        }
        Ok(rt)
    }

    pub fn builtin() -> Self {
        Self::parse(RUNTIMES_TOML).expect("compiled-in runtimes.toml parses")
    }

    /// Thinking level for a model: its row in the table, else the provider's
    /// first row, else `medium` (`off` for ollama).
    pub fn thinking_for(&self, provider: &str, model: &str) -> String {
        let rows = self.provider.get(provider).map(|p| p.models.as_slice());
        rows.and_then(|r| r.iter().find(|m| m.model == model).or(r.first()))
            .map(|m| m.thinking.clone())
            .unwrap_or_else(|| {
                if provider == "ollama" {
                    "off".into()
                } else {
                    "medium".into()
                }
            })
    }
}
