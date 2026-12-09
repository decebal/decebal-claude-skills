//! Argument parsing, rule building and the per-rule check, kept apart from
//! `main` so the selection rules are testable without git or a filesystem.

use gates_config::Config;
use regex::Regex;

use crate::scan::{scan, Hit, Rule};

pub struct Args {
    pub config: String,
    /// `--rule`, repeatable. Empty means every declared rule.
    pub rules: Vec<String>,
    /// `--files a b …`: scan only these paths. `None` means every tracked file.
    pub files: Option<Vec<String>>,
}

pub fn parse_args(args: &[String]) -> Args {
    let mut parsed = Args {
        config: "gates.toml".to_string(),
        rules: Vec::new(),
        files: None,
    };
    let mut iter = args.iter().peekable();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--config" => {
                if let Some(value) = iter.next() {
                    parsed.config = value.clone();
                }
            }
            "--rule" => parsed.rules.extend(iter.next().cloned()),
            "--files" => {
                let files = parsed.files.get_or_insert_with(Vec::new);
                while let Some(value) = iter.next_if(|value| !value.starts_with("--")) {
                    files.push(value.clone());
                }
            }
            _ => {}
        }
    }
    parsed
}

/// The declared rule names to run: all of them, or only those `--rule` names.
pub fn wanted(declared: Vec<String>, named: &[String]) -> Result<Vec<String>, String> {
    if let Some(missing) = named.iter().find(|rule| !declared.contains(rule)) {
        return Err(format!("--rule {missing} matched no declared rule."));
    }
    Ok(declared
        .into_iter()
        .filter(|name| named.is_empty() || named.contains(name))
        .collect())
}

pub fn build_rule(cfg: &Config, name: &str) -> Result<Rule, String> {
    let key = |k: &str| format!("forbidden.{name}.{k}");

    let (home, warning) = home_paths(cfg, name)?;
    if let Some(warning) = warning {
        eprintln!("forbidden-pattern-check: {warning}");
    }

    let raw = cfg.list(&key("patterns")).unwrap_or_default();
    if raw.is_empty() {
        return Err("declare `patterns`".to_string());
    }
    let mut patterns = Vec::new();
    for p in &raw {
        patterns.push(Regex::new(p).map_err(|e| format!("bad pattern `{p}`: {e}"))?);
    }

    let roots = cfg.list(&key("roots")).unwrap_or_default();
    let files = cfg.list(&key("files")).unwrap_or_default();
    if roots.is_empty() && files.is_empty() {
        return Err("declare at least one of `roots` or `files`".to_string());
    }

    let mut except = Vec::new();
    for p in cfg.list(&key("except")).unwrap_or_default() {
        except.push(Regex::new(&p).map_err(|e| format!("bad except `{p}`: {e}"))?);
    }

    Ok(Rule {
        name: name.to_string(),
        roots,
        files,
        extensions: cfg.list(&key("extensions")).unwrap_or_default(),
        patterns,
        home,
        except,
        include_comments: cfg.string(&key("include_comments")) == Some("true"),
        skip_tests: cfg.string(&key("skip_tests")) == Some("true"),
        join_use_statements: cfg.string(&key("join_use_statements")) == Some("true"),
        why: cfg.string(&key("why")).unwrap_or_default().to_string(),
    })
}

/// The rule's `home` paths, and a deprecation warning when they came from the
/// old `allow` key. Declaring both is refused: which list wins would be a guess.
pub fn home_paths(cfg: &Config, name: &str) -> Result<(Vec<String>, Option<String>), String> {
    let home = cfg.list(&format!("forbidden.{name}.home"));
    let allow = cfg.list(&format!("forbidden.{name}.allow"));
    match (home, allow) {
        (Some(_), Some(_)) => {
            Err("declares both `home` and the deprecated `allow`; keep `home`".to_string())
        }
        (Some(home), None) => Ok((home, None)),
        (None, Some(allow)) => Ok((
            allow,
            Some(format!(
                "[forbidden.{name}]: `allow` is deprecated; rename it to `home`"
            )),
        )),
        (None, None) => Ok((Vec::new(), None)),
    }
}

/// The tracked files `rule` reads, narrowed to `named` when `--files` was given.
pub fn selected<'a>(
    rule: &Rule,
    tracked: &'a [String],
    named: Option<&[String]>,
) -> Vec<&'a String> {
    tracked
        .iter()
        .filter(|path| named.is_none_or(|named| named.contains(path)))
        .filter(|path| rule.selects(path))
        .collect()
}

/// Runs every rule and returns the exit code: 0 clean, 1 a violation, 2 a rule
/// that selected nothing. With `--files`, an empty selection is clean: the
/// caller chose the files, so nothing to read means nothing changed.
pub fn check(
    rules: &[Rule],
    tracked: &[String],
    named: Option<&[String]>,
    read: impl Fn(&str) -> Option<String>,
) -> u8 {
    let mut failed = false;
    let mut starved = Vec::new();
    for rule in rules {
        let selected = selected(rule, tracked, named);
        if selected.is_empty() {
            if named.is_some() {
                println!(
                    "forbidden-pattern-check: ✓ {} (no named file selected)",
                    rule.name
                );
            } else {
                starved.push(rule.name.clone());
            }
            continue;
        }

        let mut hits: Vec<Hit> = Vec::new();
        for path in &selected {
            let Some(content) = read(path) else {
                continue;
            };
            hits.extend(scan(path, &content, rule));
        }

        if hits.is_empty() {
            println!(
                "forbidden-pattern-check: ✓ {} ({} file(s) clean)",
                rule.name,
                selected.len()
            );
            continue;
        }

        failed = true;
        eprintln!(
            "\nERROR [{}]: {} forbidden occurrence(s) in {} scanned file(s).\n",
            rule.name,
            hits.len(),
            selected.len()
        );
        for h in &hits {
            eprintln!("  {}:{}  {}", h.path, h.line, h.text);
        }
        if !rule.why.is_empty() {
            eprintln!("\n  {}", rule.why);
        }
    }

    if !starved.is_empty() {
        eprintln!(
            "\nforbidden-pattern-check: rule(s) selected NO files: {}",
            starved.join(", ")
        );
        eprintln!(
            "  A rule that reads nothing is indistinguishable from one that passes, so this\n\
             \x20 is a failure rather than a skip. Either the guarded paths moved — repoint\n\
             \x20 `roots`/`files` — or the rule is obsolete and belongs deleted, not stranded."
        );
        return 2;
    }
    u8::from(failed)
}

#[cfg(test)]
#[path = "cli_tests.rs"]
mod cli_tests;
