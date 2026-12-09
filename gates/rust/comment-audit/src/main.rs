//! Counts the prose that lives in Rust source instead of in `docs/`.
//!
//! Two modes. `--human [--config gates.toml] [<root>…]` prints the
//! distribution and the worst files. Without `--human` it speaks the
//! autoresearch JSONL evaluator protocol on stdin/stdout, reporting one
//! objective and the gates that stop the loop from winning by deleting
//! documentation. Roots, the block budget and the gate floors come from
//! `[comment-audit]` in the config; see `gates/gates.toml`.

mod settings;

#[cfg(test)]
mod settings_tests;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use settings::{Floors, Settings};

/// Phrases that make a comment a story about the past rather than a fact about
/// the code. Lowercased substring match; the list is the rule's "never write"
/// section made checkable.
const NARRATIVE: &[&str] = &[
    "used to ",
    "previously",
    "was wrong",
    "renamed from",
    "we decided",
    "before this",
    "no longer ",
    "the old ",
    "instead of doing",
    "did not do",
    "deliberately not",
    "this used to",
    "what it replaced",
];

#[derive(Default, Clone)]
struct Counts {
    files: usize,
    lines: usize,
    doc_lines: usize,
    plain_lines: usize,
    over_budget_lines: usize,
    narrative_lines: usize,
    block_comment_files: usize,
    inner_doc_misplaced: usize,
    undocumented_public: usize,
    blocks: BTreeMap<usize, usize>,
    worst: Vec<(usize, String)>,
}

fn main() -> std::process::ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let human_mode = args.first().map(String::as_str) == Some("--human");
    if human_mode {
        args.remove(0);
    }
    let config = match args.iter().position(|a| a == "--config") {
        Some(at) if at + 1 < args.len() => {
            let path = args.remove(at + 1);
            args.remove(at);
            Some(PathBuf::from(path))
        }
        Some(_) => {
            eprintln!("comment-audit: --config needs a value");
            return std::process::ExitCode::from(2);
        }
        None => None,
    };
    if human_mode {
        let path = config.unwrap_or_else(|| PathBuf::from("gates.toml"));
        let settings = match Settings::read(&path) {
            Ok(settings) => settings,
            Err(e) => {
                eprintln!("comment-audit: {e}");
                return std::process::ExitCode::from(2);
            }
        };
        let roots: Vec<PathBuf> = if args.is_empty() {
            settings.roots.iter().map(PathBuf::from).collect()
        } else {
            args.iter().map(PathBuf::from).collect()
        };
        let counts = audit(&roots, settings.block_budget);
        print!("{}", human(&counts, settings.block_budget));
        return std::process::ExitCode::SUCCESS;
    }
    if !args.is_empty() {
        eprintln!(
            "usage: comment-audit [--config gates.toml] | --human [--config gates.toml] [<root>…]"
        );
        return std::process::ExitCode::from(2);
    }
    if let Err(detail) = evaluate(config) {
        let escaped = detail.replace('\\', "\\\\").replace('"', "\\\"");
        println!(
            "{{\"protocol_version\":1,\"result\":{{\"status\":\"failure\",\"failure\":{{\"class\":\"reported\",\"detail\":\"{escaped}\"}}}}}}"
        );
    }
    std::process::ExitCode::SUCCESS
}

/// Read the request, audit the worktree it names, and answer with the declared
/// gates and objective. A relative `config` resolves against that worktree.
fn evaluate(config: Option<PathBuf>) -> Result<(), String> {
    let mut raw = String::new();
    io::stdin()
        .read_to_string(&mut raw)
        .map_err(|e| format!("could not read the request: {e}"))?;
    let line = raw.lines().next().unwrap_or_default();
    let worktree =
        field(line, "candidate_worktree").ok_or("request named no candidate_worktree")?;
    let evaluator_id = field(line, "evaluator_id").ok_or("request named no evaluator_id")?;
    let run_id = field(line, "run_id").ok_or("request named no run_id")?;
    let baseline = field(line, "baseline_commit").ok_or("request named no baseline_commit")?;
    let evaluated = field(line, "evaluated_commit").ok_or("request named no evaluated_commit")?;

    let root = PathBuf::from(&worktree);
    let settings = Settings::read(&root.join(config.unwrap_or_else(|| "gates.toml".into())))?;
    let Floors {
        min_files,
        min_docs_lines,
        max_undocumented_public,
        max_block_comment_files,
    } = settings.floors.clone().ok_or(
        "[comment-audit] needs min_files, min_docs_lines, max_undocumented_public \
         and max_block_comment_files for the evaluator",
    )?;
    let roots = audited_roots(&root, &settings.roots);
    if roots.is_empty() {
        return Err("the worktree holds none of the audited roots".to_string());
    }
    let counts = audit(&roots, settings.block_budget);
    let docs = docs_lines(&root.join(&settings.docs));

    // A loop that only minimised comment text would win by deleting doc
    // comments and whole files, so both are gates rather than hopes.
    let mut out = String::new();
    out.push_str("{\"protocol_version\":1,\"result\":{\"status\":\"success\",\"output\":{");
    let _ = write!(
        out,
        "\"evaluator_id\":\"{evaluator_id}\",\"run_id\":\"{run_id}\",\
         \"baseline_commit\":\"{baseline}\",\"evaluated_commit\":\"{evaluated}\","
    );
    out.push_str("\"measurements\":[");
    let _ = write!(
        out,
        "{},{},{},{},{}",
        gate(
            "files_kept",
            counts.files >= min_files,
            &format!("{} files", counts.files)
        ),
        gate(
            "docs_kept",
            docs >= min_docs_lines,
            &format!("{docs} lines under {}/", settings.docs)
        ),
        gate(
            "public_items_documented",
            counts.undocumented_public <= max_undocumented_public,
            &format!("{} undocumented public items", counts.undocumented_public)
        ),
        gate(
            "block_comments_capped",
            counts.block_comment_files <= max_block_comment_files,
            &format!("{} files use /* */", counts.block_comment_files)
        ),
        numeric(
            "prose_in_code_lines",
            (counts.over_budget_lines + counts.narrative_lines) as f64
        )
    );
    out.push_str("],\"observations\":[],\"artifacts\":[],\"warnings\":[]}}}");
    println!("{out}");
    Ok(())
}

/// Markdown and HTML lines under `docs/`.
fn docs_lines(dir: &Path) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut total = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            total += docs_lines(&path);
        } else if path.extension().is_some_and(|e| e == "md" || e == "html") {
            if let Ok(text) = fs::read_to_string(&path) {
                total += text.lines().count();
            }
        }
    }
    total
}

fn gate(name: &str, passed: bool, detail: &str) -> String {
    format!(
        "{{\"kind\":\"hard_gate\",\"name\":\"{name}\",\"outcome\":{{\"passed\":{passed},\"detail\":\"{detail}\"}}}}"
    )
}

fn numeric(name: &str, value: f64) -> String {
    format!(
        "{{\"kind\":\"numeric\",\"name\":\"{name}\",\"metric_kind\":\"objective\",\"direction\":\"minimize\",\"value\":{value}}}"
    )
}

/// The one string field `name` holds in a flat JSON object line.
fn field(line: &str, name: &str) -> Option<String> {
    let key = format!("\"{name}\":\"");
    let start = line.find(&key)? + key.len();
    let rest = &line[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

/// The configured roots that exist in `worktree`.
fn audited_roots(worktree: &Path, roots: &[String]) -> Vec<PathBuf> {
    roots
        .iter()
        .map(|root| worktree.join(root))
        .filter(|root| root.is_dir())
        .collect()
}

fn audit(roots: &[PathBuf], block_budget: usize) -> Counts {
    let mut counts = Counts::default();
    for root in roots {
        walk(root, block_budget, &mut counts);
    }
    counts.worst.sort_by_key(|worst| std::cmp::Reverse(worst.0));
    counts.worst.truncate(15);
    counts
}

fn walk(dir: &Path, block_budget: usize, counts: &mut Counts) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path.is_dir() {
            if name == "target" || name == "node_modules" || name == ".git" {
                continue;
            }
            walk(&path, block_budget, counts);
        } else if path.extension().is_some_and(|e| e == "rs") {
            if let Ok(text) = fs::read_to_string(&path) {
                file(&path, &text, block_budget, counts);
            }
        }
    }
}

/// Fold one file into the counts.
///
/// String literals are not parsed, so a `//` inside one is counted as a
/// comment. Measured against the alternative — a full lexer — the error is
/// under a tenth of a percent here, and every candidate pays it equally.
fn file(path: &Path, text: &str, block_budget: usize, counts: &mut Counts) {
    counts.files += 1;
    let mut run = 0usize;
    let mut run_kind_doc = false;
    let mut file_over = 0usize;
    let mut previous_is_doc = false;
    let mut block_comment_here = false;

    for raw in text.lines() {
        counts.lines += 1;
        let line = raw.trim_start();
        // A `/*` that does not follow a `//` on the same line opens a block
        // comment, which RFC 1574 asks Rust not to use.
        if !block_comment_here
            && line
                .find("/*")
                .is_some_and(|open| open < line.find("//").unwrap_or(usize::MAX))
        {
            block_comment_here = true;
            counts.block_comment_files += 1;
        }
        let is_doc = line.starts_with("///") || line.starts_with("//!");
        let is_plain = line.starts_with("//") && !is_doc;

        if line.starts_with("//!") && counts.lines > 0 && !previous_is_doc && run == 0 {
            // An inner doc after code has started is a module header in the
            // wrong place; RFC 1574 reserves `//!` for the top of a file.
            counts.inner_doc_misplaced += usize::from(!is_file_head(text, raw));
        }

        if is_doc || is_plain {
            if run == 0 {
                run_kind_doc = is_doc;
            }
            run += 1;
            if is_doc {
                counts.doc_lines += 1;
            } else {
                counts.plain_lines += 1;
            }
            let lowered = line.to_ascii_lowercase();
            if NARRATIVE.iter().any(|m| lowered.contains(m)) {
                counts.narrative_lines += 1;
            }
        } else {
            if run > 0 {
                *counts.blocks.entry(run).or_default() += 1;
                if run > block_budget {
                    counts.over_budget_lines += run - block_budget;
                    file_over += run - block_budget;
                }
                let _ = run_kind_doc;
            }
            run = 0;
            if is_public_item(line) && !previous_is_doc {
                counts.undocumented_public += 1;
            }
        }
        previous_is_doc = is_doc || (is_plain && previous_is_doc) || line.starts_with('#');
    }
    if run > block_budget {
        counts.over_budget_lines += run - block_budget;
        file_over += run - block_budget;
    }
    if file_over > 0 {
        counts.worst.push((file_over, path.display().to_string()));
    }
}

/// Whether this line declares a public item a reader could reach.
fn is_public_item(line: &str) -> bool {
    let decl = line.strip_prefix("pub ").unwrap_or(line);
    if !line.starts_with("pub ") {
        return false;
    }
    let decl = decl
        .strip_prefix("(crate) ")
        .or_else(|| decl.strip_prefix("(super) "))
        .unwrap_or(decl);
    decl.starts_with("fn ")
        || decl.starts_with("async fn ")
        || decl.starts_with("struct ")
        || decl.starts_with("enum ")
        || decl.starts_with("trait ")
        || decl.starts_with("const ")
        || decl.starts_with("type ")
}

/// Whether `line` sits in the file's opening comment header.
fn is_file_head(text: &str, line: &str) -> bool {
    text.lines()
        .take_while(|l| {
            let t = l.trim_start();
            t.is_empty() || t.starts_with("//")
        })
        .any(|l| l == line)
}

fn human(counts: &Counts, block_budget: usize) -> String {
    let mut out = String::new();
    let comment = counts.doc_lines + counts.plain_lines;
    let pct = |n: usize| (n as f64) * 100.0 / (counts.lines.max(1) as f64);
    let _ = writeln!(out, "files            {}", counts.files);
    let _ = writeln!(out, "lines            {}", counts.lines);
    let _ = writeln!(
        out,
        "comment lines    {comment} ({:.1}% of lines)",
        pct(comment)
    );
    let _ = writeln!(
        out,
        "  doc            {} ({:.1}%)",
        counts.doc_lines,
        pct(counts.doc_lines)
    );
    let _ = writeln!(
        out,
        "  plain          {} ({:.1}%)",
        counts.plain_lines,
        pct(counts.plain_lines)
    );
    let _ = writeln!(
        out,
        "over budget      {} lines beyond {block_budget} per block",
        counts.over_budget_lines
    );
    let _ = writeln!(out, "narrative lines  {}", counts.narrative_lines);
    let _ = writeln!(out, "undocumented pub {}", counts.undocumented_public);
    let _ = writeln!(out, "\nblock length     count   comment lines");
    let mut cumulative_over = 0usize;
    for (len, n) in counts.blocks.iter().rev() {
        if *len <= block_budget {
            continue;
        }
        cumulative_over += (len - block_budget) * n;
        if *len >= 10 || *n > 40 {
            let _ = writeln!(out, "{len:>12} {n:>7} {:>15}", len * n);
        }
    }
    let _ = writeln!(out, "\ncumulative over budget {cumulative_over}");
    let _ = writeln!(out, "\nworst files");
    for (over, path) in &counts.worst {
        let _ = writeln!(out, "{over:>6}  {path}");
    }
    out
}
