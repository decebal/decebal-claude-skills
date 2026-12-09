use gates_config::Config;

use crate::settings::{Floors, Settings, DEFAULT_BLOCK_BUDGET};

fn settings(text: &str) -> Result<Settings, String> {
    Settings::from_config(&Config::parse(text).unwrap())
}

#[test]
fn an_empty_config_audits_src_with_no_floors() {
    let s = settings("").unwrap();
    assert_eq!(s.roots, ["src"]);
    assert_eq!(s.docs, "docs");
    assert_eq!(s.block_budget, DEFAULT_BLOCK_BUDGET);
    assert_eq!(s.floors, None);
}

#[test]
fn reads_roots_budget_and_all_four_floors() {
    let s = settings(
        "[comment-audit]\n\
         roots = [\"app/src\", \"crates\"]\n\
         docs = \"documentation\"\n\
         block_budget = \"4\"\n\
         min_files = \"10\"\n\
         min_docs_lines = \"20\"\n\
         max_undocumented_public = \"30\"\n\
         max_block_comment_files = \"2\"\n",
    )
    .unwrap();
    assert_eq!(s.roots, ["app/src", "crates"]);
    assert_eq!(s.docs, "documentation");
    assert_eq!(s.block_budget, 4);
    assert_eq!(
        s.floors,
        Some(Floors {
            min_files: 10,
            min_docs_lines: 20,
            max_undocumented_public: 30,
            max_block_comment_files: 2,
        })
    );
}

#[test]
fn a_partial_set_of_floors_is_an_error() {
    assert!(settings("[comment-audit]\nmin_files = \"10\"\n").is_err());
}

#[test]
fn a_non_numeric_value_is_an_error() {
    assert!(settings("[comment-audit]\nblock_budget = \"six\"\n").is_err());
}
