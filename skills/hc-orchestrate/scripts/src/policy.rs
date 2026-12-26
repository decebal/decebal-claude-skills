//! The routing policy as a pure function: ADR 0001 § Policy steps 0 to 4 and
//! the manual choice of rollout step 1. No step reads the network.

use serde::{Deserialize, Serialize};

use crate::config::{PROVIDERS, REMOTE_PROVIDERS};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Runtime {
    Claude,
    Pi,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Manual {
    Claude,
    Pi { provider: String, model: String },
}

impl Manual {
    pub fn parse(s: &str) -> Result<Self, String> {
        if s == "claude" {
            return Ok(Self::Claude);
        }
        let mut parts = s.splitn(3, ':');
        match (parts.next(), parts.next(), parts.next()) {
            (Some("pi"), Some(provider), Some(model))
                if !provider.is_empty() && !model.is_empty() =>
            {
                Ok(Self::Pi {
                    provider: provider.into(),
                    model: model.into(),
                })
            }
            _ => Err(format!(
                "--manual must be `claude` or `pi:<provider>:<model>`, got `{s}`"
            )),
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::Claude => "claude".into(),
            Self::Pi { provider, model } => format!("pi:{provider}:{model}"),
        }
    }
}

pub struct Input<'a> {
    pub killed: bool,
    pub template: bool,
    pub private: bool,
    pub role: &'a str,
    pub tier: &'a str,
    pub writes: &'a [String],
    pub goal: &'a str,
    pub done_when: &'a str,
    pub task: &'a str,
    /// `None` when the lane file could not be read.
    pub lane_file: Option<&'a str>,
    pub patterns: &'a [String],
    pub manual: &'a Manual,
    pub ollama_ready: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Advice {
    pub runtime: Runtime,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub band: String,
    pub reason: String,
}

impl Advice {
    fn off_pi(private: bool, reason: &str) -> Self {
        let (runtime, band) = if private {
            (Runtime::None, "none")
        } else {
            (Runtime::Claude, "claude")
        };
        Self {
            runtime,
            provider: None,
            model: None,
            band: band.into(),
            reason: reason.into(),
        }
    }

    fn pi(provider: &str, model: &str) -> Self {
        Self {
            runtime: Runtime::Pi,
            provider: Some(provider.into()),
            model: Some(model.into()),
            band: "manual".into(),
            reason: "manual".into(),
        }
    }
}

/// Lowercased words: runs of ASCII letters and digits.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| w.to_ascii_lowercase())
        .collect()
}

/// Whether `text` holds any pattern as whole words, case-folded.
pub fn matches_pattern(text: &str, patterns: &[String]) -> bool {
    let w = words(text);
    patterns.iter().any(|p| {
        let pw = words(p);
        !pw.is_empty() && w.windows(pw.len()).any(|win| win == pw.as_slice())
    })
}

fn eligible_role_tier_writes(i: &Input) -> Option<&'static str> {
    if i.role != "builder" && i.role != "tester" {
        return Some("role");
    }
    if i.tier != "rock" {
        return Some("tier");
    }
    if i.writes.iter().any(|w| w != "commit") {
        return Some("writes");
    }
    None
}

pub fn decide(i: &Input) -> Advice {
    if i.killed {
        return Advice::off_pi(i.private, "killed");
    }
    if i.template {
        return Advice::off_pi(i.private, "template");
    }
    if i.private && eligible_role_tier_writes(i).is_some() {
        return Advice::off_pi(true, "private_needs_owner");
    }
    if let Some(reason) = eligible_role_tier_writes(i) {
        return Advice::off_pi(i.private, reason);
    }
    if i.goal.trim().is_empty() || i.done_when.trim().is_empty() {
        return Advice::off_pi(i.private, "missing_state");
    }
    let Some(lane_file) = i.lane_file else {
        return Advice::off_pi(i.private, "brief_unreadable");
    };
    if [i.goal, i.done_when, i.task, lane_file]
        .iter()
        .any(|t| matches_pattern(t, i.patterns))
    {
        return Advice::off_pi(i.private, "pattern");
    }
    match i.manual {
        Manual::Pi { provider, model } if i.private => {
            if provider == "ollama" && i.ollama_ready {
                Advice::pi(provider, model)
            } else {
                Advice::off_pi(true, "private_needs_owner")
            }
        }
        Manual::Claude if i.private => Advice::off_pi(true, "private_needs_owner"),
        Manual::Pi { provider, model } => {
            let known = REMOTE_PROVIDERS.contains(&provider.as_str())
                || (provider == "ollama" && i.ollama_ready);
            if known && PROVIDERS.contains(&provider.as_str()) {
                Advice::pi(provider, model)
            } else {
                Advice::off_pi(false, "filtered")
            }
        }
        Manual::Claude => Advice {
            runtime: Runtime::Claude,
            provider: None,
            model: None,
            band: "manual".into(),
            reason: "manual".into(),
        },
    }
}

/// Whether the launched runtime is the one the manual choice asked for.
pub fn agrees(manual: &Manual, advice: &Advice) -> bool {
    match manual {
        Manual::Claude => advice.runtime == Runtime::Claude,
        Manual::Pi { provider, .. } => {
            advice.runtime == Runtime::Pi && advice.provider.as_deref() == Some(provider)
        }
    }
}
