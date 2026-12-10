use super::{has_extension, is_comment, scan, Rule};
use regex::Regex;

fn rule(patterns: &[&str]) -> Rule {
    Rule {
        name: "test".into(),
        roots: vec!["src/".into()],
        files: Vec::new(),
        extensions: vec!["rs".into()],
        patterns: patterns.iter().map(|p| Regex::new(p).unwrap()).collect(),
        home: Vec::new(),
        except: Vec::new(),
        include_comments: false,
        skip_tests: false,
        join_use_statements: false,
        why: "because".into(),
    }
}

#[test]
fn a_multiline_use_is_read_as_one_statement_when_the_rule_asks() {
    let mut r = rule(&[r"\buse std::fs::\{[^}]*\bwrite\b"]);
    r.join_use_statements = true;
    let text = "use std::fs::{\n    self,\n    write,\n};\nfn main() {}\n";

    let hits = scan("src/a.rs", text, &r);

    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].line, 1);
}

#[test]
fn a_multiline_use_is_not_joined_by_default() {
    let text = "use std::fs::{\n    write,\n};\n";

    assert!(scan("src/a.rs", text, &rule(&[r"use std::fs::\{[^}]*write"])).is_empty());
}

#[test]
fn a_joined_rule_still_reads_single_line_statements_and_following_lines() {
    let mut r = rule(&[r"\bsymlink\("]);
    r.join_use_statements = true;
    let text = "use a::b;\nsymlink(a, b);\n";

    let hits = scan("src/a.rs", text, &r);

    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].line, 2);
}

#[test]
fn a_use_ending_in_a_trailing_comment_is_closed_and_the_next_line_read_alone() {
    let mut r = rule(&[r"\bsymlink\("]);
    r.join_use_statements = true;
    let text = "use a::b; // why\nsymlink(a, b);\n";

    let hits = scan("src/a.rs", text, &r);

    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].line, 2);

    r.except = vec![Regex::new(r"^use a").unwrap()];
    assert_eq!(scan("src/a.rs", text, &r).len(), 1);
}

#[test]
fn a_comment_line_inside_a_joined_use_is_not_read_when_comments_are_off() {
    let mut r = rule(&[r"\bwrite\b"]);
    r.join_use_statements = true;
    let text = "use std::fs::{ // write\n    // write,\n    self, // write\n};\n";

    assert!(scan("src/a.rs", text, &r).is_empty());

    r.include_comments = true;
    assert_eq!(scan("src/a.rs", text, &r).len(), 1);
}

#[test]
fn flags_a_banned_symbol_on_a_code_line() {
    let hits = scan("src/a.rs", "use keyring;\n", &rule(&[r"use\s+keyring"]));
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].line, 1);
}

#[test]
fn a_comment_naming_the_symbol_is_not_a_violation() {
    let text = "// never `use keyring` here\n/* use keyring */\n * use keyring\n";
    assert!(scan("src/a.rs", text, &rule(&[r"use\s+keyring"])).is_empty());
}

#[test]
fn include_comments_opts_back_in() {
    let mut r = rule(&[r"use\s+keyring"]);
    r.include_comments = true;
    assert_eq!(scan("src/a.rs", "// use keyring\n", &r).len(), 1);
}

#[test]
fn reports_every_matching_line_not_just_the_first() {
    let text = "use keyring;\nlet e = keyring::Entry::new();\n";
    let hits = scan(
        "src/a.rs",
        text,
        &rule(&[r"use\s+keyring", r"keyring::Entry"]),
    );
    assert_eq!(hits.len(), 2);
}

#[test]
fn roots_select_by_prefix() {
    let r = rule(&[""]);
    assert!(r.selects("src/a.rs"));
    assert!(!r.selects("other/a.rs"));
}

#[test]
fn a_home_file_is_not_scanned_and_every_other_file_is() {
    let mut r = rule(&[""]);
    r.home = vec!["src/tokens.rs".into()];
    assert!(!r.selects("src/tokens.rs"));
    assert!(r.selects("src/other.rs"));
}

#[test]
fn an_except_line_is_not_a_hit_and_a_neighbouring_line_is() {
    let mut r = rule(&[r"[0-9]+ms"]);
    r.except = vec![Regex::new(r"^\s*--motion-[a-z]+\s*:").unwrap()];
    let hits = scan("src/a.rs", "  --motion-exit: 160ms;\n  --ttl: 460ms;\n", &r);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].line, 2);
}

#[test]
fn extensions_filter_out_other_languages() {
    let r = rule(&[""]);
    assert!(!r.selects("src/a.ts"));
}

#[test]
fn an_explicit_file_list_selects_only_those_files() {
    let mut r = rule(&[""]);
    r.roots = Vec::new();
    r.files = vec!["src/guarded.rs".into()];
    assert!(r.selects("src/guarded.rs"));
    assert!(!r.selects("src/other.rs"));
}

#[test]
fn no_roots_and_no_files_means_every_file_of_the_extension() {
    let mut r = rule(&[""]);
    r.roots = Vec::new();
    assert!(r.selects("anywhere/a.rs"));
}

#[test]
fn comment_openers_cover_the_languages_these_gates_read() {
    assert!(is_comment("  // rust"));
    assert!(is_comment("  # shell"));
    assert!(is_comment("  <!-- html -->"));
    assert!(!is_comment("let x = 1; // trailing"));
}

#[test]
fn tests_are_scanned_by_default_because_a_banned_api_is_banned_there_too() {
    let r = rule(&[""]);
    assert!(r.selects("src/thing_tests.rs"));
}

#[test]
fn skip_tests_drops_every_test_convention() {
    let mut r = rule(&[""]);
    r.skip_tests = true;
    assert!(!r.selects("src/thing_tests.rs"));
    assert!(!r.selects("src/thing/tests.rs"));
    assert!(!r.selects("src/tests/helper.rs"));
    assert!(r.selects("src/thing.rs"));
}

#[test]
fn skip_tests_does_not_drop_a_file_that_merely_contains_test() {
    let mut r = rule(&[""]);
    r.skip_tests = true;
    assert!(r.selects("src/attestations.rs"));
    assert!(r.selects("src/latest.rs"));
}

#[test]
fn extension_match_is_exact_not_a_suffix() {
    assert!(has_extension("a.rs", &["rs".into()]));
    assert!(!has_extension("a.rss", &["rs".into()]));
    assert!(!has_extension("norsextension", &["rs".into()]));
}
