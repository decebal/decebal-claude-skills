//! Deterministic raw-byte budgets for built web JavaScript and CSS assets.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub javascript_bytes: u64,
    pub css_bytes: u64,
    pub largest_javascript_bytes: u64,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Measurement {
    pub javascript_bytes: u64,
    pub css_bytes: u64,
    pub largest_javascript_bytes: u64,
    pub largest_javascript_path: Option<PathBuf>,
}

impl Measurement {
    #[must_use]
    pub fn overages(&self, limits: Limits) -> Vec<String> {
        let mut errors = Vec::new();
        if self.javascript_bytes > limits.javascript_bytes {
            errors.push(format!(
                "JavaScript total is {} KiB; budget is {} KiB",
                as_kib(self.javascript_bytes),
                as_kib(limits.javascript_bytes)
            ));
        }
        if self.css_bytes > limits.css_bytes {
            errors.push(format!(
                "CSS total is {} KiB; budget is {} KiB",
                as_kib(self.css_bytes),
                as_kib(limits.css_bytes)
            ));
        }
        if self.largest_javascript_bytes > limits.largest_javascript_bytes {
            let path = self
                .largest_javascript_path
                .as_deref()
                .map_or_else(|| "unknown".to_owned(), |value| value.display().to_string());
            errors.push(format!(
                "largest JavaScript asset ({path}) is {} KiB; budget is {} KiB",
                as_kib(self.largest_javascript_bytes),
                as_kib(limits.largest_javascript_bytes)
            ));
        }
        errors
    }
}

pub fn measure(root: &Path) -> io::Result<Measurement> {
    let mut measurement = Measurement::default();
    visit(root, &mut measurement)?;
    Ok(measurement)
}

fn visit(path: &Path, measurement: &mut Measurement) -> io::Result<()> {
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let entry_path = entry.path();
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            visit(&entry_path, measurement)?;
            continue;
        }
        if !file_type.is_file() {
            continue;
        }

        let bytes = entry.metadata()?.len();
        match entry_path
            .extension()
            .and_then(|extension| extension.to_str())
        {
            Some("js") => {
                measurement.javascript_bytes += bytes;
                if bytes > measurement.largest_javascript_bytes {
                    measurement.largest_javascript_bytes = bytes;
                    measurement.largest_javascript_path = Some(entry_path);
                }
            }
            Some("css") => measurement.css_bytes += bytes,
            _ => {}
        }
    }
    Ok(())
}

#[must_use]
pub fn as_kib(bytes: u64) -> u64 {
    bytes.div_ceil(1024)
}
