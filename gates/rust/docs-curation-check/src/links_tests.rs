use super::{resolve, targets};

#[test]
fn markdown_and_html_targets_are_both_found() {
    let found = targets("see [a](guides/A.md) and <a href=\"b.html\">b</a>");
    let paths: Vec<&str> = found.iter().map(|(_, t)| t.as_str()).collect();
    assert_eq!(paths, ["guides/A.md", "b.html"]);
}

#[test]
fn a_link_title_and_angle_brackets_are_dropped() {
    let found = targets("[a](<x.md>) [b](c.md \"t\")");
    let paths: Vec<&str> = found.iter().map(|(_, t)| t.as_str()).collect();
    assert_eq!(paths, ["x.md", "c.md"]);
}

#[test]
fn links_inside_code_are_examples_and_skipped() {
    let text = "use `<link href=\"fonts.css\">` here\n```\n[x](missing.md)\n```\n[y](real.md)";
    let found = targets(text);
    assert_eq!(found, [(5, "real.md".to_string())]);
}

#[test]
fn relative_targets_resolve_against_the_file_and_a_leading_slash_against_the_root() {
    assert_eq!(
        resolve("docs/guides/A.md", "../decisions/ADR-1.md").as_deref(),
        Some("docs/decisions/ADR-1.md")
    );
    assert_eq!(
        resolve("docs/guides/A.md", "B.md#section").as_deref(),
        Some("docs/guides/B.md")
    );
    assert_eq!(
        resolve("docs/guides/A.md", "/README.md").as_deref(),
        Some("README.md")
    );
}

#[test]
fn urls_anchors_and_templates_are_not_file_links() {
    for target in [
        "https://x.dev/a.md",
        "#top",
        "mailto:a@b.c",
        "{{base}}/a.md",
    ] {
        assert_eq!(resolve("docs/A.md", target), None, "{target}");
    }
}

#[test]
fn a_target_climbing_above_the_root_does_not_resolve() {
    assert_eq!(resolve("README.md", "../../outside.md"), None);
}
