//! Thresholds, overrides, the "Continue anyway" answer, and the launchd plist.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use gates_config::Config;
use serde_json::json;

use super::{
    bare_argv0, chose_continue, decide, deny_reason, descends_from, format_overrides, frees_space,
    parse_overrides, parse_parents, parse_pids, plist, under_floor, Limits, Verdict, Volume,
    CONTINUE,
};

const GIB: u64 = 1024 * 1024 * 1024;

fn vol(path: &str, free_gib: u64, total_gib: u64) -> Volume {
    Volume {
        path: PathBuf::from(path),
        free: free_gib * GIB,
        total: total_gib * GIB,
    }
}

fn none() -> BTreeMap<PathBuf, f64> {
    BTreeMap::new()
}

#[test]
fn plenty_of_space_allows_silently() {
    let vols = [
        vol("/System/Volumes/Data", 400, 926),
        vol("/Volumes/X", 300, 931),
    ];
    assert_eq!(
        decide("Bash", &vols, &Limits::default(), &none()),
        Verdict::Allow
    );
}

#[test]
fn under_warn_but_over_floor_warns_and_runs() {
    let vols = [vol("/Volumes/Extreme Pro", 41, 931)];
    let Verdict::Warn(text) = decide("Bash", &vols, &Limits::default(), &none()) else {
        panic!("expected a warning");
    };
    assert!(
        text.contains("/Volumes/Extreme Pro has 41.0 GiB free (4.4%)"),
        "{text}"
    );
}

#[test]
fn under_floor_denies_every_tool_but_the_question_and_read() {
    let vols = [vol("/Volumes/Extreme Pro", 15, 931)];
    let limits = Limits::default();
    for tool in ["Bash", "Write", "Edit", "Agent", "WebFetch"] {
        assert!(
            matches!(decide(tool, &vols, &limits, &none()), Verdict::Deny(_)),
            "{tool}"
        );
    }
    for tool in ["AskUserQuestion", "Read"] {
        assert!(
            !matches!(decide(tool, &vols, &limits, &none()), Verdict::Deny(_)),
            "{tool}"
        );
    }
}

#[test]
fn the_worst_volume_is_the_one_named() {
    let vols = [
        vol("/System/Volumes/Data", 400, 926),
        vol("/Volumes/X", 9, 931),
    ];
    let Verdict::Deny(reason) = decide("Bash", &vols, &Limits::default(), &none()) else {
        panic!("expected a deny");
    };
    assert!(reason.contains("/Volumes/X"), "{reason}");
}

#[test]
fn the_warning_names_the_fullest_volume_not_the_first() {
    let vols = [
        vol("/System/Volumes/Data", 44, 926),
        vol("/Volumes/X", 20, 931),
    ];
    let Verdict::Warn(text) = decide("Bash", &vols, &Limits::default(), &none()) else {
        panic!("expected a warning");
    };
    assert!(text.contains("/Volumes/X"), "{text}");
}

#[test]
fn an_override_holds_until_the_volume_drops_below_it() {
    let limits = Limits::default();
    let mut overrides = none();
    overrides.insert(PathBuf::from("/Volumes/X"), 1.0);
    let at_1_5 = [Volume {
        path: PathBuf::from("/Volumes/X"),
        free: 15,
        total: 1000,
    }];
    assert!(under_floor(&at_1_5, &limits, &overrides).is_empty());
    let at_0_9 = [Volume {
        path: PathBuf::from("/Volumes/X"),
        free: 9,
        total: 1000,
    }];
    assert_eq!(under_floor(&at_0_9, &limits, &overrides).len(), 1);
}

#[test]
fn an_override_for_one_volume_does_not_cover_another() {
    let mut overrides = none();
    overrides.insert(PathBuf::from("/Volumes/A"), 0.5);
    let vols = [Volume {
        path: PathBuf::from("/Volumes/B"),
        free: 15,
        total: 1000,
    }];
    assert_eq!(under_floor(&vols, &Limits::default(), &overrides).len(), 1);
}

#[test]
fn overrides_round_trip_through_the_file_format() {
    let mut overrides = none();
    overrides.insert(PathBuf::from("/Volumes/Extreme Pro"), 1.42);
    overrides.insert(PathBuf::from("/System/Volumes/Data"), 0.5);
    let text = format_overrides(&overrides);
    assert_eq!(parse_overrides(&text), overrides);
    assert!(parse_overrides("garbage\n\t\nx\t/y").is_empty());
}

#[test]
fn a_zero_sized_volume_never_trips() {
    let vols = [Volume {
        path: PathBuf::from("/dev/fake"),
        free: 0,
        total: 0,
    }];
    assert_eq!(
        decide("Bash", &vols, &Limits::default(), &none()),
        Verdict::Allow
    );
}

#[test]
fn the_config_overrides_thresholds_and_lists() {
    let config = Config::parse(
        "warn_pct = \"10\"\nfloor_pct = \"3\"\npause_pct = \"1.5\"\npause_procs = [\"cargo\"]\nvolumes = [\"/mnt/data\"]\n",
    )
    .unwrap();
    let limits = Limits::from_config(&config);
    assert_eq!((limits.warn, limits.floor, limits.pause), (10.0, 3.0, 1.5));
    assert_eq!(limits.pause_procs, vec!["cargo"]);
    assert_eq!(limits.volumes, Some(vec![PathBuf::from("/mnt/data")]));
}

#[test]
fn an_unparseable_threshold_keeps_its_default() {
    let config = Config::parse("floor_pct = \"two\"\n").unwrap();
    assert_eq!(Limits::from_config(&config).floor, 2.0);
}

fn question(text: &str) -> serde_json::Value {
    json!([{ "question": text, "header": "Disk floor", "options": [
        { "label": "Free space first (Recommended)" }, { "label": CONTINUE }, { "label": "Stop this session" }
    ] }])
}

#[test]
fn continue_is_read_from_the_answers_map() {
    let q = "disk-guard: /Volumes/X is at 1.9% free. How to proceed?";
    let payload = json!({ "tool_input": { "questions": question(q), "answers": { q: CONTINUE } } });
    assert!(chose_continue(&payload));
}

#[test]
fn continue_is_read_from_a_text_tool_response() {
    let q = "disk-guard: /Volumes/X is at 1.9% free. How to proceed?";
    let payload = json!({
        "tool_input": { "questions": question(q) },
        "tool_response": format!("Your questions have been answered: \"{q}\"=\"{CONTINUE}\".")
    });
    assert!(chose_continue(&payload));
}

#[test]
fn the_option_list_alone_is_not_an_answer() {
    let q = "disk-guard: /Volumes/X is at 1.9% free. How to proceed?";
    let payload = json!({
        "tool_input": { "questions": question(q), "answers": { q: "Free space first (Recommended)" } }
    });
    assert!(!chose_continue(&payload));
}

#[test]
fn a_question_the_guard_did_not_ask_is_ignored() {
    let q = "Ship the release now?";
    let payload = json!({ "tool_input": { "questions": question(q), "answers": { q: CONTINUE } } });
    assert!(!chose_continue(&payload));
}

#[test]
fn the_deny_reason_carries_the_question_to_ask() {
    let r = deny_reason(&vol("/Volumes/Extreme Pro", 15, 931), &Limits::default());
    for part in [
        "AskUserQuestion",
        "disk-guard",
        CONTINUE,
        "Disk floor",
        "/Volumes/Extreme Pro",
    ] {
        assert!(r.contains(part), "{part} missing from: {r}");
    }
}

#[test]
fn pgrep_output_parses_to_pids() {
    assert_eq!(parse_pids("123\n 456 \n\nabc\n"), vec![123, 456]);
}

#[test]
fn the_plist_runs_disk_watch_every_30_seconds() {
    let p = plist(
        Path::new("/Users/me/.cargo/bin/claude-guard"),
        Path::new("/tmp/w.log"),
    );
    assert!(
        p.contains("<string>/Users/me/.cargo/bin/claude-guard</string><string>disk-watch</string>")
    );
    assert!(p.contains("<key>StartInterval</key><integer>30</integer>"));
    assert!(p.contains("com.claude-guard.disk-watch"));
}

#[test]
fn cleanup_commands_pass_the_floor() {
    let limits = Limits::default();
    for cmd in [
        "target-gc run",
        "cargo clean",
        "git -C ~/Projects/x worktree remove /tmp/wt",
        "rm -rf ~/Library/Caches/pnpm",
        "du -sh ~/Projects/* 2>/dev/null | sort -h",
        "cd ~/Projects/x && cargo clean && df -h /",
        "find /tmp -name '*.log' -delete",
        "brew cleanup -s; pnpm store prune",
        "git worktree remove /tmp/wt && git worktree prune",
    ] {
        assert!(frees_space(cmd, &limits), "{cmd}");
    }
}

#[test]
fn anything_that_writes_stays_blocked_at_the_floor() {
    let limits = Limits::default();
    for cmd in [
        "cargo build",
        "rm -rf target && cargo build",
        "du -sh * > sizes.txt",
        "find . -name x -exec cp {} /tmp ';'",
        "git commit -m 'worktree remove'",
        "rm $(cargo build --message-format short)",
        "npm install",
        "",
        "cargo test -- clean",
        "git clone https://x/y status",
        "docker run ubuntu system prune",
        "echo cargo build | xargs env",
        "env -P rm cargo build",
        "FOO=1 cargo build",
        "ls $( (cargo build) )",
        "ls; rg --pre ./build.sh . src",
        "sort -o copy.bin huge.log",
        "find / -fprint0 /tmp/all",
        "git log -p --output=thesis.md",
        "cat <<EOF > x",
        "find . -e${U}xec dd if=/dev/zero of=big ';'",
        "find . $'\\x2dexec' dd ';'",
        "sort -${U}o big in.txt",
        "sort -S 1 --compress-program=sh script.txt",
        "git -C repo ls-remote --upload-pack='dd;:' .",
        "grep \"x\nls \" ; dd if=/dev/zero of=big ; ls \"\nls \"",
        "find . \\\ngrep -maxdepth 0 -exec dd ';'",
        "find . -ex?c dd ';'",
        "rm -rf ~/{a,b}",
    ] {
        assert!(!frees_space(cmd, &limits), "{cmd}");
    }
}

#[test]
fn the_reclaim_line_and_freeing_list_come_from_config() {
    let config = Config::parse("reclaim_pct = \"4\"\nfreeing_cmds = [\"df\"]\n").unwrap();
    let limits = Limits::from_config(&config);
    assert_eq!(limits.reclaim, 4.0);
    assert!(frees_space("df -h", &limits));
    assert!(!frees_space("target-gc run", &limits));
    assert_eq!(Limits::default().reclaim, 3.0);
}

#[test]
fn ancestry_spares_the_reclaim_tree_only() {
    let parents = parse_parents("  1 0\n100 1\n200 100\n300 200\n400 1\n");
    assert!(descends_from(300, 100, &parents));
    assert!(descends_from(100, 100, &parents));
    assert!(!descends_from(400, 100, &parents));
    assert!(!descends_from(999, 100, &parents));
}

#[test]
fn a_rustup_path_cleanup_is_recognised() {
    let limits = Limits::default();
    let args = "/Users/me/.rustup/toolchains/1.95-aarch64-apple-darwin/bin/cargo clean -p x";
    assert!(!frees_space(args, &limits));
    assert!(frees_space(&bare_argv0(args), &limits));
    assert_eq!(bare_argv0("/bin/df"), "df");
}
