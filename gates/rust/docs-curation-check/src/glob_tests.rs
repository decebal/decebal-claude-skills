use super::matches;

#[test]
fn a_double_star_crosses_directories_and_matches_zero_of_them() {
    assert!(matches(
        "docs/reports/assets/**",
        "docs/reports/assets/a/b.png"
    ));
    assert!(matches("docs/**/README.md", "docs/README.md"));
    assert!(matches("docs/**/README.md", "docs/guides/x/README.md"));
}

#[test]
fn a_single_star_stays_inside_one_segment() {
    assert!(matches(
        "docs/reports/*.html",
        "docs/reports/2026-01-01-x.html"
    ));
    assert!(!matches(
        "docs/reports/*.html",
        "docs/reports/assets/x.html"
    ));
}

#[test]
fn a_literal_matches_only_itself() {
    assert!(matches("docs/ABOUT.md", "docs/ABOUT.md"));
    assert!(!matches("docs/ABOUT.md", "docs/ABOUT.mdx"));
}

#[test]
fn a_question_mark_is_one_byte_that_is_not_a_slash() {
    assert!(matches("docs/a?c.md", "docs/abc.md"));
    assert!(!matches("docs/a?c.md", "docs/a/c.md"));
}
