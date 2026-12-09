//! `[comment-audit]` in gates.toml.

use std::path::Path;

use gates_config::Config;

/// A comment block longer than this is a page, not a comment.
pub const DEFAULT_BLOCK_BUDGET: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub roots: Vec<String>,
    pub docs: String,
    pub block_budget: usize,
    /// The evaluator's gates. Absent until all four keys are set, because a
    /// default floor would let a loop win by deleting what it counts.
    pub floors: Option<Floors>,
}

/// Floors measured on the trunk and frozen in config, so a candidate cannot
/// lower them by deleting what they count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Floors {
    pub min_files: usize,
    pub min_docs_lines: usize,
    pub max_undocumented_public: usize,
    pub max_block_comment_files: usize,
}

impl Settings {
    /// A missing file yields the defaults; a malformed one is an error.
    pub fn read(path: &Path) -> Result<Settings, String> {
        let config = Config::read(path)
            .map_err(|e| format!("{}: {e}", path.display()))?
            .unwrap_or_default();
        Settings::from_config(&config).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn from_config(config: &Config) -> Result<Settings, String> {
        let number = |key: &str| -> Result<Option<usize>, String> {
            config
                .string(&format!("comment-audit.{key}"))
                .map(|v| {
                    v.parse()
                        .map_err(|_| format!("[comment-audit] {key} = {v:?} is not a number"))
                })
                .transpose()
        };
        let floors = [
            number("min_files")?,
            number("min_docs_lines")?,
            number("max_undocumented_public")?,
            number("max_block_comment_files")?,
        ];
        let floors = match floors {
            [Some(a), Some(b), Some(c), Some(d)] => Some(Floors {
                min_files: a,
                min_docs_lines: b,
                max_undocumented_public: c,
                max_block_comment_files: d,
            }),
            [None, None, None, None] => None,
            _ => return Err("[comment-audit] sets some evaluator floors but not all four".into()),
        };
        Ok(Settings {
            roots: config
                .list("comment-audit.roots")
                .unwrap_or_else(|| vec!["src".to_owned()]),
            docs: config
                .string("comment-audit.docs")
                .unwrap_or("docs")
                .to_owned(),
            block_budget: number("block_budget")?.unwrap_or(DEFAULT_BLOCK_BUDGET),
            floors,
        })
    }
}
