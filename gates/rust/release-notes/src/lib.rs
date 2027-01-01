//! Release notes written when a change lands, as a `Release-note:` trailer on
//! its commit, and assembled into `<dir>/<version>.md` at release.
//!
//! Every `feat` and `fix` commit carries at least one trailer: a line a user
//! can read, or `Release-note: none` for a change no user sees.

/// The trailer key. Matched case-insensitively.
pub const TRAILER: &str = "Release-note";

/// The heading `draft` writes above commits that still need a note. The
/// release workflow refuses a stable release while the file contains it.
pub const NEEDS_A_NOTE: &str = "## Needs a note before release";

const NO_CHANGES: &str = "No user-facing changes in this release.";

/// Commit types that change what a user can do or see.
const NOTED_TYPES: &[&str] = &["feat", "fix"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// One or more lines for the release notes.
    Lines(Vec<String>),
    /// `Release-note: none`.
    None,
    /// No trailer at all.
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub sha: String,
    pub subject: String,
    /// The conventional-commit type, `None` when the subject is not one.
    pub kind: Option<String>,
    pub note: Note,
}

impl Commit {
    pub fn parse(sha: &str, message: &str) -> Self {
        let message = strip_comments(message);
        let subject = message.lines().next().unwrap_or("").trim().to_string();
        Commit {
            sha: sha.to_string(),
            kind: conventional_type(&subject),
            note: note_of(&message),
            subject,
        }
    }

    /// Whether this commit must carry a trailer.
    pub fn needs_note(&self) -> bool {
        if is_exempt_subject(&self.subject) {
            return false;
        }
        self.kind
            .as_deref()
            .is_some_and(|k| NOTED_TYPES.contains(&k))
    }

    pub fn short_sha(&self) -> &str {
        &self.sha[..self.sha.len().min(9)]
    }
}

/// Why a commit message fails the trailer rule, or `None` when it passes.
pub fn check(commit: &Commit) -> Option<String> {
    if commit.needs_note() && commit.note == Note::Missing {
        return Some(format!(
            "`{}` is a {} commit with no `{TRAILER}:` trailer. Add one line a user \
             can read, or `{TRAILER}: none` when no user sees the change.",
            commit.subject,
            commit.kind.as_deref().unwrap_or("?"),
        ));
    }
    if let Note::Lines(lines) = &commit.note {
        if let Some(line) = lines
            .iter()
            .find(|l| l.ends_with("...") || l.ends_with('…'))
        {
            return Some(format!(
                "`{}` has a `{TRAILER}:` line that ends in an ellipsis, so it was cut \
                 off: \"{line}\". Write the whole sentence.",
                commit.subject,
            ));
        }
    }
    None
}

/// The marker `draft` writes under the title, naming the last commit the
/// notes cover. Notes of later commits are appended to the release body.
const DRAFTED_THROUGH: &str = "<!-- release-notes: drafted through ";

/// The notes file headed `# {title}`, from commits oldest first, covering
/// every commit up to and including `through`.
pub fn render(title: &str, commits: &[Commit], through: &str) -> String {
    let mut new = Vec::new();
    let mut fixed = Vec::new();
    let mut missing = Vec::new();
    for commit in commits.iter().filter(|c| c.needs_note()) {
        match &commit.note {
            Note::Lines(lines) => {
                let bucket = if commit.kind.as_deref() == Some("feat") {
                    &mut new
                } else {
                    &mut fixed
                };
                bucket.extend(lines.iter().map(|l| format!("- {l}")));
            }
            Note::None => {}
            Note::Missing => missing.push(format!("- `{}` {}", commit.short_sha(), commit.subject)),
        }
    }

    let mut out = format!("# {title}\n\n{DRAFTED_THROUGH}{through} -->\n");
    if new.is_empty() && fixed.is_empty() && missing.is_empty() {
        out.push_str(&format!("\n{NO_CHANGES}\n"));
    }
    for (heading, lines) in [
        ("## New", &new),
        ("## Fixed", &fixed),
        (NEEDS_A_NOTE, &missing),
    ] {
        if !lines.is_empty() {
            out.push_str(&format!("\n{heading}\n\n{}\n", lines.join("\n")));
        }
    }
    out
}

/// The commit the notes were drafted through, from their marker.
pub fn drafted_through(notes: &str) -> Option<String> {
    notes.lines().find_map(|l| {
        let sha = l
            .trim()
            .strip_prefix(DRAFTED_THROUGH)?
            .strip_suffix("-->")?;
        Some(sha.trim().to_string()).filter(|s| !s.is_empty())
    })
}

/// Commits after the draft that need a note and carry none.
pub fn missing_since_draft(later: &[Commit]) -> Vec<String> {
    later
        .iter()
        .filter(|c| c.needs_note() && c.note == Note::Missing)
        .map(|c| format!("`{}` {}", c.short_sha(), c.subject))
        .collect()
}

/// `body` with the notes of commits that landed after the draft, oldest
/// first, appended to New (`feat`) or Fixed (`fix`).
pub fn with_late_notes(body: &str, later: &[Commit]) -> String {
    let mut lines: Vec<String> = body.lines().map(str::to_string).collect();
    for (heading, kind) in [("## New", "feat"), ("## Fixed", "fix")] {
        let notes: Vec<String> = later
            .iter()
            .filter(|c| c.needs_note() && c.kind.as_deref() == Some(kind))
            .filter_map(|c| match &c.note {
                Note::Lines(l) => Some(l.iter().map(|l| format!("- {l}"))),
                _ => None,
            })
            .flatten()
            .collect();
        if notes.is_empty() {
            continue;
        }
        lines.retain(|l| l.trim() != NO_CHANGES);
        match lines.iter().position(|l| l.trim() == heading) {
            Some(start) => {
                let mut end = lines[start + 1..]
                    .iter()
                    .position(|l| l.starts_with("## "))
                    .map_or(lines.len(), |i| start + 1 + i);
                while end > start + 1 && lines[end - 1].trim().is_empty() {
                    end -= 1;
                }
                lines.splice(end..end, notes);
            }
            None => {
                if lines.iter().any(|l| !l.trim().is_empty()) {
                    lines.push(String::new());
                }
                lines.push(heading.to_string());
                lines.push(String::new());
                lines.extend(notes);
            }
        }
    }
    lines.join("\n").trim().to_string()
}

/// The release body from a notes file: without its `#` title, its marker, or
/// the section listing commits that still need a note. Never refuses: a
/// release is never blocked by its notes.
pub fn body(notes: &str) -> String {
    let mut out = Vec::new();
    let mut pending = false;
    for (i, line) in notes
        .lines()
        .skip_while(|l| l.trim().is_empty())
        .enumerate()
    {
        if i == 0 && line.starts_with("# ") || line.trim().starts_with(DRAFTED_THROUGH) {
            continue;
        }
        if line.starts_with("## ") {
            pending = line.trim() == NEEDS_A_NOTE;
        }
        if !pending {
            out.push(line);
        }
    }
    out.join("\n").trim().to_string()
}

/// Parse `git log --format=%H%x00%B%x1e` output.
pub fn parse_log(log: &str) -> Vec<Commit> {
    log.split('\u{1e}')
        .filter_map(|record| {
            let record = record.trim_start_matches('\n');
            let (sha, message) = record.split_once('\0')?;
            (!sha.trim().is_empty()).then(|| Commit::parse(sha.trim(), message))
        })
        .collect()
}

fn strip_comments(message: &str) -> String {
    message
        .lines()
        .take_while(|l| !l.starts_with("# ------------------------ >8"))
        .filter(|l| !l.starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

fn conventional_type(subject: &str) -> Option<String> {
    let (head, _) = subject.split_once(": ")?;
    let head = head.strip_suffix('!').unwrap_or(head);
    let kind = match head.split_once('(') {
        Some((kind, scope)) if scope.ends_with(')') => kind,
        Some(_) => return None,
        None => head,
    };
    (!kind.is_empty() && kind.chars().all(|c| c.is_ascii_lowercase())).then(|| kind.to_string())
}

fn is_exempt_subject(subject: &str) -> bool {
    ["fixup!", "squash!", "amend!", "Merge ", "Revert "]
        .iter()
        .any(|p| subject.starts_with(p))
}

/// `Key: value` when the line starts a trailer: an unindented token of
/// letters, digits and `-` before the colon.
fn trailer_key(line: &str) -> Option<(&str, &str)> {
    if line.starts_with(char::is_whitespace) {
        return None;
    }
    let (key, value) = line.split_once(':')?;
    let is_token = !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    is_token.then_some((key, value))
}

/// Trailers live in the message's last paragraph, git's own rule.
fn note_of(message: &str) -> Note {
    let trimmed = message.trim_end();
    let last_paragraph = trimmed.rsplit("\n\n").next().unwrap_or("");
    if last_paragraph == trimmed.lines().next().unwrap_or("") && !trimmed.contains("\n\n") {
        return Note::Missing;
    }
    let mut lines: Vec<String> = Vec::new();
    let mut none = false;
    // A wrapped note continues on lines that do not start a new trailer.
    let mut continuing = false;
    for line in last_paragraph.lines() {
        let Some((key, value)) = trailer_key(line) else {
            if continuing {
                if let Some(last) = lines.last_mut() {
                    last.push(' ');
                    last.push_str(line.trim());
                }
            }
            continue;
        };
        continuing = false;
        if !key.eq_ignore_ascii_case(TRAILER) {
            continue;
        }
        let value = value.trim();
        if value.eq_ignore_ascii_case("none") {
            none = true;
        } else if !value.is_empty() {
            lines.push(value.to_string());
            continuing = true;
        }
    }
    match (lines.is_empty(), none) {
        (false, _) => Note::Lines(lines),
        (true, true) => Note::None,
        (true, false) => Note::Missing,
    }
}
