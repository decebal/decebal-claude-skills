use crate::lane::{lane, Lane};
use crate::test_support::{file, pr};

#[test]
fn a_pr_touching_code_is_the_code_lane() {
    assert_eq!(lane(&pr(1), "main"), Lane::Code);
}

#[test]
fn a_pr_touching_only_docs_is_the_docs_lane() {
    let mut p = pr(1);
    p.files = vec![file("docs/README.md"), file("docs/reports/x.md")];
    p.changed_files = 2;
    assert_eq!(lane(&p, "main"), Lane::Docs);
}

#[test]
fn one_file_outside_docs_makes_it_code() {
    let mut p = pr(1);
    p.files = vec![file("docs/README.md"), file("tools/x/src/lib.rs")];
    p.changed_files = 2;
    assert_eq!(lane(&p, "main"), Lane::Code);
}

#[test]
fn a_truncated_file_list_is_never_read_as_docs_only() {
    let mut p = pr(1);
    p.files = (0..100)
        .map(|i| file(&format!("docs/reports/{i}.md")))
        .collect();
    p.changed_files = 150;
    assert_eq!(lane(&p, "main"), Lane::Code);
}

#[test]
fn an_empty_file_list_is_code() {
    let mut p = pr(1);
    p.files.clear();
    p.changed_files = 0;
    assert_eq!(lane(&p, "main"), Lane::Code);
}

#[test]
fn a_pr_based_on_another_branch_is_stacked() {
    let mut p = pr(1);
    p.base_ref_name = "feat/parent".to_owned();
    assert_eq!(lane(&p, "main"), Lane::Stacked);
}

#[test]
fn a_draft_keeps_the_lane_its_files_and_base_give_it() {
    let mut p = pr(1);
    p.is_draft = true;
    assert_eq!(lane(&p, "main"), Lane::Code);
    p.base_ref_name = "feat/parent".to_owned();
    assert_eq!(lane(&p, "main"), Lane::Stacked);
}
