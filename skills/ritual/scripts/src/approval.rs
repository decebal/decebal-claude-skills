//! The ritual's one gate: whether a person's approval of a design holds. An
//! approval is a `ritual-approved: <design> sha256:<hex> by <name>` line on the
//! flow's epic plus `cn approve`; this module only reads it, with the same
//! verdicts as `cos ritual check`.
//!
//! The design is read from the newer of `refs/heads/<branch>` and
//! `refs/remotes/origin/<branch>`, so a stale local branch in the main checkout
//! does not read as "changed since approval".

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::cases::sha256_hex;
use crate::proc;

/// One deadline for the whole check: every `cn` and `git` call shares it.
pub const BUDGET: Duration = Duration::from_secs(60);

/// One task as `cn list --format json --all` prints it.
#[derive(Debug, Deserialize)]
pub struct Task {
    pub id: String,
    #[serde(default)]
    pub approved: Option<bool>,
    #[serde(default)]
    pub description: Option<String>,
}

/// The `ritual-<key>: <value>` lines on an epic; the newest line of each key wins.
pub fn markers(description: &str) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for line in description.lines() {
        let Some((key, value)) = line
            .trim()
            .strip_prefix("ritual-")
            .and_then(|rest| rest.split_once(':'))
        else {
            continue;
        };
        if key.is_empty() || key.contains(char::is_whitespace) {
            continue;
        }
        found.insert(key.to_owned(), value.trim().to_owned());
    }
    found
}

/// `<design> sha256:<hex> by <name>` split into the design and its digest.
pub fn approval(value: &str) -> Option<(String, String)> {
    let mut words = value.split_whitespace();
    let design = words.next()?.to_owned();
    let sha = words.find_map(|w| w.strip_prefix("sha256:"))?.to_owned();
    Some((design, sha))
}

/// Where the design's bytes came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Ref { name: String, commit: String },
    WorkingTree,
}

impl Source {
    pub fn describe(&self) -> String {
        match self {
            Source::Ref { name, commit } => format!("{name} at {}", short(commit)),
            Source::WorkingTree => "the working tree".into(),
        }
    }
}

fn short(commit: &str) -> &str {
    &commit[..commit.len().min(12)]
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Read {
    Found {
        digest: String,
        source: Source,
    },
    /// Local and origin each hold commits the other lacks.
    Diverged {
        local: (String, Option<String>),
        remote: (String, Option<String>),
    },
    Missing(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Approved { design: String, source: Source },
    Unapproved,
    Changed { design: String, source: Source },
    MissingDesign { design: Option<String> },
    Diverged { design: String, detail: String },
}

impl Verdict {
    pub fn ok(&self) -> bool {
        matches!(self, Verdict::Approved { .. })
    }

    pub fn describe(&self) -> String {
        match self {
            Verdict::Approved { design, source } => format!(
                "approved: {design} is unchanged since approval (read from {})",
                source.describe()
            ),
            Verdict::Unapproved => "unapproved".into(),
            Verdict::Changed { design, source } => format!(
                "changed since approval: {design} (read from {})",
                source.describe()
            ),
            Verdict::MissingDesign { design: Some(d) } => format!("missing design: {d}"),
            Verdict::MissingDesign { design: None } => {
                "missing design: no ritual-approved line names one".into()
            }
            Verdict::Diverged { design, detail } => format!("diverged: {design}: {detail}"),
        }
    }
}

/// Runs commands against one repo under one shared deadline.
pub struct Ctx {
    pub repo: PathBuf,
    pub cn: PathBuf,
    pub deadline: Instant,
    log_dir: PathBuf,
    calls: usize,
}

impl Ctx {
    pub fn new(repo: PathBuf, cn: PathBuf, deadline: Instant) -> Self {
        // One directory per Ctx: Drop removes it, so two Ctx in one process must not share it.
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let log_dir = std::env::temp_dir().join(format!(
            "ritual-approval-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        Ctx {
            repo,
            cn,
            deadline,
            log_dir,
            calls: 0,
        }
    }

    /// Exit success and stdout's bytes. Stdout is read from the log file
    /// `proc::run` captured it to, since a design need not be UTF-8.
    fn run(&mut self, program: &Path, args: &[&str]) -> Result<(bool, Vec<u8>, String), String> {
        self.calls += 1;
        let label = format!("call-{}", self.calls);
        let mut cmd = Command::new(program);
        cmd.args(args).current_dir(&self.repo);
        let done = proc::run(cmd, &self.log_dir, &label, self.deadline)?;
        if done.timed_out {
            return Err(format!(
                "{} {} ran out of time",
                program.display(),
                args.join(" ")
            ));
        }
        let bytes = fs::read(self.log_dir.join(format!("{label}.stdout"))).unwrap_or_default();
        Ok((done.success(), bytes, done.stderr))
    }

    fn git(&mut self, args: &[&str]) -> Result<(bool, Vec<u8>), String> {
        let (ok, out, _) = self.run(Path::new("git"), args)?;
        Ok((ok, out))
    }

    fn rev(&mut self, reference: &str) -> Result<Option<String>, String> {
        let spec = format!("{reference}^{{commit}}");
        let (ok, out) = self.git(&["rev-parse", "--verify", "--quiet", &spec])?;
        Ok(ok.then(|| String::from_utf8_lossy(&out).trim().to_owned()))
    }

    fn contains(&mut self, newer: &str, older: &str) -> Result<bool, String> {
        Ok(self.git(&["merge-base", "--is-ancestor", older, newer])?.0)
    }

    fn show(&mut self, commit: &str, path: &str) -> Result<Option<Vec<u8>>, String> {
        let object = format!("{commit}:{path}");
        let (ok, out) = self.git(&["show", &object])?;
        Ok(ok.then_some(out))
    }

    /// The epic as `cn list --format json --all` prints it.
    pub fn epic(&mut self, id: &str) -> Result<Task, String> {
        let cn = self.cn.clone();
        let (ok, out, err) = self.run(&cn, &["list", "--format", "json", "--all"])?;
        if !ok {
            return Err(format!("cn list failed: {}", err.trim()));
        }
        let tasks: Vec<Task> = serde_json::from_slice(&out)
            .map_err(|e| format!("cn list printed something other than a JSON task list: {e}"))?;
        tasks
            .into_iter()
            .find(|t| t.id == id)
            .ok_or_else(|| format!("no task {id} in {}'s .chronis store", self.repo.display()))
    }

    /// The design as the flow holds it: the newer of the local and origin
    /// branch, else the working tree when neither ref exists.
    pub fn read_design(&mut self, branch: Option<&str>, design: &str) -> Result<Read, String> {
        let path = design.trim_start_matches("./");
        if let Some(branch) = branch {
            let local_ref = format!("refs/heads/{branch}");
            let remote_ref = format!("refs/remotes/origin/{branch}");
            let local = self.rev(&local_ref)?;
            let remote = self.rev(&remote_ref)?;
            let pick = match (local, remote) {
                (None, None) => None,
                (Some(l), None) => Some((local_ref, l)),
                (None, Some(r)) => Some((remote_ref, r)),
                (Some(l), Some(r)) => {
                    if l == r || self.contains(&l, &r)? {
                        Some((local_ref, l))
                    } else if self.contains(&r, &l)? {
                        Some((remote_ref, r))
                    } else {
                        let l_digest = self.show(&l, path)?.map(|b| sha256_hex(&b));
                        let r_digest = self.show(&r, path)?.map(|b| sha256_hex(&b));
                        return Ok(Read::Diverged {
                            local: (l, l_digest),
                            remote: (r, r_digest),
                        });
                    }
                }
            };
            if let Some((name, commit)) = pick {
                return Ok(match self.show(&commit, path)? {
                    Some(bytes) => Read::Found {
                        digest: sha256_hex(&bytes),
                        source: Source::Ref { name, commit },
                    },
                    None => Read::Missing(format!("{path} is not committed on {name}")),
                });
            }
        }
        match fs::read(self.repo.join(path)) {
            Ok(bytes) => Ok(Read::Found {
                digest: sha256_hex(&bytes),
                source: Source::WorkingTree,
            }),
            Err(e) => Ok(Read::Missing(format!(
                "reading {}: {e}",
                self.repo.join(path).display()
            ))),
        }
    }
}

impl Drop for Ctx {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.log_dir);
    }
}

fn diverged_detail(local: &(String, Option<String>), remote: &(String, Option<String>)) -> String {
    let side = |name: &str, (commit, digest): &(String, Option<String>)| {
        let digest = digest
            .as_deref()
            .map_or("not committed".to_owned(), |d| format!("sha256:{d}"));
        format!("{name} {} {digest}", short(commit))
    };
    format!(
        "{}, {}; fast-forward or rebase one onto the other",
        side("local", local),
        side("origin", remote)
    )
}

/// Whether the epic is approved and its design unchanged since.
pub fn check(ctx: &mut Ctx, epic_id: &str) -> Result<Verdict, String> {
    let epic = ctx.epic(epic_id)?;
    if !epic.approved.unwrap_or(false) {
        return Ok(Verdict::Unapproved);
    }
    let markers = markers(epic.description.as_deref().unwrap_or(""));
    let Some((design, sha)) = markers.get("approved").and_then(|v| approval(v)) else {
        return Ok(Verdict::MissingDesign { design: None });
    };
    Ok(
        match ctx.read_design(markers.get("branch").map(String::as_str), &design)? {
            Read::Missing(_) => Verdict::MissingDesign {
                design: Some(design),
            },
            Read::Diverged { local, remote } => Verdict::Diverged {
                detail: diverged_detail(&local, &remote),
                design,
            },
            Read::Found { digest, source } if digest == sha => Verdict::Approved { design, source },
            Read::Found { source, .. } => Verdict::Changed { design, source },
        },
    )
}

/// The digest `check` will compare for `design` (default: the epic's
/// `ritual-design:`), and where it was read.
pub fn digest(
    ctx: &mut Ctx,
    epic_id: &str,
    design: Option<&str>,
) -> Result<(String, String, Source), String> {
    let epic = ctx.epic(epic_id)?;
    let markers = markers(epic.description.as_deref().unwrap_or(""));
    let design = match design {
        Some(d) => d.to_owned(),
        None => markers
            .get("design")
            .cloned()
            .ok_or_else(|| format!("{epic_id} has no ritual-design line; pass --design"))?,
    };
    match ctx.read_design(markers.get("branch").map(String::as_str), &design)? {
        Read::Found { digest, source } => Ok((design, digest, source)),
        Read::Missing(why) => Err(format!("missing design: {why}")),
        Read::Diverged { local, remote } => Err(format!(
            "diverged: {design}: {}",
            diverged_detail(&local, &remote)
        )),
    }
}
