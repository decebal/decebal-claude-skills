use std::fs;
use std::path::{Path, PathBuf};

use ci_surface_check::{check, parse_workflow, Layout};
use gates_config::Config;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn layout() -> Layout {
    let config = Config::read(fixture().join("gates.toml"))
        .unwrap()
        .expect("fixture gates.toml");
    Layout::from_config(&config)
}

/// A copy of the fixture's workflows and manifest that a test can edit.
fn scratch(name: &str) -> PathBuf {
    let layout = layout();
    let dir = std::env::temp_dir().join(format!("ci-surface-check-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join(&layout.workflows)).unwrap();
    for entry in fs::read_dir(fixture().join(&layout.workflows)).unwrap() {
        let entry = entry.unwrap();
        fs::copy(
            entry.path(),
            dir.join(&layout.workflows).join(entry.file_name()),
        )
        .unwrap();
    }
    fs::copy(fixture().join(&layout.manifest), dir.join(&layout.manifest)).unwrap();
    dir
}

fn edit(dir: &Path, file: &str, from: &str, to: &str) {
    let path = dir.join(layout().workflows).join(file);
    let text = fs::read_to_string(&path).unwrap();
    assert!(
        text.contains(from),
        "{file} no longer contains the edit anchor `{from}`"
    );
    fs::write(&path, text.replacen(from, to, 1)).unwrap();
}

fn problems(dir: &Path) -> Vec<String> {
    let result = check(dir, &layout());
    let _ = fs::remove_dir_all(dir);
    result.err().expect("the edited tree should fail")
}

#[test]
fn the_current_tree_lists_every_trigger_job_and_step() {
    let summary = check(&fixture(), &layout()).unwrap_or_else(|p| panic!("{}", p.join("\n")));
    assert!(summary.workflows > 0 && summary.steps > 0);
}

#[test]
fn an_added_step_fails_and_names_the_policy() {
    let dir = scratch("step");
    edit(
        &dir,
        "deploy.yml",
        "      - name: Restore the executable bit\n",
        "      - name: cargo clippy\n        run: cargo clippy\n\n      - name: Restore the executable bit\n",
    );
    let problems = problems(&dir);
    assert!(
        problems
            .iter()
            .any(|p| p == "deploy.yml: job `deploy-api`: step `cargo clippy` is not listed"),
        "{problems:?}"
    );
    assert!(
        problems.last().unwrap().starts_with("Policy:"),
        "{problems:?}"
    );
}

#[test]
fn an_added_trigger_fails() {
    let dir = scratch("trigger");
    edit(
        &dir,
        "deploy.yml",
        "  workflow_dispatch:\n",
        "  pull_request:\n  workflow_dispatch:\n",
    );
    let problems = problems(&dir);
    assert!(
        problems
            .iter()
            .any(|p| p == "deploy.yml: trigger `pull_request` is not listed"),
        "{problems:?}"
    );
}

#[test]
fn an_added_job_fails() {
    let dir = scratch("job");
    edit(
        &dir,
        "deploy.yml",
        "  deploy-api:\n",
        "  lint:\n    runs-on: ubuntu-latest\n    steps:\n      - name: Lint\n        run: cargo clippy\n\n  deploy-api:\n",
    );
    let problems = problems(&dir);
    assert!(
        problems
            .iter()
            .any(|p| p == "deploy.yml: job `lint` is not listed"),
        "{problems:?}"
    );
}

#[test]
fn an_added_workflow_fails() {
    let dir = scratch("workflow");
    fs::write(
        dir.join(layout().workflows).join("lint.yml"),
        "name: Lint\non:\n  pull_request:\njobs:\n  lint:\n    runs-on: ubuntu-latest\n    steps:\n      - run: cargo clippy\n        name: Clippy\n",
    )
    .unwrap();
    let problems = problems(&dir);
    assert!(
        problems
            .iter()
            .any(|p| p == "lint.yml: workflow is not listed"),
        "{problems:?}"
    );
}

#[test]
fn a_removed_step_leaves_a_stale_entry_that_fails() {
    let dir = scratch("stale");
    edit(
        &dir,
        "deploy.yml",
        "      - name: Restore the executable bit\n        run: chmod +x out/*\n",
        "",
    );
    let problems = problems(&dir);
    assert!(
        problems
            .iter()
            .any(|p| p == "deploy.yml: job `deploy-api`: listed step `Restore the executable bit` no longer exists"),
        "{problems:?}"
    );
}

#[test]
fn an_unknown_reason_fails_to_load() {
    let dir = scratch("reason");
    let path = dir.join(layout().manifest);
    let text = fs::read_to_string(&path).unwrap();
    fs::write(
        &path,
        text.replacen("reason = \"deploy\"", "reason = \"convenient\"", 1),
    )
    .unwrap();
    let problems = problems(&dir);
    assert!(problems[0].contains("convenient"), "{problems:?}");
}

#[test]
fn a_step_without_name_or_uses_is_refused() {
    let text = "on:\n  push:\njobs:\n  a:\n    steps:\n      - run: echo hi\n";
    let error = parse_workflow("x.yml", text).unwrap_err();
    assert!(error.starts_with("x.yml:6:"), "{error}");
}

#[test]
fn shapes_the_reader_does_not_know_are_refused() {
    let cases = [
        (
            "on: [push]\njobs:\n  a:\n    steps:\n      - uses: x\n",
            "x.yml:1:",
        ),
        (
            "on:\n  - push\njobs:\n  a:\n    steps:\n      - uses: x\n",
            "x.yml:2:",
        ),
        (
            "on:\n  push:\njobs:\n  a:\n    steps:\n    - uses: x\n",
            "x.yml:6:",
        ),
        (
            "on:\n  push:\njobs:\n  a:\n    steps:\n        - uses: x\n",
            "x.yml:6:",
        ),
        (
            "on:\n  push:\nservices:\n  db: {}\njobs:\n  a:\n    steps: []\n",
            "x.yml:3:",
        ),
        ("on:\n  push:\njobs:\n  a:\n    steps: []\n", "x.yml:5:"),
        (
            "on:\n  push:\njobs:\n  a:\n    steps:\n          - name: Clippy\n            run: cargo clippy\n",
            "x.yml:6:",
        ),
        (
            "on:\n  push:\njobs:\n  a:\n      runs-on: x\n      steps:\n        - name: Clippy\n",
            "x.yml:5:",
        ),
        (
            "on:\n    pull_request:\njobs:\n  a:\n    steps:\n      - uses: x\n",
            "x.yml:2:",
        ),
    ];
    for (text, at) in cases {
        let error = parse_workflow("x.yml", text).expect_err(text);
        assert!(
            error.starts_with(at),
            "expected {at} for {text:?}, got {error}"
        );
    }
}

#[test]
fn block_scalars_and_nested_lists_are_skipped() {
    let text = "\
on:
  push:
    paths:
      - a
jobs:
  a:
    if: >-
      - not a step
    steps:
      - name: First
        run: |
          - not a step either
        with:
          list:
            - item
      - uses: actions/checkout@v4
";
    let surface = parse_workflow("x.yml", text).unwrap();
    assert_eq!(surface.triggers, ["push"]);
    assert_eq!(surface.jobs["a"], ["First", "actions/checkout@v4"]);
}
