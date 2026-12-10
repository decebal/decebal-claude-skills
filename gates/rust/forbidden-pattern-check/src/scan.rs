//! The scan. Takes file CONTENT, so it is testable without a filesystem.

use regex::Regex;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub path: String,
    pub line: usize,
    pub text: String,
}

/// One `[forbidden.<name>]` table, resolved.
pub struct Rule {
    pub name: String,
    /// Directory prefixes to scan. Empty means "every tracked file".
    pub roots: Vec<String>,
    /// Exact paths to scan, instead of or alongside `roots`.
    pub files: Vec<String>,
    /// Extensions to read. Empty means "any extension".
    pub extensions: Vec<String>,
    pub patterns: Vec<Regex>,
    /// The files a construct is defined in, when the rule says it belongs nowhere else.
    pub home: Vec<String>,
    /// A line matching any of these is the sanctioned form of the construct.
    pub except: Vec<Regex>,
    /// Read comment lines too. Off by default: a doc comment naming the banned
    /// symbol is usually explaining the ban.
    pub include_comments: bool,
    /// Skip test files. Off by default, because a ban on a credential API or a
    /// crypto primitive means it in tests too. Turn it on for a rule about
    /// LAYERING, where a fixture writing a temp file is not the breach the rule
    /// is looking for.
    pub skip_tests: bool,
    /// Join a Rust `use` statement spread over several lines into one before
    /// matching, reported at its first line.
    pub join_use_statements: bool,
    pub why: String,
}

impl Rule {
    pub fn selects(&self, path: &str) -> bool {
        if self.home.iter().any(|a| a == path) {
            return false;
        }
        if self.skip_tests && is_test_file(path) {
            return false;
        }
        if !self.extensions.is_empty() && !has_extension(path, &self.extensions) {
            return false;
        }
        if self.files.iter().any(|f| f == path) {
            return true;
        }
        if !self.files.is_empty() && self.roots.is_empty() {
            return false;
        }
        self.roots.is_empty() || self.roots.iter().any(|r| path.starts_with(r.as_str()))
    }
}

/// A line that only mentions the symbol in prose. Covers the comment openers of
/// every language these gates run over.
pub fn is_comment(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("//")
        || t.starts_with("/*")
        || t.starts_with('*')
        || t.starts_with("<!--")
        || t.starts_with('#')
}

pub fn scan(path: &str, content: &str, rule: &Rule) -> Vec<Hit> {
    logical_lines(content, rule)
        .into_iter()
        .filter(|(_, line)| rule.include_comments || !is_comment(line))
        .filter(|(_, line)| !rule.except.iter().any(|re| re.is_match(line)))
        .filter(|(_, line)| rule.patterns.iter().any(|re| re.is_match(line)))
        .map(|(number, line)| Hit {
            path: path.to_string(),
            line: number,
            text: line.trim().to_string(),
        })
        .collect()
}

/// `(1-based line number, text)` for each line to match, with a multi-line
/// `use` statement folded into its first line when the rule asks for that.
fn logical_lines(content: &str, rule: &Rule) -> Vec<(usize, String)> {
    let mut joined = Vec::new();
    let mut open: Option<(usize, String)> = None;
    for (index, line) in content.lines().enumerate() {
        if let Some((_, text)) = open.as_mut() {
            let part = if rule.include_comments {
                line
            } else if is_comment(line) {
                ""
            } else {
                code_of(line)
            };
            if !part.trim().is_empty() {
                text.push(' ');
                text.push_str(part.trim());
            }
            if statement_ends(line) {
                joined.extend(open.take());
            }
            continue;
        }
        let number = index + 1;
        if rule.join_use_statements && opens_multiline_use(line) {
            let head = if rule.include_comments {
                line
            } else {
                code_of(line)
            };
            open = Some((number, head.trim().to_string()));
        } else {
            joined.push((number, line.to_string()));
        }
    }
    joined.extend(open);
    joined
}

fn opens_multiline_use(line: &str) -> bool {
    let start = line.trim_start();
    let is_use = start.starts_with("use ")
        || (start.starts_with("pub") && start.split_whitespace().any(|word| word == "use"));
    is_use && !statement_ends(line)
}

/// A `;` hidden behind a trailing `// comment` still ends the statement, and a
/// `;` inside a comment line does not.
fn statement_ends(line: &str) -> bool {
    !is_comment(line) && code_of(line).trim_end().ends_with(';')
}

/// `line` without a trailing `//` comment. A `use` path never holds `//`, so the
/// first one starts the comment.
fn code_of(line: &str) -> &str {
    line.find("//").map_or(line, |at| &line[..at])
}

/// A test file, under the conventions of every language these gates read.
pub fn is_test_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    path.split('/')
        .any(|segment| matches!(segment, "tests" | "__tests__" | "__vtests__"))
        || name == "tests.rs"
        || name.ends_with("_tests.rs")
        || name.ends_with("_test.rs")
        || name.contains(".test.")
        || name.contains(".spec.")
        || name.contains(".vitest.")
}

pub fn has_extension(path: &str, extensions: &[String]) -> bool {
    match path.rsplit_once('.') {
        Some((_, ext)) => extensions.iter().any(|e| e == ext),
        None => false,
    }
}

#[cfg(test)]
#[path = "scan_tests.rs"]
mod scan_tests;
