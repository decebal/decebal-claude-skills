//! Which review a PR gets. A truncated file list is never read as docs-only.
//! Draft is a bucket, not a lane: a draft still gets its lane's checks.

use serde::{Deserialize, Serialize};

use crate::model::Pr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lane {
    Code,
    Docs,
    Stacked,
}

impl Lane {
    pub fn as_str(self) -> &'static str {
        match self {
            Lane::Code => "code",
            Lane::Docs => "docs",
            Lane::Stacked => "stacked",
        }
    }

    pub fn parse(s: &str) -> Option<Lane> {
        match s {
            "code" => Some(Lane::Code),
            "docs" => Some(Lane::Docs),
            "stacked" => Some(Lane::Stacked),
            _ => None,
        }
    }
}

pub fn lane(pr: &Pr, trunk: &str) -> Lane {
    if pr.base_ref_name != trunk {
        return Lane::Stacked;
    }
    if is_docs_only(pr) {
        Lane::Docs
    } else {
        Lane::Code
    }
}

fn is_docs_only(pr: &Pr) -> bool {
    let complete = pr.files.len() as u64 >= pr.changed_files;
    complete && !pr.files.is_empty() && pr.files.iter().all(|f| f.path.starts_with("docs/"))
}
