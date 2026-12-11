//! Sibling test file (rules/testing-gates.md — no inline test modules).

use super::*;
use serde_json::json;

fn slash() -> &'static [&'static str] {
    markers_for("a.ts").unwrap()
}

#[test]
fn picks_the_marker_set_by_extension() {
    assert_eq!(markers_for("a.rs"), markers_for("a.ts"));
    assert_eq!(markers_for("a.py"), Some(&["#"][..]));
    assert_eq!(markers_for("a.pug"), Some(&["//-", "//"][..]));
    // `#` opens a comment in shell but names a private field in TypeScript,
    // which is the whole reason the sets differ.
    assert!(!markers_for("a.ts").unwrap().contains(&"#"));
}

#[test]
fn a_file_type_with_no_marker_set_is_out_of_scope() {
    assert_eq!(markers_for("a.md"), None);
    assert_eq!(markers_for("LICENSE"), None);
}

#[test]
fn flags_a_line_leading_comment() {
    let found = comment_lines("// set up the listener\nconst a = 1", slash());
    assert_eq!(found, vec!["// set up the listener"]);
}

#[test]
fn a_marker_inside_a_line_is_not_a_comment() {
    let found = comment_lines("const u = \"https://x.dev\"", slash());
    assert!(found.is_empty());
}

#[test]
fn doc_comments_are_api_surface_and_are_left_alone() {
    let src = "/// doc\n//! module doc\n/** jsdoc */\n#!/usr/bin/env bash\n// narration";
    assert_eq!(comment_lines(src, slash()), vec!["// narration"]);
}

#[test]
fn indented_comments_still_count() {
    let found = comment_lines("    // indented", slash());
    assert_eq!(found.len(), 1);
}

#[test]
fn the_line_count_is_capped() {
    let src = "// x\n".repeat(60);
    assert_eq!(comment_lines(&src, slash()).len(), MAX_LINES);
}

#[test]
fn collects_every_shape_of_added_text() {
    let input = json!({
        "new_string": "// a",
        "content": "// b",
        "edits": [{"new_string": "// c"}, {"new_string": "// d"}]
    });
    assert_eq!(comment_lines(&added_text(&input), slash()).len(), 4);
}

#[test]
fn an_input_with_no_added_text_yields_nothing() {
    assert_eq!(added_text(&json!({"file_path": "a.ts"})), "");
}

fn transcript(entries: &[Value]) -> String {
    entries
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

fn prompt(text: &str) -> Value {
    json!({"type": "user", "message": {"content": text}})
}

fn edit(path: &str, new_string: &str) -> Value {
    json!({"type": "assistant", "message": {"content": [
        {"type": "tool_use", "name": "Edit",
         "input": {"file_path": path, "new_string": new_string}}
    ]}})
}

fn tool_result() -> Value {
    json!({"type": "user", "message": {"content": [
        {"type": "tool_result", "content": "ok"}
    ]}})
}

#[test]
fn only_edits_since_the_last_prompt_count() {
    let t = transcript(&[
        prompt("first"),
        edit("old.ts", "// earlier turn"),
        tool_result(),
        prompt("second"),
        edit("a.ts", "// this turn"),
        tool_result(),
        edit("b.rs", "let x = 1;"),
    ]);
    let found = findings(&turn_edits(t.as_bytes()));
    assert_eq!(found, vec![("a.ts".into(), vec!["// this turn".into()])]);
}

#[test]
fn a_tool_result_does_not_reset_the_turn() {
    let t = transcript(&[
        prompt("go"),
        edit("a.ts", "// one"),
        tool_result(),
        edit("a.ts", "// two"),
    ]);
    let found = findings(&turn_edits(t.as_bytes()));
    assert_eq!(
        found,
        vec![("a.ts".into(), vec!["// one".into(), "// two".into()])]
    );
}

#[test]
fn files_with_no_marker_set_are_skipped() {
    let t = transcript(&[prompt("go"), edit("README.md", "// not code")]);
    assert!(findings(&turn_edits(t.as_bytes())).is_empty());
}

#[test]
fn the_cap_applies_across_files() {
    let many = "// x\n".repeat(30);
    let edits = vec![
        ("a.ts".to_string(), many.clone()),
        ("b.ts".to_string(), many),
    ];
    let total: usize = findings(&edits).iter().map(|(_, l)| l.len()).sum();
    assert_eq!(total, MAX_LINES);
}

#[test]
fn the_reason_carries_the_count_the_paths_and_the_lines() {
    let out = reason(&[("src/a.ts".into(), vec!["// one".into(), "// two".into()])]);
    assert!(out.contains("added 2 comment line(s)"));
    assert!(out.contains("src/a.ts\n// one\n// two"));
    assert!(!out.contains("Would a reader"), "{out}");
}
