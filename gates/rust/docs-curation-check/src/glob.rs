//! Path globs: `**` crosses directories, `*` stays inside one segment, `?` is
//! one non-slash byte. Everything else matches itself.

pub fn matches(pattern: &str, path: &str) -> bool {
    go(pattern.as_bytes(), path.as_bytes())
}

fn go(pat: &[u8], path: &[u8]) -> bool {
    match pat {
        [] => path.is_empty(),
        [b'*', b'*', rest @ ..] => {
            let rest = rest.strip_prefix(b"/").unwrap_or(rest);
            rest.is_empty()
                || (0..=path.len()).any(|i| (i == 0 || path[i - 1] == b'/') && go(rest, &path[i..]))
        }
        [b'*', rest @ ..] => {
            let mut i = 0;
            loop {
                if go(rest, &path[i..]) {
                    return true;
                }
                if i == path.len() || path[i] == b'/' {
                    return false;
                }
                i += 1;
            }
        }
        [b'?', rest @ ..] => matches!(path, [c, tail @ ..] if *c != b'/' && go(rest, tail)),
        [c, rest @ ..] => matches!(path, [p, tail @ ..] if p == c && go(rest, tail)),
    }
}

pub fn any(patterns: &[String], path: &str) -> bool {
    patterns.iter().any(|p| matches(p, path))
}

#[cfg(test)]
#[path = "glob_tests.rs"]
mod glob_tests;
