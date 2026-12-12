//! The reclaim job's settings, cooldown, tool allowlist, prompt and plist.

use std::path::{Path, PathBuf};

use gates_config::Config;

use super::{cooldown_left, default_tools, parse_pid_file, plist, prompt, Settings, LABEL};
use crate::disk_guard::{Limits, Volume};

const GIB: u64 = 1024 * 1024 * 1024;

fn low() -> Volume {
    Volume {
        path: PathBuf::from("/System/Volumes/Data"),
        free: 25 * GIB,
        total: 1000 * GIB,
    }
}

#[test]
fn settings_default_and_parse() {
    assert_eq!(Settings::default().every_mins, 60);
    let config = Config::parse(
        "reclaim_every_mins = \"15\"\nreclaim_timeout_mins = \"0\"\nreclaim_claude = \"/opt/claude\"\nreclaim_tools = [\"Read\"]\n",
    )
    .unwrap();
    let s = Settings::from_config(&config);
    assert_eq!(s.every_mins, 15);
    assert_eq!(s.timeout_mins, 1, "a zero deadline is raised to one minute");
    assert_eq!(s.claude, "/opt/claude");
    assert_eq!(s.tools, Some(vec!["Read".to_string()]));
}

#[test]
fn the_cooldown_counts_down_from_the_last_start() {
    assert_eq!(cooldown_left(1_000, 1_000, 60), 3_600);
    assert_eq!(cooldown_left(1_000, 4_000, 60), 600);
    assert_eq!(cooldown_left(1_000, 4_600, 60), 0);
    assert_eq!(cooldown_left(0, 4_600, 60), 0, "never started");
}

#[test]
fn a_dry_run_gets_no_deleting_tool() {
    let report = Path::new("/Users/me/.claude/disk-guard-reclaim-report.md");
    let dry = default_tools(report, true);
    let wet = default_tools(report, false);
    let deleting = [
        "rm ",
        "evict",
        "remove",
        "prune",
        "clean",
        "compact",
        "target-gc run",
    ];
    for t in &dry {
        assert!(!deleting.iter().any(|d| t.contains(d)), "{t}");
    }
    assert!(wet.iter().any(|t| t == "Bash(target-gc run*)"));
    assert!(wet.iter().any(|t| t == "Bash(rtk target-gc run*)"));
    assert!(!wet.iter().any(|t| t.contains("git -C")));
    assert!(!wet.iter().any(|t| t.contains("rm ") || t.contains("find ")));
    assert!(dry
        .iter()
        .any(|t| t == "Edit(//Users/me/.claude/disk-guard-reclaim-report.md)"));
}

#[test]
fn the_prompt_names_the_volume_target_and_report() {
    let report = Path::new("/r.md");
    let p = prompt(&low(), &Limits::default(), report, false);
    assert!(p.contains("/System/Volumes/Data has 25.0 GiB free (2.5%)"));
    assert!(p.contains("above 5% free"));
    assert!(p.contains("/r.md"));
    assert!(!p.contains("DRY RUN"));
    assert!(prompt(&low(), &Limits::default(), report, true).contains("DRY RUN"));
}

#[test]
fn the_plist_runs_disk_reclaim_on_demand_with_the_install_path() {
    let p = plist(
        Path::new("/Users/me/.cargo/bin/claude-guard"),
        Path::new("/tmp/r.log"),
        "/Users/me/.local/bin:/usr/bin",
    );
    assert!(p.contains(LABEL));
    assert!(p.contains(
        "<string>/Users/me/.cargo/bin/claude-guard</string><string>disk-reclaim</string>"
    ));
    assert!(p.contains("<string>/Users/me/.local/bin:/usr/bin</string>"));
    assert!(!p.contains("StartInterval"));
    assert!(!p.contains("RunAtLoad"));
}

#[test]
fn the_pid_file_holds_group_and_runner() {
    assert_eq!(parse_pid_file("4242 4100\n"), Some((4242, 4100)));
    assert_eq!(
        parse_pid_file("4242"),
        None,
        "a file without the runner is stale"
    );
    assert_eq!(parse_pid_file(""), None);
}
