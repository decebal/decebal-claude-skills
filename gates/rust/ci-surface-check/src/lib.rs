//! Every GitHub Actions trigger, job and step must be listed, with a reason,
//! in a manifest (default `ci-surface.toml`; `[ci-surface] manifest` moves it).
//!
//! The workflow reader understands only the subset of YAML this repo writes:
//! block-form `on:` and `jobs:`, steps as a `- ` list indented under `steps:`.
//! Any other shape is an error naming the line, so a workflow written in a
//! form the reader cannot see never passes by being invisible.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use gates_config::Config;
use serde::Deserialize;

pub const MANIFEST: &str = "ci-surface.toml";
pub const WORKFLOWS: &str = ".github/workflows";

const POLICY: &str = "CI runs a step only when it cannot run on a laptop or must run on main. \
Move the check into a local gate or a hook, or list it in the manifest with reason \
deploy | secret | runner-only | main-only.";

/// Where the manifest and the workflows live, and the line printed after a
/// failure. Read from `[ci-surface]` in gates.toml; each key is optional.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub manifest: String,
    pub workflows: String,
    pub policy: String,
}

impl Default for Layout {
    fn default() -> Self {
        Layout {
            manifest: MANIFEST.to_owned(),
            workflows: WORKFLOWS.to_owned(),
            policy: POLICY.to_owned(),
        }
    }
}

impl Layout {
    pub fn from_config(config: &Config) -> Self {
        let default = Layout::default();
        let key = |k: &str, d: String| {
            config
                .string(&format!("ci-surface.{k}"))
                .map_or(d, str::to_owned)
        };
        Layout {
            manifest: key("manifest", default.manifest),
            workflows: key("workflows", default.workflows),
            policy: key("policy", default.policy),
        }
    }
}

const TOP_LEVEL_KEYS: &[&str] = &[
    "name",
    "run-name",
    "on",
    "permissions",
    "concurrency",
    "env",
    "defaults",
    "jobs",
];

/// What a workflow file runs: its triggers, and each job's steps in order.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct WorkflowSurface {
    pub triggers: Vec<String>,
    pub jobs: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reason {
    /// Ships something: a deploy, a release, a published image.
    Deploy,
    /// Needs a credential that exists only in the repository's secrets.
    Secret,
    /// Needs a hosted runner: another OS, a clean machine, a schedule.
    RunnerOnly,
    /// Must run against the merged head of main, before the deploy it gates.
    MainOnly,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    #[serde(default)]
    pub workflow: Vec<ManifestWorkflow>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestWorkflow {
    pub file: String,
    pub triggers: BTreeMap<String, Reason>,
    #[serde(default)]
    pub jobs: BTreeMap<String, ManifestJob>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestJob {
    pub reason: Reason,
    pub why: String,
    #[serde(default)]
    pub steps: Vec<String>,
}

pub fn parse_manifest(name: &str, text: &str) -> Result<Manifest, String> {
    let manifest: Manifest = toml::from_str(text).map_err(|e| format!("{name}: {e}"))?;
    let mut seen = BTreeMap::new();
    for workflow in &manifest.workflow {
        if seen.insert(workflow.file.as_str(), ()).is_some() {
            return Err(format!("{name}: {} is listed twice", workflow.file));
        }
        for (id, job) in &workflow.jobs {
            if job.why.trim().is_empty() {
                return Err(format!(
                    "{name}: {}: job `{id}` has an empty `why`",
                    workflow.file
                ));
            }
        }
    }
    Ok(manifest)
}

struct Line<'a> {
    number: usize,
    indent: usize,
    text: &'a str,
}

/// `key: value` → (`key`, `value` without quotes or a trailing comment).
fn split_key(text: &str) -> Option<(&str, String)> {
    let colon = text.find(':')?;
    let key = &text[..colon];
    if key.is_empty() || key.contains(' ') || key.starts_with(['"', '\'', '[', '{']) {
        return None;
    }
    let rest = &text[colon + 1..];
    if !rest.is_empty() && !rest.starts_with(' ') {
        return None;
    }
    Some((key, scalar(rest.trim())))
}

fn scalar(raw: &str) -> String {
    for quote in ['"', '\''] {
        if let Some(inner) = raw.strip_prefix(quote) {
            if let Some(end) = inner.find(quote) {
                return inner[..end].to_string();
            }
        }
    }
    match raw.find(" #") {
        Some(at) => raw[..at].trim_end().to_string(),
        None if raw.starts_with('#') => String::new(),
        None => raw.to_string(),
    }
}

fn is_block_scalar(value: &str) -> bool {
    let mut chars = value.chars();
    matches!(chars.next(), Some('|' | '>')) && chars.all(|c| matches!(c, '-' | '+' | '0'..='9'))
}

fn meaningful_lines(file: &str, text: &str) -> Result<Vec<(usize, usize, String)>, String> {
    let mut out = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let number = index + 1;
        let raw = raw.trim_end_matches('\r');
        let body = raw.trim_start_matches(' ');
        if body.starts_with('\t') {
            return Err(format!(
                "{file}:{number}: tab indentation is not read; indent with spaces"
            ));
        }
        if body.is_empty() || body.starts_with('#') {
            continue;
        }
        out.push((number, raw.len() - body.len(), body.trim_end().to_string()));
    }
    Ok(out)
}

enum Section {
    Other,
    On,
    Jobs,
}

/// Reads a workflow's triggers, jobs and step identities. A step is known by
/// its `name:`, or by its `uses:` when it has no name.
pub fn parse_workflow(file: &str, text: &str) -> Result<WorkflowSurface, String> {
    let owned = meaningful_lines(file, text)?;
    let lines: Vec<Line> = owned
        .iter()
        .map(|(number, indent, text)| Line {
            number: *number,
            indent: *indent,
            text,
        })
        .collect();
    let fail = |line: &Line, what: &str| format!("{file}:{}: {what}: `{}`", line.number, line.text);

    let mut surface = WorkflowSurface::default();
    let mut section = Section::Other;
    let mut saw_on = false;
    let mut saw_jobs = false;
    let mut job: Option<String> = None;
    let mut in_steps = false;
    let mut job_has_key = false;
    let mut step: Option<(usize, Option<String>, Option<String>)> = None;
    let mut block_above: Option<usize> = None;

    let finish_step = |surface: &mut WorkflowSurface,
                       job: &Option<String>,
                       step: &mut Option<(usize, Option<String>, Option<String>)>|
     -> Result<(), String> {
        if let Some((number, name, uses)) = step.take() {
            let id = name.or(uses).ok_or_else(|| {
                format!("{file}:{number}: a step needs a `name:` (or a `uses:`) to be listed")
            })?;
            let job = job.as_ref().expect("a step is only read inside a job");
            surface.jobs.get_mut(job).expect("job registered").push(id);
        }
        Ok(())
    };

    for line in &lines {
        if let Some(limit) = block_above {
            if line.indent > limit {
                continue;
            }
            block_above = None;
        }
        let (dash, content, content_indent) = match line.text.strip_prefix("- ") {
            Some(rest) => (true, rest.trim_start(), line.indent + 2),
            None if line.text == "-" => return Err(fail(line, "an empty `-` item is not read")),
            None => (false, line.text, line.indent),
        };
        let key = split_key(content);
        if let Some((_, value)) = &key {
            if is_block_scalar(value) {
                block_above = Some(content_indent);
            }
        }

        if line.indent == 0 {
            finish_step(&mut surface, &job, &mut step)?;
            in_steps = false;
            job = None;
            let (name, value) = key.ok_or_else(|| fail(line, "not a top-level key"))?;
            if dash {
                return Err(fail(line, "a top-level list is not a workflow"));
            }
            if !TOP_LEVEL_KEYS.contains(&name) {
                return Err(fail(line, "unknown top-level key"));
            }
            section = match name {
                "on" => {
                    if !value.is_empty() {
                        return Err(fail(
                            line,
                            "write `on:` in block form, one trigger per line",
                        ));
                    }
                    saw_on = true;
                    Section::On
                }
                "jobs" => {
                    if !value.is_empty() {
                        return Err(fail(line, "write `jobs:` in block form"));
                    }
                    saw_jobs = true;
                    Section::Jobs
                }
                _ => Section::Other,
            };
            continue;
        }

        match section {
            Section::Other => {}
            Section::On => {
                if line.indent == 2 {
                    let (name, _) = key
                        .filter(|_| !dash)
                        .ok_or_else(|| fail(line, "a trigger must be a `name:` key"))?;
                    if surface.triggers.iter().any(|t| t == name) {
                        return Err(fail(line, "trigger listed twice"));
                    }
                    surface.triggers.push(name.to_string());
                } else if line.indent < 2 || surface.triggers.is_empty() {
                    return Err(fail(line, "indent triggers by two spaces under `on:`"));
                }
            }
            Section::Jobs => {
                if line.indent == 2 {
                    finish_step(&mut surface, &job, &mut step)?;
                    in_steps = false;
                    let (name, value) = key
                        .filter(|_| !dash)
                        .ok_or_else(|| fail(line, "a job must be an `id:` key"))?;
                    if !value.is_empty() {
                        return Err(fail(line, "a job must be a block"));
                    }
                    if surface.jobs.insert(name.to_string(), Vec::new()).is_some() {
                        return Err(fail(line, "job listed twice"));
                    }
                    job = Some(name.to_string());
                    job_has_key = false;
                } else if line.indent < 2 {
                    return Err(fail(line, "unexpected indentation under `jobs:`"));
                } else if job.is_none() {
                    return Err(fail(line, "indented line outside a job"));
                } else if line.indent == 4 {
                    finish_step(&mut surface, &job, &mut step)?;
                    if dash {
                        return Err(fail(line, "indent a job's list items under their key"));
                    }
                    let (name, value) =
                        key.ok_or_else(|| fail(line, "a job's body must be `key:` lines"))?;
                    job_has_key = true;
                    in_steps = name == "steps";
                    if in_steps && !value.is_empty() {
                        return Err(fail(line, "write `steps:` in block form"));
                    }
                } else if !job_has_key {
                    return Err(fail(line, "indent a job's body by four spaces"));
                } else if in_steps {
                    if line.indent != 6 && step.is_none() {
                        return Err(fail(line, "indent steps by six spaces under `steps:`"));
                    }
                    if line.indent == 6 {
                        if !dash {
                            return Err(fail(line, "a step must start with `- ` under `steps:`"));
                        }
                        finish_step(&mut surface, &job, &mut step)?;
                        step = Some((line.number, None, None));
                    } else if line.indent == 8 && dash {
                        return Err(fail(line, "a list directly inside a step is not read"));
                    }
                    if (line.indent == 6 && dash) || (line.indent == 8 && !dash) {
                        let (name, value) =
                            key.ok_or_else(|| fail(line, "a step's body must be `key:` lines"))?;
                        let current = step
                            .as_mut()
                            .ok_or_else(|| fail(line, "step key outside a step"))?;
                        match name {
                            "name" => current.1 = Some(value),
                            "uses" => current.2 = Some(value),
                            _ => {}
                        }
                    } else if line.indent == 7 || line.indent == 5 {
                        return Err(fail(line, "unexpected indentation inside `steps:`"));
                    }
                }
            }
        }
    }
    finish_step(&mut surface, &job, &mut step)?;
    if !saw_on {
        return Err(format!("{file}: no `on:` block"));
    }
    if !saw_jobs {
        return Err(format!("{file}: no `jobs:` block"));
    }
    Ok(surface)
}

/// Every `.yml`/`.yaml` under `dir`, keyed by file name. `shown` prefixes the
/// file names in errors.
pub fn scan_workflows(
    dir: &Path,
    shown: &str,
) -> Result<BTreeMap<String, WorkflowSurface>, Vec<String>> {
    let entries = fs::read_dir(dir).map_err(|e| vec![format!("{}: {e}", dir.display())])?;
    let mut files: Vec<String> = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| vec![format!("{}: {e}", dir.display())])?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".yml") || name.ends_with(".yaml") {
            files.push(name);
        }
    }
    files.sort();
    let mut out = BTreeMap::new();
    let mut errors = Vec::new();
    for name in files {
        let shown = format!("{shown}/{name}");
        match fs::read_to_string(dir.join(&name)) {
            Ok(text) => match parse_workflow(&shown, &text) {
                Ok(surface) => {
                    out.insert(name, surface);
                }
                Err(e) => errors.push(e),
            },
            Err(e) => errors.push(format!("{shown}: {e}")),
        }
    }
    if errors.is_empty() {
        Ok(out)
    } else {
        Err(errors)
    }
}

fn counts(items: &[String]) -> BTreeMap<&str, usize> {
    let mut map = BTreeMap::new();
    for item in items {
        *map.entry(item.as_str()).or_insert(0) += 1;
    }
    map
}

/// Each item the workflows run without a reason, and each listed item they no
/// longer run.
pub fn compare(actual: &BTreeMap<String, WorkflowSurface>, manifest: &Manifest) -> Vec<String> {
    let mut problems = Vec::new();
    let listed: BTreeMap<&str, &ManifestWorkflow> = manifest
        .workflow
        .iter()
        .map(|w| (w.file.as_str(), w))
        .collect();

    for (file, surface) in actual {
        let Some(entry) = listed.get(file.as_str()) else {
            problems.push(format!("{file}: workflow is not listed"));
            continue;
        };
        for trigger in &surface.triggers {
            if !entry.triggers.contains_key(trigger) {
                problems.push(format!("{file}: trigger `{trigger}` is not listed"));
            }
        }
        for trigger in entry.triggers.keys() {
            if !surface.triggers.contains(trigger) {
                problems.push(format!(
                    "{file}: listed trigger `{trigger}` no longer exists"
                ));
            }
        }
        for (job, steps) in &surface.jobs {
            let Some(listed_job) = entry.jobs.get(job) else {
                problems.push(format!("{file}: job `{job}` is not listed"));
                continue;
            };
            let have = counts(steps);
            let want = counts(&listed_job.steps);
            for (step, n) in &have {
                let m = want.get(step).copied().unwrap_or(0);
                if *n > m {
                    problems.push(format!("{file}: job `{job}`: step `{step}` is not listed"));
                }
            }
            for (step, m) in &want {
                let n = have.get(step).copied().unwrap_or(0);
                if *m > n {
                    problems.push(format!(
                        "{file}: job `{job}`: listed step `{step}` no longer exists"
                    ));
                }
            }
        }
        for job in entry.jobs.keys() {
            if !surface.jobs.contains_key(job) {
                problems.push(format!("{file}: listed job `{job}` no longer exists"));
            }
        }
    }
    for file in listed.keys() {
        if !actual.contains_key(*file) {
            problems.push(format!("{file}: listed workflow no longer exists"));
        }
    }
    problems
}

pub struct Summary {
    pub workflows: usize,
    pub triggers: usize,
    pub jobs: usize,
    pub steps: usize,
}

/// Reads the workflows and the manifest under `repo_root` and compares them.
pub fn check(repo_root: &Path, layout: &Layout) -> Result<Summary, Vec<String>> {
    let actual = scan_workflows(&repo_root.join(&layout.workflows), &layout.workflows)?;
    let text = fs::read_to_string(repo_root.join(&layout.manifest))
        .map_err(|e| vec![format!("{}: {e}", layout.manifest)])?;
    let manifest = parse_manifest(&layout.manifest, &text).map_err(|e| vec![e])?;
    let problems = compare(&actual, &manifest);
    if !problems.is_empty() {
        let mut problems = problems;
        problems.push(layout.policy.clone());
        return Err(problems);
    }
    Ok(Summary {
        workflows: actual.len(),
        triggers: actual.values().map(|w| w.triggers.len()).sum(),
        jobs: actual.values().map(|w| w.jobs.len()).sum(),
        steps: actual
            .values()
            .flat_map(|w| w.jobs.values())
            .map(Vec::len)
            .sum(),
    })
}

fn toml_string(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The manifest the workflows would need, with `REASON` and `WHY` left for a
/// person to fill. `REASON` does not parse, so an unfilled entry cannot pass.
pub fn render_skeleton(actual: &BTreeMap<String, WorkflowSurface>) -> String {
    let mut out = String::new();
    for (file, surface) in actual {
        out.push_str(&format!("[[workflow]]\nfile = {}\n", toml_string(file)));
        let triggers: Vec<String> = surface
            .triggers
            .iter()
            .map(|t| format!("{t} = \"REASON\""))
            .collect();
        out.push_str(&format!("triggers = {{ {} }}\n\n", triggers.join(", ")));
        for (job, steps) in &surface.jobs {
            out.push_str(&format!(
                "[workflow.jobs.{}]\nreason = \"REASON\"\nwhy = \"WHY\"\nsteps = [\n",
                toml_string(job)
            ));
            for step in steps {
                out.push_str(&format!("  {},\n", toml_string(step)));
            }
            out.push_str("]\n\n");
        }
    }
    out
}
