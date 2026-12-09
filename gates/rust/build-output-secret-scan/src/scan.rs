//! Walks the build output and searches every regular file for the patterns.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use aho_corasick::{AhoCorasick, MatchKind};

use crate::patterns::{Part, SearchSet, Tag};

/// What was found of one secret in one file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Found {
    /// The end of every searched line.
    Value,
    /// The end of some of its lines.
    Lines { found: usize, of: usize },
    /// Only the first `WINDOW` bytes of a line, which can be a header shared
    /// by other values of the same kind.
    LineStart,
}

pub struct Hit {
    pub path: PathBuf,
    pub secret: String,
    pub found: Found,
}

#[derive(Default)]
pub struct Scan {
    pub files: usize,
    pub hits: Vec<Hit>,
    pub unreadable: Vec<String>,
}

impl Scan {
    pub fn files_with_hits(&self) -> usize {
        let mut paths: Vec<&Path> = self.hits.iter().map(|h| h.path.as_path()).collect();
        paths.dedup();
        paths.len()
    }
}

pub struct Scanner<'a> {
    set: &'a SearchSet,
    automaton: AhoCorasick,
    overlap: usize,
    chunk: usize,
}

/// The automaton could not be built. Carries no detail, because a build error
/// can quote the pattern and the pattern is the secret.
pub struct BuildFailed;

impl<'a> Scanner<'a> {
    /// `chunk` is how many bytes of a file are read per search; each search
    /// also covers the previous chunk's last `longest pattern - 1` bytes, so a
    /// match across the boundary is found.
    pub fn new(set: &'a SearchSet, chunk: usize) -> Result<Self, BuildFailed> {
        let automaton = AhoCorasick::builder()
            .match_kind(MatchKind::Standard)
            .build(&set.patterns)
            .map_err(|_| BuildFailed)?;
        Ok(Scanner {
            set,
            automaton,
            overlap: set.max_pattern_len().saturating_sub(1),
            chunk: chunk.max(1),
        })
    }

    pub fn scan(&self, dirs: &[PathBuf]) -> Scan {
        let mut scan = Scan::default();
        let mut buf = vec![0u8; self.overlap + self.chunk];
        for dir in dirs {
            self.walk(dir, &mut buf, &mut scan);
        }
        scan
    }

    /// Opens regular files only: a FIFO left in target/ would block the read
    /// until the step timeout. Symlinks are not followed, so nothing outside
    /// the given directories is read.
    fn walk(&self, dir: &Path, buf: &mut [u8], scan: &mut Scan) {
        let mut entries = match fs::read_dir(dir) {
            Ok(entries) => entries
                .filter_map(|entry| match entry {
                    Ok(entry) => Some(entry),
                    Err(error) => {
                        scan.unreadable.push(format!("{}: {error}", dir.display()));
                        None
                    }
                })
                .collect::<Vec<_>>(),
            Err(error) => {
                scan.unreadable.push(format!("{}: {error}", dir.display()));
                return;
            }
        };
        entries.sort_by_key(fs::DirEntry::file_name);
        for entry in entries {
            let path = entry.path();
            let kind = match entry.file_type() {
                Ok(kind) => kind,
                Err(error) => {
                    scan.unreadable.push(format!("{}: {error}", path.display()));
                    continue;
                }
            };
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                self.walk(&path, buf, scan);
            } else if kind.is_file() {
                self.scan_file(&path, buf, scan);
            }
        }
    }

    fn scan_file(&self, path: &Path, buf: &mut [u8], scan: &mut Scan) {
        let mut file = match File::open(path) {
            Ok(file) => file,
            Err(error) => {
                scan.unreadable.push(format!("{}: {error}", path.display()));
                return;
            }
        };
        scan.files += 1;
        let mut evidence = Evidence::new(self.set);
        let mut carried = 0;
        loop {
            let read = match fill(&mut file, &mut buf[carried..]) {
                Ok(read) => read,
                Err(error) => {
                    scan.unreadable.push(format!("{}: {error}", path.display()));
                    break;
                }
            };
            if read == 0 {
                break;
            }
            let len = carried + read;
            let data = &buf[..len];
            if self.automaton.is_match(data) {
                for found in self.automaton.find_overlapping_iter(data) {
                    evidence.record(&self.set.tags[found.pattern().as_usize()]);
                }
                if evidence.complete() {
                    break;
                }
            }
            let keep = self.overlap.min(len);
            buf.copy_within(len - keep..len, 0);
            carried = keep;
        }
        evidence.into_hits(path, self.set, &mut scan.hits);
    }
}

/// Reads until `buf` is full or the file ends.
fn fill(file: &mut File, buf: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match file.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(filled)
}

struct Evidence {
    /// `ends[secret][line]`: the whole line, or its last `WINDOW` bytes, seen.
    ends: Vec<Vec<bool>>,
    /// `starts[secret]`: the first `WINDOW` bytes of some line seen.
    starts: Vec<bool>,
}

impl Evidence {
    fn new(set: &SearchSet) -> Self {
        Evidence {
            ends: set.secrets.iter().map(|s| vec![false; s.lines]).collect(),
            starts: vec![false; set.secrets.len()],
        }
    }

    fn record(&mut self, tags: &[Tag]) {
        for tag in tags {
            match tag.part {
                Part::Whole | Part::Tail => self.ends[tag.secret][tag.line] = true,
                Part::Head => self.starts[tag.secret] = true,
            }
        }
    }

    fn complete(&self) -> bool {
        self.ends.iter().all(|lines| lines.iter().all(|&seen| seen))
    }

    fn into_hits(self, path: &Path, set: &SearchSet, hits: &mut Vec<Hit>) {
        for (secret, lines) in self.ends.iter().enumerate() {
            let found = lines.iter().filter(|&&seen| seen).count();
            let found = if found == lines.len() {
                Found::Value
            } else if found > 0 {
                Found::Lines {
                    found,
                    of: lines.len(),
                }
            } else if self.starts[secret] {
                Found::LineStart
            } else {
                continue;
            };
            hits.push(Hit {
                path: path.to_path_buf(),
                secret: set.secrets[secret].name.clone(),
                found,
            });
        }
    }
}
