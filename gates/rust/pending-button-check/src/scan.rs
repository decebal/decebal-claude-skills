//! Finds `<Button>`s and `<TextLink>`s whose label switches on a flag the tag
//! passes only to `disabled`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// A control that shows its wait as a relabel with no spinner.
#[derive(Debug, PartialEq, Eq)]
pub struct Violation {
    pub line: usize,
    pub flag: String,
}

const TAGS: [(&str, &str); 2] = [("<Button", "</Button>"), ("<TextLink", "</TextLink>")];

pub fn scan_source(src: &str) -> Vec<Violation> {
    let mut found: Vec<Violation> = TAGS
        .iter()
        .flat_map(|(open, close)| scan_tag(src, open, close))
        .collect();
    found.sort_by_key(|violation| violation.line);
    found
}

fn scan_tag(src: &str, open: &str, close: &str) -> Vec<Violation> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(offset) = src[from..].find(open) {
        let start = from + offset;
        from = start + open.len();
        if !src[from..].starts_with(|c: char| c.is_whitespace() || c == '>') {
            continue;
        }
        let Some(end) = tag_end(src, start) else {
            continue;
        };
        let tag = &src[start..end];
        if has_loading(tag) {
            continue;
        }
        let Some(disabled) = attr_expr(tag, "disabled") else {
            continue;
        };
        let Some(close_at) = src[end..].find(close) else {
            continue;
        };
        let body = src[end + 1..end + close_at].trim_start();
        let flag = split_or(&disabled).into_iter().find(|flag| {
            !flag.is_empty()
                && (body.starts_with(&format!("{{{flag} ?"))
                    || body.starts_with(&format!("{{#if {flag}}}")))
        });
        if let Some(flag) = flag {
            let line = src[..start].matches('\n').count() + 1;
            found.push(Violation { line, flag });
        }
    }
    found
}

/// Every `.svelte` file under `root`, skipping build output and dependencies.
pub fn svelte_files(root: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(root)? {
        let path = entry?.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.is_dir() {
            if name.starts_with('.') || matches!(name, "node_modules" | "dist" | "build" | "target")
            {
                continue;
            }
            svelte_files(&path, out)?;
        } else if name.ends_with(".svelte") {
            out.push(path);
        }
    }
    Ok(())
}

/// Index of the `>` closing the tag that opens at `start`, skipping any inside
/// `{…}` expressions, where arrow functions put them.
fn tag_end(src: &str, start: usize) -> Option<usize> {
    let mut depth = 0i32;
    for (i, b) in src.bytes().enumerate().skip(start) {
        match b {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            b'>' if depth == 0 => return Some(i),
            _ => {}
        }
    }
    None
}

fn has_loading(tag: &str) -> bool {
    let shorthand = tag
        .match_indices("{loading}")
        .any(|(i, _)| tag[..i].ends_with(char::is_whitespace));
    shorthand || attr_expr(tag, "loading").is_some()
}

fn attr_expr(tag: &str, name: &str) -> Option<String> {
    let key = format!("{name}={{");
    let at = tag
        .match_indices(&key)
        .find(|(i, _)| tag[..*i].ends_with(char::is_whitespace))?
        .0;
    let open = at + key.len();
    let mut depth = 1i32;
    for (i, c) in tag[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(tag[open..open + i].to_string());
                }
            }
            _ => {}
        }
    }
    None
}

/// Split on `||` outside brackets and string literals.
fn split_or(expr: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut chars = expr.chars().peekable();
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            current.push(c);
            if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' | '`' => quote = Some(c),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            '|' if depth == 0 && chars.peek() == Some(&'|') => {
                chars.next();
                parts.push(current.trim().to_string());
                current.clear();
                continue;
            }
            _ => {}
        }
        current.push(c);
    }
    parts.push(current.trim().to_string());
    parts
}
