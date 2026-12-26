//! Sensitive-path matching for `collect` (ADR 0001 § Bringing the work back,
//! step 3).

/// Glob over `/`-separated paths: `**` matches any number of segments, `*`
/// any run of characters within one segment.
pub fn glob(pattern: &str, path: &str) -> bool {
    let p: Vec<&str> = pattern.split('/').collect();
    let s: Vec<&str> = path.split('/').collect();
    segs(&p, &s)
}

fn segs(p: &[&str], s: &[&str]) -> bool {
    match p.split_first() {
        None => s.is_empty(),
        Some((&"**", rest)) => (0..=s.len()).any(|i| segs(rest, &s[i..])),
        Some((head, rest)) => {
            !s.is_empty() && seg(head.as_bytes(), s[0].as_bytes()) && segs(rest, &s[1..])
        }
    }
}

fn seg(p: &[u8], s: &[u8]) -> bool {
    match p.split_first() {
        None => s.is_empty(),
        Some((b'*', rest)) => (0..=s.len()).any(|i| seg(rest, &s[i..])),
        Some((c, rest)) => s.first() == Some(c) && seg(rest, &s[1..]),
    }
}

pub fn by_pattern(path: &str, patterns: &[String]) -> bool {
    patterns.iter().any(|p| glob(p, path))
}

/// Whether a full-context `git diff` of a `Cargo.toml` changes a `build`,
/// `build-dependencies`, `[patch]` or proc-macro entry.
pub fn cargo_toml_diff_is_sensitive(diff: &str) -> bool {
    let mut section = String::new();
    for line in diff.lines() {
        if line.starts_with("+++") || line.starts_with("---") || line.starts_with("@@") {
            continue;
        }
        let (changed, body) = match line.split_at_checked(1) {
            Some(("+", b)) | Some(("-", b)) => (true, b),
            Some((" ", b)) => (false, b),
            _ => continue,
        };
        let trimmed = body.trim();
        if trimmed.starts_with('[') {
            section = trimmed.to_ascii_lowercase();
        }
        if !changed {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if section.contains("build-dependencies")
            || section.starts_with("[patch")
            || lower.contains("build")
            || lower.contains("proc-macro")
            || lower.contains("proc_macro")
            || lower.starts_with("[patch")
        {
            return true;
        }
    }
    false
}
