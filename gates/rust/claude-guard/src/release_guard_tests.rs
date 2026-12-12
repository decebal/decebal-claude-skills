use std::path::{Path, PathBuf};

use super::{held, parse, reason, Freeze};

/// A command run outside any checkout, with no frozen checkout named.
fn held_anywhere(command: &str) -> Option<String> {
    held(command, Path::new("/"), None)
}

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
        assert_eq!(held_anywhere(command).as_deref(), Some(what), "{command}");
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
        assert_eq!(held_anywhere(command), None, "{command}");
    }
}

#[test]
fn a_freeze_file_parses_its_holder_and_expiry() {
    let text = r#"{"holder":"release gate run, ticket 9","checkout":"/r","sha":"98adaea454de","started_at":1,"expires_at":4501,"lowered":[1,2]}"#;
    assert_eq!(
        parse(text),
        Some(Freeze {
            holder: "release gate run, ticket 9".to_owned(),
            checkout: "/r".to_owned(),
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
        checkout: "/r".to_owned(),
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
        assert_eq!(held_anywhere(command).as_deref(), Some(what), "{command}");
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
        assert_eq!(held_anywhere(command), None, "{command}");
    }
}

#[test]
fn a_command_after_a_heredoc_is_still_read() {
    assert_eq!(
        held_anywhere("cat > m.txt <<EOF\nbody\nEOF\ncargo test").as_deref(),
        Some("cargo test")
    );
}

/// Two checkouts side by side under a fresh temp dir: `frozen/` and `other/`,
/// each with a `.git` and a `sub/` directory.
fn two_checkouts(name: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("release-guard-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for repo in ["frozen", "other"] {
        std::fs::create_dir_all(root.join(repo).join(".git")).unwrap();
        std::fs::create_dir_all(root.join(repo).join("sub")).unwrap();
    }
    (root.join("frozen"), root.join("other"))
}

#[test]
fn a_push_from_another_checkout_passes() {
    let (frozen, other) = two_checkouts("other");
    let elsewhere = other.parent().unwrap();
    for (command, cwd) in [
        ("git push -u origin HEAD:feat/x", other.clone()),
        ("git push", other.join("sub")),
        ("cd sub && git push", other.clone()),
        (
            &format!("cd {} && git push", other.display()),
            frozen.clone(),
        ),
        (&format!("git -C {} push", other.display()), frozen.clone()),
        ("git -C ../other push", frozen.clone()),
        (
            &format!("git --git-dir={}/.git push", other.display()),
            frozen.clone(),
        ),
        (
            &format!("git --work-tree {} push", other.display()),
            elsewhere.to_path_buf(),
        ),
    ] {
        assert_eq!(
            held(command, &cwd, Some(&frozen)),
            None,
            "{command} in {cwd:?}"
        );
    }
}

#[test]
fn a_push_from_the_frozen_checkout_is_held() {
    let (frozen, other) = two_checkouts("frozen");
    for (command, cwd) in [
        ("git push -u origin HEAD:feat/x", frozen.clone()),
        ("git push", frozen.join("sub")),
        (&format!("git -C {} push", frozen.display()), other.clone()),
        ("git -C ../frozen/sub push", other.clone()),
        (
            &format!("cd {} && git push", frozen.display()),
            other.clone(),
        ),
        (
            &format!("git --git-dir {}/.git push", frozen.display()),
            other.clone(),
        ),
        (
            &format!("git push && git -C {} push", frozen.display()),
            other.clone(),
        ),
    ] {
        assert_eq!(
            held(command, &cwd, Some(&frozen)).as_deref(),
            Some("git push"),
            "{command} in {cwd:?}"
        );
    }
}

#[test]
fn builds_stay_held_in_every_checkout() {
    let (frozen, other) = two_checkouts("builds");
    for (command, what) in [
        ("cargo build --locked", "cargo build"),
        ("cargo nextest run", "cargo nextest"),
        ("git push && cargo test", "cargo test"),
        ("bun run build", "bun run"),
    ] {
        assert_eq!(
            held(command, &other, Some(&frozen)).as_deref(),
            Some(what),
            "{command}"
        );
    }
}

#[test]
fn a_freeze_without_a_checkout_holds_every_push() {
    let (_, other) = two_checkouts("unnamed");
    assert_eq!(held("git push", &other, None).as_deref(), Some("git push"));
}
