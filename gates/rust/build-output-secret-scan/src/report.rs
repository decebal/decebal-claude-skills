//! Runs a scan and writes the job log. Every line names files and secrets;
//! none carries a value.

use std::io::{self, Write};
use std::path::PathBuf;

use crate::patterns::{SearchSet, WINDOW};
use crate::scan::{Found, Scanner};

const MAX_LISTED: usize = 50;

/// The scan found nothing and read everything.
pub const CLEAN: u8 = 0;
/// A secret was found, or a path could not be read.
pub const FAILED: u8 = 1;
/// The scan could not run.
pub const UNUSABLE: u8 = 2;

/// `names` is the whitespace-separated SECRET_NAMES list, `lookup` returns a
/// variable's value, `dirs` are searched recursively and `chunk` is the read
/// size. Returns the process exit code.
pub fn run(
    names: &str,
    lookup: impl Fn(&str) -> Option<Vec<u8>>,
    dirs: &[PathBuf],
    chunk: usize,
    out: &mut impl Write,
) -> io::Result<u8> {
    let named = names
        .split_whitespace()
        .map(|name| (name.to_string(), lookup(name).unwrap_or_default()))
        .collect();
    let (set, notes) = SearchSet::new(named);
    for note in notes {
        writeln!(out, "{note}")?;
    }

    let mut existing = Vec::new();
    for dir in dirs {
        if dir.is_dir() {
            writeln!(out, "Scanning {}", dir.display())?;
            existing.push(dir.clone());
        } else {
            writeln!(out, "{}: does not exist, not scanned", dir.display())?;
        }
    }

    if set.secrets.is_empty() {
        writeln!(
            out,
            "No secret has a searchable value, so there is nothing to look for."
        )?;
        return Ok(CLEAN);
    }
    if existing.is_empty() {
        writeln!(
            out,
            "None of the directories exist, so there is nothing to scan."
        )?;
        return Ok(CLEAN);
    }

    let Ok(scanner) = Scanner::new(&set, chunk) else {
        writeln!(
            out,
            "::error title=Secret scan failed::Could not build the search pattern."
        )?;
        return Ok(UNUSABLE);
    };
    let scan = scanner.scan(&existing);

    if !scan.hits.is_empty() {
        for (listed, hit) in scan.hits.iter().enumerate() {
            if listed == MAX_LISTED {
                writeln!(
                    out,
                    "::error title=Secret in build output::{} more finding(s) not listed.",
                    scan.hits.len() - listed
                )?;
                break;
            }
            let what = match hit.found {
                Found::Value => format!("the value of {}", hit.secret),
                Found::Lines { found, of } => format!("{found} of {of} lines of {}", hit.secret),
                Found::LineStart => format!(
                    "the first {WINDOW} characters of a line of {}, which other values of the same kind can share",
                    hit.secret
                ),
            };
            writeln!(
                out,
                "::error title=Secret in build output::{} contains {what}",
                hit.path.display()
            )?;
        }
        writeln!(
            out,
            "::error title=Secret in build output::{} of {} file(s) contain a secret. Failing the job so rust-cache does not save them. Look for a build script, env! or option_env! that reads the named variable.",
            scan.files_with_hits(),
            scan.files
        )?;
        return Ok(FAILED);
    }

    if !scan.unreadable.is_empty() {
        for path in scan.unreadable.iter().take(MAX_LISTED) {
            writeln!(out, "Could not read: {path}")?;
        }
        writeln!(
            out,
            "::error title=Secret scan incomplete::{} path(s) could not be read, so the build output is not known to be free of secrets.",
            scan.unreadable.len()
        )?;
        return Ok(FAILED);
    }

    let scanned: Vec<String> = existing.iter().map(|d| d.display().to_string()).collect();
    writeln!(
        out,
        "No secret value found in {} file(s) under: {}",
        scan.files,
        scanned.join(" ")
    )?;
    Ok(CLEAN)
}
