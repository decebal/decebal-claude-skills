//! The checks, as pure functions over the tracked file list and a reader, so
//! they are testable without git or a filesystem.

use gates_config::Config;

use crate::glob;
use crate::links;

/// `[docs_curation]` from gates.toml.
#[derive(Debug, Clone)]
pub struct Spec {
    /// The docs tree, e.g. `docs`.
    pub root: String,
    /// Folders under `root` whose files are current truth.
    pub living: Vec<String>,
    /// Paths outside the living folders that may stay: check inputs, a
    /// changelog, an index. Globs.
    pub allow: Vec<String>,
    /// Temporary evidence reports allowed outside the living folders, capped
    /// by `evidence_max` and not counted toward `max_files`. Globs.
    pub evidence: Vec<String>,
    pub evidence_max: Option<usize>,
    /// Files that do not count toward `max_files` (images, captures). Globs.
    pub assets: Vec<String>,
    pub max_files: Option<usize>,
    /// Folders under `root` where a `YYYY-MM-DD-` file name is allowed.
    pub dated_ok: Vec<String>,
    pub index: Option<String>,
    pub index_max_lines: Option<usize>,
    /// Files or directory prefixes whose relative links must resolve.
    pub link_roots: Vec<String>,
    /// Files under `link_roots` whose links are frozen evidence, not
    /// navigation (a captured page, a check's input). Globs.
    pub link_skip: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Finding {
    pub rule: &'static str,
    pub path: String,
    pub detail: String,
}

#[derive(Debug, Default)]
pub struct Report {
    pub violations: Vec<Finding>,
    pub warnings: Vec<Finding>,
    pub counted: usize,
}

fn number(cfg: &Config, key: &str) -> Result<Option<usize>, String> {
    match cfg.string(key) {
        None => Ok(None),
        Some(v) => v
            .parse()
            .map(Some)
            .map_err(|_| format!("`{key}` must be a whole number, got `{v}`")),
    }
}

impl Spec {
    pub fn from_config(cfg: &Config) -> Result<Spec, String> {
        let key = |k: &str| format!("docs_curation.{k}");
        let living = cfg.list(&key("living")).unwrap_or_default();
        if living.is_empty() {
            return Err("[docs_curation] declares no `living` folders".to_string());
        }
        Ok(Spec {
            root: cfg
                .string(&key("root"))
                .unwrap_or("docs")
                .trim_end_matches('/')
                .to_string(),
            living,
            allow: cfg.list(&key("allow")).unwrap_or_default(),
            evidence: cfg.list(&key("evidence")).unwrap_or_default(),
            evidence_max: number(cfg, &key("evidence_max"))?,
            assets: cfg.list(&key("assets")).unwrap_or_default(),
            max_files: number(cfg, &key("max_files"))?,
            dated_ok: cfg.list(&key("dated_ok")).unwrap_or_default(),
            index: cfg.string(&key("index")).map(str::to_string),
            index_max_lines: number(cfg, &key("index_max_lines"))?,
            link_roots: cfg.list(&key("link_roots")).unwrap_or_default(),
            link_skip: cfg.list(&key("link_skip")).unwrap_or_default(),
        })
    }

    fn living_folder<'a>(&self, path: &'a str) -> Option<&'a str> {
        let rest = path.strip_prefix(&self.root)?.strip_prefix('/')?;
        let (folder, _) = rest.split_once('/')?;
        self.living.iter().any(|l| l == folder).then_some(folder)
    }

    fn in_root(&self, path: &str) -> bool {
        path.strip_prefix(&self.root)
            .is_some_and(|r| r.starts_with('/'))
    }
}

/// A file name that starts with an ISO date, `2026-12-06-…`.
fn dated(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).as_bytes();
    name.len() > 10
        && name[..10].iter().enumerate().all(|(i, b)| match i {
            4 | 7 => *b == b'-',
            _ => b.is_ascii_digit(),
        })
}

/// The globs a living doc's `Owns:` line names, backticked and comma separated.
fn owns(text: &str) -> Vec<String> {
    let Some(line) = text
        .lines()
        .take(20)
        .find(|l| l.trim_start().trim_start_matches('*').starts_with("Owns:"))
    else {
        return Vec::new();
    };
    line.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

fn owned(pattern: &str, path: &str) -> bool {
    glob::matches(pattern, path) || path.starts_with(&format!("{}/", pattern.trim_end_matches('/')))
}

pub fn check(
    spec: &Spec,
    tracked: &[String],
    read: impl Fn(&str) -> Option<String>,
    changed: Option<&[String]>,
) -> Report {
    let mut report = Report::default();
    let mut evidence = 0;

    for path in tracked.iter().filter(|p| spec.in_root(p)) {
        let living = spec.living_folder(path);
        let asset = glob::any(&spec.assets, path);
        let evidence_report = living.is_none() && glob::any(&spec.evidence, path);
        if !asset && !evidence_report {
            report.counted += 1;
        }
        if evidence_report {
            evidence += 1;
        } else if living.is_none() && !glob::any(&spec.allow, path) && !asset {
            report.violations.push(Finding {
                rule: "outside-living",
                path: path.clone(),
                detail: format!("not in a living folder ({})", spec.living.join(", ")),
            });
        }
        if let Some(folder) = living {
            if !asset && dated(path) && !spec.dated_ok.iter().any(|d| d == folder) {
                report.violations.push(Finding {
                    rule: "dated-name",
                    path: path.clone(),
                    detail: "a living doc is named for what it holds, not the day it was written"
                        .to_string(),
                });
            }
        }
    }

    if let (Some(max), true) = (
        spec.evidence_max,
        evidence > spec.evidence_max.unwrap_or(usize::MAX),
    ) {
        report.violations.push(Finding {
            rule: "evidence-cap",
            path: spec.evidence.join(", "),
            detail: format!("{evidence} evidence reports, cap {max}; retire merged ones"),
        });
    }
    if let Some(max) = spec.max_files {
        if report.counted > max {
            report.violations.push(Finding {
                rule: "file-count",
                path: spec.root.clone(),
                detail: format!(
                    "{} files, ceiling {max}; retire or merge one for each you add",
                    report.counted
                ),
            });
        }
    }

    if let (Some(index), Some(max)) = (&spec.index, spec.index_max_lines) {
        match read(index) {
            Some(text) if text.lines().count() > max => report.violations.push(Finding {
                rule: "index-length",
                path: index.clone(),
                detail: format!("{} lines, cap {max}", text.lines().count()),
            }),
            Some(_) => {}
            None => report.violations.push(Finding {
                rule: "index-length",
                path: index.clone(),
                detail: "the index does not exist".to_string(),
            }),
        }
    }

    let exists = |p: &str| {
        tracked
            .iter()
            .any(|t| t == p || t.starts_with(&format!("{p}/")))
    };
    for path in tracked.iter().filter(|p| {
        (p.ends_with(".md") || p.ends_with(".html"))
            && spec
                .link_roots
                .iter()
                .any(|r| *p == r || p.starts_with(&format!("{}/", r.trim_end_matches('/'))))
            && !glob::any(&spec.link_skip, p)
    }) {
        let Some(text) = read(path) else { continue };
        for (line, target) in links::targets(&text) {
            if let Some(dest) = links::resolve(path, &target) {
                if !exists(&dest) {
                    report.violations.push(Finding {
                        rule: "broken-link",
                        path: format!("{path}:{line}"),
                        detail: format!("`{target}` resolves to {dest}, which is not tracked"),
                    });
                }
            }
        }
    }

    if let Some(changed) = changed {
        for doc in tracked
            .iter()
            .filter(|p| spec.living_folder(p).is_some() && p.ends_with(".md"))
        {
            if changed.contains(doc) {
                continue;
            }
            let Some(text) = read(doc) else { continue };
            let patterns = owns(&text);
            if let Some(hit) = changed
                .iter()
                .find(|c| patterns.iter().any(|p| owned(p, c)))
            {
                report.warnings.push(Finding {
                    rule: "possible-drift",
                    path: doc.clone(),
                    detail: format!("owns {hit}, which changed while this doc did not"),
                });
            }
        }
    }

    report
}

#[cfg(test)]
#[path = "check_tests.rs"]
mod check_tests;
