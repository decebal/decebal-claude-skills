use super::{build_rule, check, home_paths, parse_args, selected};
use crate::scan::Rule;
use gates_config::Config;

fn args(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

const CONFIG: &str = r#"
[forbidden.docs-index-counts]
roots      = ["docs/"]
extensions = ["md"]
patterns   = ["\]\([a-z/.-]+/\) \([0-9]+\)\*\*"]
why        = "Index lines carry no counts."
"#;

fn declared(name: &str) -> Rule {
    let cfg = Config::parse(CONFIG).expect("config parses");
    build_rule(&cfg, name).expect("rule builds")
}

fn rule_with(keys: &str) -> Config {
    Config::parse(&format!(
        "[forbidden.x]\nroots = [\"src/\"]\npatterns = [\"a\"]\n{keys}"
    ))
    .expect("config parses")
}

#[test]
fn an_allow_only_rule_reads_allow_as_home_and_warns() {
    let cfg = rule_with("allow = [\"src/a.rs\"]\n");
    let (home, warning) = home_paths(&cfg, "x").expect("allow is read");
    assert_eq!(home, ["src/a.rs"]);
    let warning = warning.expect("a deprecation warning");
    assert!(
        warning.contains("[forbidden.x]") && warning.contains("`home`"),
        "{warning}"
    );

    let rule = build_rule(&cfg, "x").expect("rule builds");
    assert!(!rule.selects("src/a.rs"));
    assert!(rule.selects("src/b.rs"));
}

#[test]
fn a_rule_with_both_allow_and_home_refuses_to_build() {
    let cfg = rule_with("home = [\"src/a.rs\"]\nallow = [\"src/b.rs\"]\n");
    assert!(build_rule(&cfg, "x").is_err());
}

#[test]
fn a_home_only_rule_builds_without_a_warning() {
    let cfg = rule_with("home = [\"src/a.rs\"]\n");
    let (home, warning) = home_paths(&cfg, "x").expect("home is read");
    assert_eq!(home, ["src/a.rs"]);
    assert!(warning.is_none());
}

fn tracked(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|path| path.to_string()).collect()
}

const CLEAN_INDEX: &str = "- **[Reports](reports/)**: findings\n";
const COUNTED_INDEX: &str = "- **[Reports](reports/) (42)**: findings\n";

#[test]
fn rule_is_repeatable_and_files_take_every_value_up_to_the_next_flag() {
    let parsed = parse_args(&args(&[
        "--rule",
        "a",
        "--files",
        "docs/a.md",
        "docs/b.md",
        "--rule",
        "b",
        "--config",
        "g.toml",
    ]));
    assert_eq!(parsed.rules, ["a", "b"]);
    assert_eq!(
        parsed.files.as_deref(),
        Some(&args(&["docs/a.md", "docs/b.md"])[..])
    );
    assert_eq!(parsed.config, "g.toml");
}

#[test]
fn an_unnamed_rule_is_not_run_and_an_undeclared_one_refuses() {
    let declared = args(&["keychain", "docs-index-counts", "other"]);
    assert_eq!(
        super::wanted(declared.clone(), &args(&["docs-index-counts"])).unwrap(),
        ["docs-index-counts"]
    );
    assert_eq!(super::wanted(declared.clone(), &[]).unwrap(), declared);
    assert!(super::wanted(declared, &args(&["missing"])).is_err());
}

#[test]
fn no_files_flag_means_every_tracked_file() {
    let parsed = parse_args(&args(&["--config", "g.toml"]));
    assert!(parsed.files.is_none());
    assert!(parsed.rules.is_empty());
}

#[test]
fn an_empty_files_flag_is_an_empty_selection_not_every_file() {
    assert_eq!(parse_args(&args(&["--files"])).files, Some(Vec::new()));
}

#[test]
fn named_files_narrow_the_rule_to_both_files() {
    let rule = declared("docs-index-counts");
    let tracked = tracked(&["docs/README.md", "docs/guides/README.md", "docs/other.md"]);
    let named = args(&["docs/README.md", "docs/guides/README.md"]);

    let picked = selected(&rule, &tracked, Some(&named));
    assert_eq!(picked, [&tracked[0], &tracked[1]]);
}

#[test]
fn a_count_in_an_index_line_fails() {
    let rule = declared("docs-index-counts");
    let tracked = tracked(&["docs/README.md"]);
    let named = args(&["docs/README.md"]);
    assert_eq!(
        check(&[rule], &tracked, Some(&named), |_| Some(
            COUNTED_INDEX.into()
        )),
        1
    );
}

#[test]
fn a_clean_index_passes() {
    let rule = declared("docs-index-counts");
    let tracked = tracked(&["docs/README.md"]);
    let named = args(&["docs/README.md"]);
    assert_eq!(
        check(&[rule], &tracked, Some(&named), |_| Some(
            CLEAN_INDEX.into()
        )),
        0
    );
}

#[test]
fn a_named_file_outside_the_rule_or_untracked_selects_nothing_and_passes() {
    let rule = declared("docs-index-counts");
    let tracked = tracked(&["docs/README.md", "apps/app/src/x.ts"]);
    let named = args(&["apps/app/src/x.ts", "docs/deleted.md"]);
    assert_eq!(
        check(&[rule], &tracked, Some(&named), |_| Some(
            COUNTED_INDEX.into()
        )),
        0
    );
}

#[test]
fn without_files_a_rule_that_selects_nothing_still_fails_to_run() {
    let rule = declared("docs-index-counts");
    let tracked = tracked(&["apps/app/src/x.ts"]);
    assert_eq!(check(&[rule], &tracked, None, |_| None), 2);
}
