//! Where hc-route reads and writes, and which binaries it runs. Production
//! builds take every path from `$HOME` and `PATH`; only tests construct a
//! `Ctx` pointing elsewhere.

use std::path::{Path, PathBuf};
use std::time::Duration;

use time::OffsetDateTime;

use crate::config::{Config, Runtimes};

#[derive(Debug, Clone)]
pub struct Bins {
    pub hc: PathBuf,
    pub pi: PathBuf,
    pub srt: PathBuf,
    pub claude_guard: PathBuf,
    pub git: PathBuf,
    pub ollama: PathBuf,
}

#[derive(Debug, Clone)]
pub struct Ctx {
    pub home: PathBuf,
    pub state: PathBuf,
    pub share: PathBuf,
    pub config_path: PathBuf,
    pub config: Config,
    pub runtimes: Runtimes,
    pub bins: Bins,
    pub pi_agent_dir: PathBuf,
    pub now: Option<OffsetDateTime>,
    pub guard_wait: Duration,
    pub report_stable: Duration,
    pub poll: Duration,
}

pub fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

fn bin(config: &Config, name: &str) -> PathBuf {
    config
        .bins
        .get(name)
        .cloned()
        .or_else(|| which(name))
        .unwrap_or_else(|| PathBuf::from(name))
}

impl Ctx {
    pub fn from_env(runtimes_file: Option<&Path>) -> Result<Self, String> {
        let home = PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?);
        let config_path = home.join(".config/hc-route/config.toml");
        let config = Config::load(&config_path)?;
        let runtimes = match runtimes_file {
            Some(p) => Runtimes::parse(
                &std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?,
            )?,
            None => Runtimes::builtin(),
        };
        let bins = Bins {
            hc: bin(&config, "hc"),
            pi: bin(&config, "pi"),
            srt: bin(&config, "srt"),
            claude_guard: bin(&config, "claude-guard"),
            git: bin(&config, "git"),
            ollama: bin(&config, "ollama"),
        };
        Ok(Self {
            state: home.join(".local/state/hc-route"),
            share: home.join(".local/share/hc-route"),
            pi_agent_dir: home.join(".pi/agent"),
            home,
            config_path,
            config,
            runtimes,
            bins,
            now: None,
            guard_wait: Duration::from_secs(15),
            report_stable: Duration::from_secs(10),
            poll: Duration::from_millis(250),
        })
    }

    pub fn now(&self) -> OffsetDateTime {
        self.now.unwrap_or_else(OffsetDateTime::now_utc)
    }

    pub fn lanes_dir(&self) -> PathBuf {
        self.state.join("lanes")
    }

    pub fn lane_dir(&self, id: &str) -> PathBuf {
        self.lanes_dir().join(id)
    }

    pub fn spool_path(&self, id: &str) -> PathBuf {
        self.state.join("spool").join(format!("{id}.json"))
    }

    pub fn collected_path(&self, id: &str) -> PathBuf {
        self.state.join("collected").join(format!("{id}.json"))
    }

    pub fn pi_guard_path(&self) -> PathBuf {
        self.share.join("pi-guard.ts")
    }
}
