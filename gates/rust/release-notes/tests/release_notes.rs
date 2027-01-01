use release_notes::{
    body, check, drafted_through, missing_since_draft, parse_log, render, with_late_notes, Commit,
    Note, NEEDS_A_NOTE,
};

fn commit(message: &str) -> Commit {
    Commit::parse("0123456789abcdef", message)
}

#[test]
fn a_feat_commit_without_a_trailer_fails() {
    let c = commit("feat(gtm): show the brief\n\nBody text.\n");
    assert_eq!(c.note, Note::Missing);
    assert!(check(&c).is_some());
}

#[test]
fn a_note_cut_off_with_an_ellipsis_fails() {
    for tail in ["...", "…"] {
        let c = commit(&format!(
            "fix(home): hide empty steps\n\nWhy.\n\nRelease-note: Needs you now hides steps that found nothing new and m{tail}\n"
        ));
        let why = check(&c).expect("a cut-off note is refused");
        assert!(why.contains("cut"), "{why}");
    }
}

#[test]
fn a_fix_commit_with_a_note_passes_and_keeps_every_line() {
    let c = commit(
        "fix(vault): offer a fresh start\n\nWhy.\n\nRelease-note: Lost codes now offer a fresh start.\nrelease-note: A second line.\nCo-Authored-By: X <x@y>\n",
    );
    assert_eq!(
        c.note,
        Note::Lines(vec![
            "Lost codes now offer a fresh start.".into(),
            "A second line.".into()
        ])
    );
    assert!(check(&c).is_none());
}

#[test]
fn a_wrapped_note_keeps_its_continuation_lines() {
    let indented = commit(
        "fix: x\n\nRelease-note: Lost recovery codes now offer a fresh start instead of\n  a dead end.\nCo-Authored-By: X <x@y>\n",
    );
    let flush = commit(
        "fix: x\n\nRelease-note: Lost recovery codes now offer a fresh start instead of\na dead end.\n",
    );
    let expected = Note::Lines(vec![
        "Lost recovery codes now offer a fresh start instead of a dead end.".into(),
    ]);
    assert_eq!(indented.note, expected);
    assert_eq!(flush.note, expected);
}

#[test]
fn release_note_none_passes_and_renders_nothing() {
    let c = commit("fix(ci): pin a runner\n\nRelease-note: none\n");
    assert_eq!(c.note, Note::None);
    assert!(check(&c).is_none());
    assert!(!render("1.0.0", &[c], "abc").contains("pin a runner"));
}

#[test]
fn a_trailer_outside_the_last_paragraph_does_not_count() {
    let c = commit("feat: x\n\nRelease-note: buried\n\nMore prose after it.\n");
    assert_eq!(c.note, Note::Missing);
}

#[test]
fn a_subject_only_message_has_no_trailer() {
    assert_eq!(commit("feat: Release-note: sneaky").note, Note::Missing);
}

#[test]
fn other_types_and_wip_subjects_need_no_note() {
    for subject in [
        "chore: bump version to 1.3.38",
        "docs(reports): a report",
        "refactor!: move a module",
        "fixup! feat: x",
        "Revert \"feat: x\"",
        "a plain subject",
    ] {
        assert!(check(&commit(subject)).is_none(), "{subject}");
    }
    assert!(check(&commit("feat!: breaking")).is_some());
    assert!(check(&commit("fix(a-b): scoped")).is_some());
}

#[test]
fn git_comment_lines_and_the_scissors_are_ignored() {
    let c = commit(
        "feat: x\n\nRelease-note: Shown.\n# Please enter the commit message\n# ------------------------ >8\nRelease-note: from the diff\n",
    );
    assert_eq!(c.note, Note::Lines(vec!["Shown.".into()]));
}

#[test]
fn render_groups_new_and_fixed_and_lists_what_still_needs_a_note() {
    let commits = vec![
        Commit::parse("aaaaaaaaaaaa", "feat: a\n\nRelease-note: New thing.\n"),
        Commit::parse("bbbbbbbbbbbb", "fix: b\n\nRelease-note: Fixed thing.\n"),
        Commit::parse("cccccccccccc", "fix(x): no note yet\n"),
        Commit::parse("dddddddddddd", "chore: ignored\n"),
    ];
    let out = render("Acme 1.3.38", &commits, "dddddddddddd");
    assert_eq!(
        out,
        format!(
            "# Acme 1.3.38\n\n<!-- release-notes: drafted through dddddddddddd -->\n\n## New\n\n- New thing.\n\n## Fixed\n\n- Fixed thing.\n\n{NEEDS_A_NOTE}\n\n- `ccccccccc` fix(x): no note yet\n"
        )
    );
    assert_eq!(drafted_through(&out).as_deref(), Some("dddddddddddd"));
}

#[test]
fn render_says_so_when_nothing_is_user_facing() {
    let out = render("Acme 1.0.1", &[commit("chore: x")], "abc");
    assert_eq!(
        out,
        "# Acme 1.0.1\n\n<!-- release-notes: drafted through abc -->\n\nNo user-facing changes in this release.\n"
    );
}

#[test]
fn body_drops_the_title_the_marker_and_pending_notes_without_refusing() {
    let notes = render(
        "1.0.0",
        &[
            commit("feat: a\n\nRelease-note: A.\n"),
            commit("feat: no note\n"),
        ],
        "abc",
    );
    assert_eq!(body(&notes), "## New\n\n- A.");
    assert_eq!(
        body("# Acme 1.0.0\n\n## Fixed\n\n- B.\n"),
        "## Fixed\n\n- B."
    );
}

#[test]
fn only_a_late_commit_with_no_trailer_is_missing() {
    let later = vec![
        Commit::parse("aaaaaaaaaaaa", "feat: late\n\nRelease-note: Late thing.\n"),
        Commit::parse("bbbbbbbbbbbb", "fix: no note\n"),
        Commit::parse("cccccccccccc", "fix: internal\n\nRelease-note: none\n"),
        Commit::parse("dddddddddddd", "docs: notes\n"),
    ];
    assert_eq!(
        missing_since_draft(&later),
        vec!["`bbbbbbbbb` fix: no note"]
    );
}

#[test]
fn late_notes_join_the_end_of_their_section() {
    let later = vec![
        commit("fix(workflows): stop\n\nRelease-note: Stopped runs show as Stopped.\n"),
        commit("feat: late\n\nRelease-note: A late feature.\n"),
        commit("fix: internal\n\nRelease-note: none\n"),
        commit("chore: bump\n"),
    ];
    assert_eq!(
        with_late_notes("## New\n\n- A.\n\n## Fixed\n\n- B.", &later),
        "## New\n\n- A.\n- A late feature.\n\n## Fixed\n\n- B.\n- Stopped runs show as Stopped."
    );
}

#[test]
fn a_late_note_opens_its_section_when_the_body_has_none() {
    let later = vec![commit("fix: x\n\nRelease-note: Fixed X.\n")];
    assert_eq!(
        with_late_notes("## New\n\n- A.", &later),
        "## New\n\n- A.\n\n## Fixed\n\n- Fixed X."
    );
    assert_eq!(
        with_late_notes("No user-facing changes in this release.", &later),
        "## Fixed\n\n- Fixed X."
    );
    assert_eq!(with_late_notes("## New\n\n- A.", &[]), "## New\n\n- A.");
}

#[test]
fn parse_log_reads_git_records() {
    let log = "aaa\0feat: one\n\nRelease-note: One.\n\u{1e}\nbbb\0chore: two\n\u{1e}";
    let commits = parse_log(log);
    assert_eq!(commits.len(), 2);
    assert_eq!(commits[0].sha, "aaa");
    assert_eq!(commits[0].note, Note::Lines(vec!["One.".into()]));
    assert_eq!(commits[1].subject, "chore: two");
}
