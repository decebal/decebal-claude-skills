use super::{held, parse, reason, Freeze};

#[test]
fn builds_tests_tasks_and_pushes_are_held() {
    for (command, what) in [
        ("cargo test -p foo", "cargo test"),
        ("cargo +nightly clippy --all-targets", "cargo clippy"),
        ("rtk cargo nextest run", "cargo nextest"),
        ("timeout -k 15 300 cargo build --locked", "cargo build"),
        ("RUST_LOG=debug cargo run -p x", "cargo run"),
        ("bun run --cwd apps/web build", "bun run"),
        ("bunx vitest run", "bunx"),
        ("task gates -- --all", "task gates"),
        ("git fetch && git push -u origin HEAD:feat/x", "git push"),
        ("cd /repo && /usr/bin/env cargo check", "cargo check"),
    ] {
        assert_eq!(held(command).as_deref(), Some(what), "{command}");
    }
}

#[test]
fn reading_editing_and_git_bookkeeping_pass() {
    for command in [
        "git status --porcelain",
        "git commit -q -F msg.txt",
        "cargo --version",
        "cargo metadata --format-version 1",
        "bun --version",
        "grep -rn cargo src",
        "gh pr view 12",
        "ls target",
    ] {
        assert_eq!(held(command), None, "{command}");
    }
}

#[test]
fn a_freeze_file_parses_its_holder_and_expiry() {
    let text = r#"{"holder":"release gate run, ticket 9","checkout":"/r","sha":"98adaea454de","started_at":1,"expires_at":4501,"lowered":[1,2]}"#;
    assert_eq!(
        parse(text),
        Some(Freeze {
            holder: "release gate run, ticket 9".to_owned(),
            sha: "98adaea454de".to_owned(),
            expires_at: 4501,
        })
    );
    assert_eq!(parse("{}"), None);
    assert_eq!(parse("garbage"), None);
}

#[test]
fn the_reason_names_the_holder_the_command_and_the_time_left() {
    let freeze = Freeze {
        holder: "release gate run, ticket 9".to_owned(),
        sha: "98adaea454de3d63".to_owned(),
        expires_at: 1_000 + 61,
    };
    let text = reason(&freeze, "cargo test", 1_000);
    assert!(text.contains("ticket 9"), "{text}");
    assert!(
        text.contains("98adaea45,") || text.contains("98adaea45)"),
        "{text}"
    );
    assert!(text.contains("`cargo test`"), "{text}");
    assert!(text.contains("in 2 min"), "{text}");
}

#[test]
fn global_flags_wrappers_and_rtk_subcommands_do_not_hide_the_command() {
    for (command, what) in [
        ("RUSTFLAGS=\"-D warnings\" cargo clippy", "cargo clippy"),
        ("git -C /repo push origin HEAD:x", "git push"),
        ("git -c core.x=y push", "git push"),
        ("cargo -Z unstable-options test", "cargo test"),
        ("bun --cwd apps/web run build", "bun run"),
        ("rtk err bun run quality", "bun run"),
        ("rtk proxy cargo test", "cargo test"),
        ("nice -n 10 cargo build", "cargo build"),
        ("time -p cargo check", "cargo check"),
        ("env -i PATH=/bin cargo test", "cargo test"),
        ("gtimeout --foreground -k 15 300 task gates", "task gates"),
    ] {
        assert_eq!(held(command).as_deref(), Some(what), "{command}");
    }
}

#[test]
fn quoted_text_and_heredoc_bodies_are_data() {
    for command in [
        "gh pr create --title x --body \"a; cargo test\"",
        "git commit -q -m 'fix: task runner; npm note'",
        "git commit -F- <<'EOF'\ntask done\nnpm ci\nEOF",
        "cat > notes.md <<EOF\ncargo build\nEOF\nls",
    ] {
        assert_eq!(held(command), None, "{command}");
    }
}

#[test]
fn a_command_after_a_heredoc_is_still_read() {
    assert_eq!(
        held("cat > m.txt <<EOF\nbody\nEOF\ncargo test").as_deref(),
        Some("cargo test")
    );
}
