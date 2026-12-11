use std::collections::HashMap;

use super::{check, Spec};
use gates_config::Config;

fn spec(extra: &str) -> Spec {
    let text = format!(
        "[docs_curation]\nliving = [\"decisions\", \"guides\", \"releases\"]\n\
         allow = [\"docs/README.md\", \"docs/inputs/**\"]\nassets = [\"docs/**/*.png\"]\n\
         dated_ok = [\"releases\"]\nlink_roots = [\"docs\"]\n{extra}"
    );
    Spec::from_config(&Config::parse(&text).expect("config")).expect("spec")
}

fn paths(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

fn rules(report: &super::Report) -> Vec<(&'static str, String)> {
    report
        .violations
        .iter()
        .map(|f| (f.rule, f.path.clone()))
        .collect()
}

#[test]
fn a_file_outside_the_living_folders_is_a_violation_unless_allowed() {
    let tracked = paths(&[
        "docs/plans/2026-01-01-x.md",
        "docs/README.md",
        "docs/inputs/a.json",
        "docs/guides/A.md",
    ]);
    let report = check(&spec(""), &tracked, |_| Some(String::new()), None);
    assert_eq!(
        rules(&report),
        [("outside-living", "docs/plans/2026-01-01-x.md".to_string())]
    );
}

#[test]
fn a_dated_name_fails_in_a_living_folder_and_passes_where_dates_are_allowed() {
    let tracked = paths(&[
        "docs/guides/2026-01-01-a.md",
        "docs/releases/2026-01-01-notes.md",
        "docs/guides/uat/2026-01-01-capture.png",
    ]);
    let report = check(&spec(""), &tracked, |_| Some(String::new()), None);
    assert_eq!(
        rules(&report),
        [("dated-name", "docs/guides/2026-01-01-a.md".to_string())]
    );
}

#[test]
fn the_file_ceiling_leaves_evidence_reports_to_their_own_cap() {
    let extra = "max_files = \"1\"\nevidence = [\"docs/reports/*.html\"]\nevidence_max = \"10\"";
    let tracked = paths(&["docs/guides/A.md", "docs/reports/a.html"]);
    let report = check(&spec(extra), &tracked, |_| Some(String::new()), None);
    assert_eq!(report.counted, 1);
    assert!(report.violations.is_empty(), "{:?}", rules(&report));
}

#[test]
fn the_file_ceiling_counts_everything_but_assets() {
    let tracked = paths(&["docs/guides/A.md", "docs/guides/B.md", "docs/guides/c.png"]);
    let report = check(
        &spec("max_files = \"1\""),
        &tracked,
        |_| Some(String::new()),
        None,
    );
    assert_eq!(report.counted, 2);
    assert_eq!(rules(&report), [("file-count", "docs".to_string())]);
}

#[test]
fn evidence_reports_are_allowed_up_to_their_cap() {
    let extra = "evidence = [\"docs/reports/*.html\"]\nevidence_max = \"1\"";
    let one = paths(&["docs/reports/a.html"]);
    assert!(check(&spec(extra), &one, |_| Some(String::new()), None)
        .violations
        .is_empty());
    let two = paths(&["docs/reports/a.html", "docs/reports/b.html"]);
    let report = check(&spec(extra), &two, |_| Some(String::new()), None);
    assert_eq!(report.violations.len(), 1);
    assert_eq!(report.violations[0].rule, "evidence-cap");
}

#[test]
fn an_index_over_its_line_cap_or_missing_fails() {
    let extra = "index = \"docs/README.md\"\nindex_max_lines = \"2\"";
    let tracked = paths(&["docs/README.md"]);
    let long = check(
        &spec(extra),
        &tracked,
        |_| Some("a\nb\nc\n".to_string()),
        None,
    );
    assert_eq!(
        rules(&long),
        [("index-length", "docs/README.md".to_string())]
    );
    let missing = check(&spec(extra), &tracked, |_| None, None);
    assert_eq!(
        rules(&missing),
        [("index-length", "docs/README.md".to_string())]
    );
}

#[test]
fn a_relative_link_to_an_untracked_path_is_broken_and_a_directory_link_is_not() {
    let tracked = paths(&[
        "docs/guides/A.md",
        "docs/guides/B.md",
        "docs/decisions/ADR-1.md",
    ]);
    let files: HashMap<&str, &str> = HashMap::from([(
        "docs/guides/A.md",
        "[b](B.md) [adr](../decisions/ADR-1.md) [dir](../decisions/) [gone](../plans/x.md) [web](https://x.dev)",
    )]);
    let report = check(
        &spec(""),
        &tracked,
        |p| Some(files.get(p).copied().unwrap_or("").to_string()),
        None,
    );
    assert_eq!(
        rules(&report),
        [("broken-link", "docs/guides/A.md:1".to_string())]
    );
    assert!(report.violations[0].detail.contains("docs/plans/x.md"));
}

#[test]
fn a_skipped_file_keeps_its_frozen_links() {
    let tracked = paths(&["docs/guides/A.md", "docs/inputs/capture.html"]);
    let files: HashMap<&str, &str> =
        HashMap::from([("docs/inputs/capture.html", "<a href=\"gone.html\">x</a>")]);
    let skip = check(
        &spec("link_skip = [\"docs/inputs/**\"]"),
        &tracked,
        |p| files.get(p).map(|s| s.to_string()),
        None,
    );
    assert!(skip.violations.is_empty());
    let checked = check(
        &spec(""),
        &tracked,
        |p| files.get(p).map(|s| s.to_string()),
        None,
    );
    assert_eq!(checked.violations.len(), 1);
}

#[test]
fn a_living_doc_whose_owned_paths_changed_without_it_is_a_drift_warning() {
    let tracked = paths(&["docs/guides/A.md", "docs/guides/B.md"]);
    let files: HashMap<&str, &str> = HashMap::from([
        (
            "docs/guides/A.md",
            "# A\n\nOwns: `src/updater`, `src/release/*.rs`\n",
        ),
        ("docs/guides/B.md", "# B\n\n**Owns:** `src/other`\n"),
    ]);
    let changed = paths(&["src/updater/route.rs"]);
    let report = check(
        &spec(""),
        &tracked,
        |p| files.get(p).map(|s| s.to_string()),
        Some(&changed),
    );
    assert!(report.violations.is_empty());
    let warned: Vec<&str> = report.warnings.iter().map(|w| w.path.as_str()).collect();
    assert_eq!(warned, ["docs/guides/A.md"]);

    let with_doc = paths(&["src/updater/route.rs", "docs/guides/A.md"]);
    let quiet = check(
        &spec(""),
        &tracked,
        |p| files.get(p).map(|s| s.to_string()),
        Some(&with_doc),
    );
    assert!(quiet.warnings.is_empty());
}

#[test]
fn a_spec_without_living_folders_cannot_run() {
    let cfg = Config::parse("[docs_curation]\nroot = \"docs\"\n").expect("config");
    assert!(Spec::from_config(&cfg).is_err());
}

#[test]
fn a_ceiling_that_is_not_a_number_is_an_error_not_a_skipped_rule() {
    let cfg = Config::parse("[docs_curation]\nliving = [\"guides\"]\nmax_files = \"lots\"\n")
        .expect("config");
    assert!(Spec::from_config(&cfg).is_err());
}
