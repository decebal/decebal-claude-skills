use crate::doctor::{recorded_source, registered, unsupported, Registered};
use crate::GUARDS;
use serde_json::json;

fn settings() -> serde_json::Value {
    json!({
        "hooks": {
            "PreToolUse": [
                { "matcher": "Bash", "hooks": [
                    { "type": "command", "command": "rtk hook claude" },
                    { "type": "command", "command": "claude-guard target-guard", "timeout": 5 },
                    { "type": "command", "command": "/Users/x/.cargo/bin/claude-guard future-guard", "timeout": 5 }
                ] }
            ],
            "Stop": [
                { "hooks": [ { "type": "command", "command": "claude-guard ask-gate" } ] }
            ]
        }
    })
}

#[test]
fn registered_finds_claude_guard_hooks_under_any_path() {
    let hooks = registered(&settings());
    let subs: Vec<&str> = hooks.iter().map(|h| h.subcommand.as_str()).collect();
    assert_eq!(subs.len(), 3);
    assert!(subs.contains(&"target-guard"));
    assert!(subs.contains(&"future-guard"));
    assert!(subs.contains(&"ask-gate"));
}

#[test]
fn unsupported_names_only_guards_this_build_lacks() {
    let hooks = registered(&settings());
    let missing = unsupported(&hooks, GUARDS);
    assert_eq!(
        missing,
        vec![&Registered {
            event: "PreToolUse".into(),
            matcher: "Bash".into(),
            subcommand: "future-guard".into(),
        }]
    );
}

#[test]
fn every_guard_in_the_template_exists_in_this_build() {
    let template: serde_json::Value =
        serde_json::from_str(include_str!("../../../../configs/settings.json"))
            .expect("configs/settings.json parses");
    let hooks = registered(&template);
    assert!(!hooks.is_empty());
    assert!(
        unsupported(&hooks, GUARDS).is_empty(),
        "configs/settings.json registers a guard main.rs does not dispatch"
    );
}

#[test]
fn recorded_source_reads_the_cargo_install_record() {
    let crates2 = json!({ "installs": {
        "other 1.0.0 (registry+https://github.com/rust-lang/crates.io-index)": {},
        "claude-guard 0.1.0 (path+file:///w/release-guard/gates/rust/claude-guard)": {}
    }});
    assert_eq!(
        recorded_source(&crates2).as_deref(),
        Some("/w/release-guard/gates/rust/claude-guard")
    );
    assert_eq!(recorded_source(&json!({ "installs": {} })), None);
}
