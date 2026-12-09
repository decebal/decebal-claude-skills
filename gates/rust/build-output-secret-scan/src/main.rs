//! build-output-secret-scan — fails when the value of any environment variable
//! named in SECRET_NAMES appears in a file under the given directories.
//!
//! Build scripts run with the build step's whole environment, and cargo writes
//! the values of tracked environment variables into dep-info and fingerprint
//! files under target/. The release jobs run this after their build step, so a
//! secret that landed there fails the job and rust-cache's success-only post
//! step never saves it.
//!
//! Output names files and secrets, never a value. Values stay in memory.
//!
//! Run: `SECRET_NAMES="NAME ..." build-output-secret-scan DIR...`
//! Exit 0 when nothing was found, 1 when a secret was found or a path could not
//! be read, 2 when the scan could not run.

mod patterns;
mod report;
mod scan;

#[cfg(test)]
mod patterns_tests;
#[cfg(test)]
mod report_tests;

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

/// Large enough that a multi-gigabyte target/ is a few thousand reads.
const CHUNK_BYTES: usize = 64 << 20;

fn main() -> ExitCode {
    let dirs: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    if dirs.is_empty() {
        eprintln!("usage: SECRET_NAMES=\"NAME ...\" build-output-secret-scan DIR...");
        return ExitCode::from(report::UNUSABLE);
    }
    let names = std::env::var("SECRET_NAMES").unwrap_or_default();
    let lookup = |name: &str| std::env::var_os(name).map(OsString::into_encoded_bytes);
    let mut out = std::io::stdout().lock();
    match report::run(&names, lookup, &dirs, CHUNK_BYTES, &mut out) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("build-output-secret-scan: could not write the report: {error}");
            ExitCode::from(report::UNUSABLE)
        }
    }
}
