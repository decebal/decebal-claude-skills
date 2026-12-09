//! What to search for: every line of every secret, in each form a build tool
//! writes it, cut to windows short enough to search fast.
//!
//! Nothing here implements `Debug`: a failed assertion or a panic message must
//! never be able to print a secret value.

/// A shorter line matches unrelated bytes somewhere in a multi-gigabyte target/.
pub const MIN_LINE_BYTES: usize = 16;

/// The longest pattern searched. A longer line is searched by its first and its
/// last `WINDOW` bytes: the first survives a re-wrap at 64 or 76 columns but can
/// be a format header shared by every value of the same kind (the base64 of
/// "untrusted comment: rsign encrypted secret key", PKCS#12 structure bytes);
/// the last is key material.
pub const WINDOW: usize = 64;

/// Which slice of a line a pattern is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    /// The whole line, which is `WINDOW` bytes or shorter.
    Whole,
    /// The first `WINDOW` bytes of a longer line.
    Head,
    /// The last `WINDOW` bytes of a longer line.
    Tail,
}

#[derive(Clone, Copy, Debug)]
pub struct Tag {
    pub secret: usize,
    pub line: usize,
    pub part: Part,
}

pub struct Secret {
    pub name: String,
    pub lines: usize,
}

pub struct SearchSet {
    pub secrets: Vec<Secret>,
    /// Distinct byte strings; two secrets sharing a line share one pattern.
    pub patterns: Vec<Vec<u8>>,
    /// `tags[i]` says which secret lines pattern `i` stands for.
    pub tags: Vec<Vec<Tag>>,
}

impl SearchSet {
    /// Builds the set from `(name, value)` pairs, in order, and returns one
    /// progress line per secret for the log. The lines name secrets and count
    /// lines; they never contain a value.
    pub fn new(named: Vec<(String, Vec<u8>)>) -> (SearchSet, Vec<String>) {
        let mut set = SearchSet {
            secrets: Vec::new(),
            patterns: Vec::new(),
            tags: Vec::new(),
        };
        let mut notes = Vec::new();
        for (name, value) in named {
            if value.is_empty() {
                notes.push(format!("{name}: empty, not searched"));
                continue;
            }
            let lines = searchable_lines(&value);
            if lines.is_empty() {
                notes.push(format!(
                    "{name}: no line of {MIN_LINE_BYTES} or more characters, not searched"
                ));
                continue;
            }
            notes.push(format!("{name}: searching for {} line(s)", lines.len()));
            let secret = set.secrets.len();
            for (line, text) in lines.iter().enumerate() {
                for form in forms(text) {
                    for (part, window) in windows(&form) {
                        set.add(window, Tag { secret, line, part });
                    }
                }
            }
            set.secrets.push(Secret {
                name,
                lines: lines.len(),
            });
        }
        (set, notes)
    }

    pub fn max_pattern_len(&self) -> usize {
        self.patterns.iter().map(Vec::len).max().unwrap_or(0)
    }

    fn add(&mut self, pattern: &[u8], tag: Tag) {
        if let Some(i) = self.patterns.iter().position(|p| p == pattern) {
            self.tags[i].push(tag);
        } else {
            self.patterns.push(pattern.to_vec());
            self.tags.push(vec![tag]);
        }
    }
}

/// The value's lines with every CR removed, so a CRLF secret matches output
/// that a tool rewrote to LF. Lines under `MIN_LINE_BYTES` are dropped.
pub fn searchable_lines(value: &[u8]) -> Vec<Vec<u8>> {
    value
        .split(|&b| b == b'\n')
        .map(|line| {
            line.iter()
                .copied()
                .filter(|&b| b != b'\r')
                .collect::<Vec<u8>>()
        })
        .filter(|line| line.len() >= MIN_LINE_BYTES)
        .collect()
}

/// The line as written raw; with each backslash doubled, as rustc writes an
/// `# env-dep:` line; and JSON-escaped, as cargo writes a fingerprint. Only
/// passwords can contain the characters that differ; base64 and tokens cannot.
pub fn forms(line: &[u8]) -> Vec<Vec<u8>> {
    let mut forms = vec![line.to_vec()];
    for form in [backslashes_doubled(line), json_escaped(line)] {
        if !forms.contains(&form) {
            forms.push(form);
        }
    }
    forms
}

fn backslashes_doubled(line: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(line.len());
    for &b in line {
        if b == b'\\' {
            out.push(b'\\');
        }
        out.push(b);
    }
    out
}

/// serde_json's string escaping: quote, backslash and control bytes.
fn json_escaped(line: &[u8]) -> Vec<u8> {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = Vec::with_capacity(line.len());
    for &b in line {
        match b {
            b'"' => out.extend_from_slice(b"\\\""),
            b'\\' => out.extend_from_slice(b"\\\\"),
            b'\t' => out.extend_from_slice(b"\\t"),
            0x08 => out.extend_from_slice(b"\\b"),
            0x0c => out.extend_from_slice(b"\\f"),
            b if b < 0x20 => {
                out.extend_from_slice(b"\\u00");
                out.push(HEX[usize::from(b >> 4)]);
                out.push(HEX[usize::from(b & 0x0f)]);
            }
            b => out.push(b),
        }
    }
    out
}

pub fn windows(form: &[u8]) -> Vec<(Part, &[u8])> {
    if form.len() <= WINDOW {
        vec![(Part::Whole, form)]
    } else {
        vec![
            (Part::Head, &form[..WINDOW]),
            (Part::Tail, &form[form.len() - WINDOW..]),
        ]
    }
}
