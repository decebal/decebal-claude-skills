use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use gates_config::Config;
use web_bundle_budget::{as_kib, measure, Limits};

struct Budget {
    dist: PathBuf,
    limits: Limits,
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let budget = match budget(&args) {
        Ok(budget) => budget,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    let measurement = match measure(&budget.dist) {
        Ok(measurement) => measurement,
        Err(error) => {
            eprintln!("Could not measure {}: {error}", budget.dist.display());
            return ExitCode::from(2);
        }
    };

    println!(
        "Web assets: {} KiB JavaScript, {} KiB CSS, {} KiB largest JavaScript asset",
        as_kib(measurement.javascript_bytes),
        as_kib(measurement.css_bytes),
        as_kib(measurement.largest_javascript_bytes)
    );
    let overages = measurement.overages(budget.limits);
    if overages.is_empty() {
        return ExitCode::SUCCESS;
    }
    for overage in overages {
        eprintln!("Bundle budget exceeded: {overage}");
    }
    ExitCode::FAILURE
}

/// Positional arguments, or `[web-bundle-budget]` in the config file.
fn budget(args: &[String]) -> Result<Budget, String> {
    match args {
        [dist, js, css, largest] => Ok(Budget {
            dist: dist.into(),
            limits: Limits {
                javascript_bytes: kib(js, "max JavaScript KiB")?,
                css_bytes: kib(css, "max CSS KiB")?,
                largest_javascript_bytes: kib(largest, "max largest JavaScript asset KiB")?,
            },
        }),
        [] => from_config("gates.toml"),
        [flag, path] if flag == "--config" => from_config(path),
        _ => Err(usage()),
    }
}

fn from_config(path: &str) -> Result<Budget, String> {
    let config = Config::read(path)
        .map_err(|e| format!("{path}: {e}"))?
        .ok_or_else(|| format!("{path}: not found\n{}", usage()))?;
    let key = |k: &str| {
        config
            .string(&format!("web-bundle-budget.{k}"))
            .ok_or_else(|| format!("{path}: [web-bundle-budget] {k} is required"))
    };
    Ok(Budget {
        dist: key("dist")?.into(),
        limits: Limits {
            javascript_bytes: kib(key("max_js_kib")?, "max_js_kib")?,
            css_bytes: kib(key("max_css_kib")?, "max_css_kib")?,
            largest_javascript_bytes: kib(key("max_largest_js_kib")?, "max_largest_js_kib")?,
        },
    })
}

fn kib(value: &str, label: &str) -> Result<u64, String> {
    value
        .parse::<u64>()
        .map(|kib| kib * 1024)
        .map_err(|_| format!("{label} must be a positive integer in KiB\n{}", usage()))
}

fn usage() -> String {
    "Usage: web-bundle-budget [--config gates.toml]\n       \
     web-bundle-budget <dist> <max-js-kib> <max-css-kib> <max-largest-js-kib>"
        .to_owned()
}
