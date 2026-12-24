use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use gates_config::Config;
use pr_pipeline::args::{self, Args};
use pr_pipeline::badges::{self, Confidence, Implementation};
use pr_pipeline::board::{entry, needs_merge_check, sort, Board};
use pr_pipeline::bucket::{Bucket, Mergeable};
use pr_pipeline::lane::Lane;
use pr_pipeline::marker::{Marker, Verdict};
use pr_pipeline::render::render;
use pr_pipeline::{gh, git};

fn main() -> ExitCode {
    let raw: Vec<String> = env::args().skip(1).collect();
    let (command, args) = match args::parse(&raw) {
        Ok(parsed) => parsed,
        Err(e) => return fail(&e),
    };
    let config_path = args
        .value("config")
        .unwrap_or_else(|| "gates.toml".to_owned());
    let config = match Config::read(&config_path) {
        Ok(found) => found.unwrap_or_default(),
        Err(e) => return fail(&format!("{config_path}: {e}")),
    };
    match dispatch(&command, &args, &config) {
        Ok(code) => code,
        Err(e) => fail(&e),
    }
}

fn dispatch(command: &str, args: &Args, config: &Config) -> Result<ExitCode, String> {
    let repo = || {
        args.value("repo")
            .or_else(|| config.string("pr-pipeline.repo").map(str::to_owned))
            .ok_or_else(|| "--repo owner/name is required (or [pr-pipeline] repo)".to_owned())
    };
    let deadline = || args.number("timeout-secs", 120).map(Duration::from_secs);
    match command {
        "triage" => {
            let trunk = args
                .value("trunk")
                .or_else(|| config.string("pr-pipeline.trunk").map(str::to_owned))
                .unwrap_or_else(|| "main".to_owned());
            let opts = TriageOpts {
                base_ref: args
                    .value("base-ref")
                    .unwrap_or_else(|| format!("origin/{trunk}")),
                repo: repo()?,
                git_dir: PathBuf::from(args.value("git-dir").unwrap_or_else(|| ".".to_owned())),
                trunk,
                limit: args.number("limit", 100)?,
                authors: args.list("author"),
                no_fetch: args.flag("no-fetch"),
                deadline: deadline()?,
            };
            let out = args
                .value("out")
                .map_or_else(|| state_path("board.json"), |o| Ok(PathBuf::from(o)))?;
            Ok(run_triage(&opts, &out))
        }
        "render" => {
            let board = args
                .value("board")
                .map_or_else(|| state_path("board.json"), |b| Ok(PathBuf::from(b)))?;
            let out = args
                .value("out")
                .map_or_else(|| state_path("board.html"), |o| Ok(PathBuf::from(o)))?;
            Ok(run_render(&board, &out))
        }
        "badges" => {
            let numbers = args
                .list("pr")
                .iter()
                .map(|n| n.parse().map_err(|_| format!("--pr {n} is not a number")))
                .collect::<Result<Vec<u64>, String>>()?;
            Ok(run_badges(
                &repo()?,
                numbers,
                &args.list("author"),
                args.number("limit", 100)?,
                args.flag("dry-run"),
                deadline()?,
            ))
        }
        "marker" => {
            let need = |key: &str| {
                args.value(key)
                    .ok_or_else(|| format!("--{key} is required"))
            };
            Ok(run_marker(&need("sha")?, &need("lane")?, &need("verdict")?))
        }
        _ => Err(args::USAGE.to_owned()),
    }
}

fn run_badges(
    repo: &str,
    mut numbers: Vec<u64>,
    authors: &[String],
    limit: u32,
    dry_run: bool,
    deadline: Duration,
) -> ExitCode {
    if numbers.is_empty() {
        let prs = match gh::list(repo, limit, deadline) {
            Ok(prs) => prs,
            Err(e) => return fail(&e),
        };
        numbers = prs
            .into_iter()
            .filter(|pr| authors.is_empty() || authors.contains(&pr.author.login))
            .map(|pr| pr.number)
            .collect();
    }
    let (mut changed, mut failed) = (0, 0);
    for number in numbers {
        let pr = match gh::view(repo, number, deadline) {
            Ok(pr) => pr,
            Err(e) => {
                eprintln!("pr-pipeline: #{number}: {e}");
                failed += 1;
                continue;
            }
        };
        let latest = Marker::latest(&pr.reviews);
        let confidence = Confidence::of(latest.as_ref(), &pr.head_ref_oid);
        let implementation = Implementation::of(&pr, latest.as_ref());
        let block = badges::block(badges::head_time(&pr), &implementation, &confidence);
        let body = badges::splice(&pr.body, &block);
        if body == pr.body {
            println!("#{number}: unchanged ({confidence:?})");
            continue;
        }
        if dry_run {
            println!("#{number}: would write ({confidence:?})\n{block}");
            continue;
        }
        match gh::edit_body(repo, number, &body, deadline) {
            Ok(()) => {
                changed += 1;
                println!("#{number}: badges written ({confidence:?})");
            }
            Err(e) => {
                eprintln!("pr-pipeline: #{number}: {e}");
                failed += 1;
            }
        }
    }
    println!("{changed} updated, {failed} failed");
    if failed > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

struct TriageOpts {
    repo: String,
    git_dir: PathBuf,
    trunk: String,
    base_ref: String,
    limit: u32,
    authors: Vec<String>,
    no_fetch: bool,
    deadline: Duration,
}

fn run_triage(opts: &TriageOpts, out: &Path) -> ExitCode {
    let mut prs = match gh::list(&opts.repo, opts.limit, opts.deadline) {
        Ok(prs) => prs,
        Err(e) => return fail(&e),
    };
    if !opts.authors.is_empty() {
        prs.retain(|pr| opts.authors.contains(&pr.author.login));
    }
    for pr in &mut prs {
        match gh::commits(&opts.repo, pr.number, opts.deadline) {
            Ok(commits) => pr.commits = commits,
            Err(e) => return fail(&e),
        }
    }
    if !opts.no_fetch {
        let trunk = &opts.trunk;
        let mut refspecs = vec![format!("+refs/heads/{trunk}:refs/remotes/origin/{trunk}")];
        refspecs.extend(
            prs.iter()
                .filter(|pr| needs_merge_check(pr, trunk))
                .map(|pr| format!("refs/pull/{}/head", pr.number)),
        );
        if let Err(e) = git::fetch(&opts.git_dir, &refspecs, opts.deadline) {
            return fail(&format!("cannot fetch fresh {trunk}: {e}"));
        }
    }
    let trunk_sha = match git::rev_parse(&opts.git_dir, &opts.base_ref, opts.deadline) {
        Ok(sha) => sha,
        Err(e) => return fail(&e),
    };
    let mut entries: Vec<_> = prs
        .iter()
        .map(|pr| {
            let mergeable = if needs_merge_check(pr, &opts.trunk) {
                git::merge_tree(&opts.git_dir, &trunk_sha, &pr.head_ref_oid, opts.deadline)
            } else {
                Mergeable::Unknown {
                    reason: "not checked".to_owned(),
                }
            };
            entry(pr, &opts.trunk, mergeable)
        })
        .collect();
    sort(&mut entries);
    let board = Board {
        repo: opts.repo.clone(),
        trunk: opts.trunk.clone(),
        trunk_sha,
        entries,
    };
    if let Err(e) = write(out, &json(&board)) {
        return fail(&e);
    }
    println!(
        "{} ready, {} need review, {} need implementation, {} blocked, {} drafts -> {}",
        board.count(Bucket::Ready),
        board.count(Bucket::NeedsReview),
        board.count(Bucket::NeedsImplementation),
        board.count(Bucket::Blocked),
        board.count(Bucket::Draft),
        out.display()
    );
    ExitCode::SUCCESS
}

fn run_render(board: &Path, out: &Path) -> ExitCode {
    let parsed: Board = match fs::read(board).map(|b| serde_json::from_slice(&b)) {
        Ok(Ok(parsed)) => parsed,
        Ok(Err(e)) => return fail(&format!("{}: {e}", board.display())),
        Err(e) => return fail(&format!("{}: cannot be read: {e}", board.display())),
    };
    if let Err(e) = write(out, &render(&parsed)) {
        return fail(&e);
    }
    println!("{}", out.display());
    ExitCode::SUCCESS
}

fn run_marker(sha: &str, lane: &str, verdict: &str) -> ExitCode {
    let Some(parsed_lane @ (Lane::Code | Lane::Docs)) = Lane::parse(lane) else {
        return fail(&format!("lane must be code or docs, not {lane:?}"));
    };
    let Some(parsed_verdict) = Verdict::parse(verdict) else {
        return fail(&format!("unknown verdict {verdict:?}"));
    };
    let marker = Marker {
        sha: sha.to_owned(),
        lane: parsed_lane,
        verdict: parsed_verdict,
    };
    if Marker::parse(&marker.to_string()).as_ref() != Some(&marker) {
        return fail(&format!("sha must be 7 to 64 hex characters, not {sha:?}"));
    }
    println!("{marker}");
    ExitCode::SUCCESS
}

fn state_path(file: &str) -> Result<PathBuf, String> {
    let home = env::var_os("HOME").ok_or("HOME is not set; pass --out")?;
    Ok(PathBuf::from(home)
        .join(".local/state/pr-pipeline")
        .join(file))
}

fn json(board: &Board) -> String {
    let mut s = serde_json::to_string_pretty(board).unwrap_or_default();
    s.push('\n');
    s
}

fn write(out: &Path, contents: &str) -> Result<(), String> {
    if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    fs::write(out, contents).map_err(|e| format!("{}: cannot write: {e}", out.display()))
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("pr-pipeline: {msg}");
    ExitCode::from(2)
}
