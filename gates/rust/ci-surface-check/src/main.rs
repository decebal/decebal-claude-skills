use std::path::PathBuf;
use std::process::ExitCode;

use ci_surface_check::{check, render_skeleton, scan_workflows, Layout};
use gates_config::Config;

const USAGE: &str =
    "usage: ci-surface-check [--config gates.toml] [--repo-root <dir>] [--print-skeleton]";

fn main() -> ExitCode {
    let mut repo_root = PathBuf::from(".");
    let mut config_path: Option<PathBuf> = None;
    let mut skeleton = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--repo-root" | "--config" => match args.next() {
                Some(value) if arg == "--repo-root" => repo_root = PathBuf::from(value),
                Some(value) => config_path = Some(PathBuf::from(value)),
                None => {
                    eprintln!("{USAGE}");
                    return ExitCode::from(2);
                }
            },
            "--print-skeleton" => skeleton = true,
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }

    let config_path = config_path.unwrap_or_else(|| repo_root.join("gates.toml"));
    let layout = match Config::read(&config_path) {
        Ok(found) => Layout::from_config(&found.unwrap_or_default()),
        Err(e) => {
            eprintln!("ci-surface-check: {}: {e}", config_path.display());
            return ExitCode::from(2);
        }
    };

    if skeleton {
        return match scan_workflows(&repo_root.join(&layout.workflows), &layout.workflows) {
            Ok(actual) => {
                print!("{}", render_skeleton(&actual));
                ExitCode::SUCCESS
            }
            Err(errors) => {
                errors
                    .iter()
                    .for_each(|e| eprintln!("ci-surface-check: {e}"));
                ExitCode::FAILURE
            }
        };
    }

    match check(&repo_root, &layout) {
        Ok(s) => {
            println!(
                "ci-surface-check: {} workflows, {} triggers, {} jobs, {} steps, each with a reason",
                s.workflows, s.triggers, s.jobs, s.steps
            );
            ExitCode::SUCCESS
        }
        Err(problems) => {
            problems
                .iter()
                .for_each(|p| eprintln!("ci-surface-check: {p}"));
            ExitCode::FAILURE
        }
    }
}
