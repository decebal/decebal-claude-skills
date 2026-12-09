//! pending-button-check — a clicked action shows its wait on its own button.
//!
//! `<Button disabled={saving}>{saving ? "Saving…" : "Save"}</Button>` relabels
//! and greys out, but draws no spinner and sets no `aria-busy`. `Button`'s
//! `loading` prop does all three and also disables, so the pattern is always
//! a missing `loading={saving}`.
//!
//! Run from the repo root: `pending-button-check [--config gates.toml]`, with
//! the `.svelte` trees under `[pending-button] roots`.
//! Exit code 1 on any violation, 2 when the sources cannot be read or no
//! `.svelte` file was found.

mod scan;

#[cfg(test)]
mod scan_tests;

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use gates_config::Config;

const USAGE: &str = "usage: pending-button-check [--config gates.toml]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let config_path = match args.as_slice() {
        [] => "gates.toml".to_owned(),
        [flag, path] if flag == "--config" => path.clone(),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let roots = match Config::read(&config_path) {
        Ok(Some(config)) => config.list("pending-button.roots").unwrap_or_default(),
        Ok(None) => Vec::new(),
        Err(e) => {
            eprintln!("pending-button-check: {config_path}: {e}");
            return ExitCode::from(2);
        }
    };
    if roots.is_empty() {
        eprintln!("pending-button-check: {config_path} names no [pending-button] roots");
        return ExitCode::from(2);
    }

    let root = PathBuf::from(".");
    let mut files = Vec::new();
    for dir in &roots {
        if let Err(why) = scan::svelte_files(&root.join(dir), &mut files) {
            eprintln!("pending-button-check: cannot read {dir}: {why}");
            return ExitCode::from(2);
        }
    }
    files.sort();
    if files.is_empty() {
        eprintln!(
            "pending-button-check: no .svelte file under {}",
            roots.join(", ")
        );
        return ExitCode::from(2);
    }

    let mut count = 0;
    for file in &files {
        let Ok(src) = fs::read_to_string(file) else {
            eprintln!("pending-button-check: cannot read {}", file.display());
            return ExitCode::from(2);
        };
        let shown = file.strip_prefix(&root).unwrap_or(file).display();
        for v in scan::scan_source(&src) {
            eprintln!(
                "{shown}:{}: control relabels on `{}` but only disables. \
                 Pass loading={{{}}} so the wait shows as a spinner on the button.",
                v.line, v.flag, v.flag
            );
            count += 1;
        }
    }

    if count > 0 {
        eprintln!("pending-button-check: {count} button(s) show a wait with no spinner");
        return ExitCode::from(1);
    }
    println!(
        "pending-button-check: {} .svelte files, every pending button passes `loading`",
        files.len()
    );
    ExitCode::SUCCESS
}
