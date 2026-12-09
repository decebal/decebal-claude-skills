//! The command line: `<command> --key value …`. An unknown command or flag is
//! an error, never a skip.

use std::collections::BTreeMap;
use std::str::FromStr;

pub const USAGE: &str = "usage: pr-pipeline [--config gates.toml] <command> [flags]
  triage  [--repo owner/name] [--git-dir .] [--trunk main] [--base-ref origin/main]
          [--limit 100] [--author a,b] [--out board.json] [--no-fetch] [--timeout-secs 120]
  render  [--board board.json] [--out board.html]
  badges  [--repo owner/name] [--pr 1,2] [--author a,b] [--limit 100] [--dry-run]
          [--timeout-secs 120]
  marker  --sha <head> --lane code|docs --verdict <clean|findings:N|claims-false:N|needs-human|unreachable>";

const SWITCHES: &[&str] = &["no-fetch", "dry-run"];

fn accepts(command: &str) -> Option<&'static [&'static str]> {
    Some(match command {
        "triage" => &[
            "repo",
            "git-dir",
            "trunk",
            "base-ref",
            "limit",
            "author",
            "out",
            "no-fetch",
            "timeout-secs",
        ],
        "render" => &["board", "out"],
        "badges" => &["repo", "pr", "author", "limit", "dry-run", "timeout-secs"],
        "marker" => &["sha", "lane", "verdict"],
        _ => return None,
    })
}

#[derive(Debug, Default)]
pub struct Args {
    values: BTreeMap<String, Vec<String>>,
}

impl Args {
    /// The last value given for `--key`.
    pub fn value(&self, key: &str) -> Option<String> {
        self.values.get(key).and_then(|v| v.last().cloned())
    }

    pub fn flag(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }

    /// Every value of a repeatable `--key`, each split on commas.
    pub fn list(&self, key: &str) -> Vec<String> {
        self.values
            .get(key)
            .into_iter()
            .flatten()
            .flat_map(|v| v.split(','))
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
            .collect()
    }

    pub fn number<T: FromStr>(&self, key: &str, default: T) -> Result<T, String> {
        match self.value(key) {
            None => Ok(default),
            Some(v) => v
                .parse()
                .map_err(|_| format!("--{key} {v} is not a number")),
        }
    }
}

/// The command and its flags. `--config` may come before or after the command.
pub fn parse(raw: &[String]) -> Result<(String, Args), String> {
    let mut args = Args::default();
    let mut command: Option<String> = None;
    let mut iter = raw.iter();
    while let Some(arg) = iter.next() {
        let Some(flag) = arg.strip_prefix("--") else {
            if command.is_some() {
                return Err(format!("unexpected argument {arg}\n{USAGE}"));
            }
            accepts(arg).ok_or_else(|| format!("unknown command {arg}\n{USAGE}"))?;
            command = Some(arg.clone());
            continue;
        };
        let (key, inline) = match flag.split_once('=') {
            Some((k, v)) => (k, Some(v.to_owned())),
            None => (flag, None),
        };
        let value = if SWITCHES.contains(&key) {
            if inline.is_some() {
                return Err(format!("--{key} takes no value"));
            }
            String::new()
        } else {
            match inline {
                Some(v) => v,
                None => iter
                    .next()
                    .cloned()
                    .ok_or_else(|| format!("--{key} needs a value"))?,
            }
        };
        args.values.entry(key.to_owned()).or_default().push(value);
    }
    let command = command.ok_or_else(|| USAGE.to_owned())?;
    let known = accepts(&command).unwrap_or_default();
    if let Some(key) = args
        .values
        .keys()
        .find(|k| *k != "config" && !known.contains(&k.as_str()))
    {
        return Err(format!("{command} does not take --{key}\n{USAGE}"));
    }
    Ok((command, args))
}
