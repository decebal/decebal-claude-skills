//! Relative link targets in Markdown and HTML, and where they resolve.
//!
//! Code is skipped: a fenced block or an inline code span often shows a link
//! as an example (`<link href="fonts.css">`), and checking it reports a file
//! nobody meant to point at.

use std::path::{Component, Path, PathBuf};

/// Every `](target)` and `href="target"` outside code, with its 1-based line.
pub fn targets(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut fenced = false;
    for (n, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let prose = strip_code_spans(line);
        for (open, close) in [("](", ')'), ("href=\"", '"')] {
            let mut rest = prose.as_str();
            while let Some(i) = rest.find(open) {
                let tail = &rest[i + open.len()..];
                let Some(end) = tail.find(close) else { break };
                let raw = tail[..end].split_whitespace().next().unwrap_or("");
                let raw = raw.trim_start_matches('<').trim_end_matches('>');
                if !raw.is_empty() {
                    out.push((n + 1, raw.to_string()));
                }
                rest = &tail[end..];
            }
        }
    }
    out
}

fn strip_code_spans(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_code = false;
    for c in line.chars() {
        if c == '`' {
            in_code = !in_code;
        } else if !in_code {
            out.push(c);
        }
    }
    out
}

/// The repo path `target` points at from `file`, or `None` for anything that
/// is not a relative file link (a URL, an anchor, a template).
pub fn resolve(file: &str, target: &str) -> Option<String> {
    if target.contains("://")
        || target.starts_with('#')
        || target.starts_with("mailto:")
        || target.starts_with("data:")
        || target.starts_with("tel:")
        || target.contains("{{")
    {
        return None;
    }
    let path = target.split(['#', '?']).next().unwrap_or("");
    if path.is_empty() {
        return None;
    }
    let path = path.replace("%20", " ");
    let joined = match path.strip_prefix('/') {
        Some(rooted) => PathBuf::from(rooted),
        None => Path::new(file).parent().unwrap_or(Path::new("")).join(path),
    };
    let mut parts: Vec<String> = Vec::new();
    for c in joined.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                parts.pop()?;
            }
            Component::Normal(s) => parts.push(s.to_string_lossy().into_owned()),
            _ => return None,
        }
    }
    Some(parts.join("/"))
}

#[cfg(test)]
#[path = "links_tests.rs"]
mod links_tests;
