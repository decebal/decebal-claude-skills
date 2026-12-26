use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::argv::{PiLane, hc_run, valid_hc_name};
use crate::doctor::{PI_RULES_LOCAL, RULES_LOCAL_MAX, lane_path, render_rules};
use crate::sandbox::{self, Vars};

fn vars(private: bool) -> Vars {
    Vars {
        home: "/Users/o".into(),
        lane: "/Users/o/.local/state/hc-route/lanes/L".into(),
        git_objects: (!private).then(|| PathBuf::from("/Users/o/p/.git/objects")),
        share: "/Users/o/.local/share/hc-route".into(),
        rules: "/Users/o/.local/share/hc-route/pi-rules.md".into(),
        guard_dir: "/Users/o/.cargo/bin".into(),
        lock: Some("/Users/o/Library/Application Support/cos/locks".into()),
    }
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn every_lane_shell_is_offline() {
    for (p, _) in sandbox::TEMPLATES {
        let s = sandbox::settings(p, &vars(false)).unwrap();
        assert_eq!(
            strs(&s["network"]["allowedDomains"]),
            Vec::<String>::new(),
            "{p}"
        );
        assert_eq!(s["network"]["allowLocalBinding"], false, "{p}");
        assert_eq!(s["allowPty"], false, "{p}");
        assert!(s["network"].get("allowUnixSockets").is_none(), "{p}");
        assert!(s["network"].get("allowLocalPorts").is_none(), "{p}");
        assert!(
            strs(&s["filesystem"]["allowRead"])
                .iter()
                .any(|x| x == "/Users/o/Library/Application Support/cos/locks"),
            "{p}: the build lock must be readable"
        );
    }
}

#[test]
fn writes_only_under_lane_and_lock() {
    for (p, _) in sandbox::TEMPLATES {
        let v = vars(false);
        let s = sandbox::settings(p, &v).unwrap();
        let lane = v.lane.display().to_string();
        assert_eq!(
            strs(&s["filesystem"]["allowWrite"]),
            [lane.clone(), v.lock.as_ref().unwrap().display().to_string()]
        );
        let deny = strs(&s["filesystem"]["denyWrite"]);
        for f in [
            "task.md",
            "policy.json",
            "sandbox.json",
            "repo/.git/config",
            "repo/.git/hooks",
        ] {
            assert!(deny.contains(&format!("{lane}/{f}")), "{p} {f}");
        }
    }
}

#[test]
fn home_denied_with_exact_read_allowances() {
    let s = sandbox::settings("xai", &vars(false)).unwrap();
    let deny = strs(&s["filesystem"]["denyRead"]);
    assert_eq!(
        deny,
        [
            "/Users/o",
            "/private/tmp",
            "/tmp",
            "/private/var/folders",
            "/Volumes",
            "/Users/Shared"
        ]
    );
    let allow = strs(&s["filesystem"]["allowRead"]);
    let expect = [
        "/Users/o/.local/state/hc-route/lanes/L",
        "/Users/o/p/.git/objects",
        "/Users/o/.rustup",
        "/Users/o/.cargo/bin",
        "/Users/o/.cargo/registry",
        "/Users/o/.cargo/git",
        "/Users/o/.local/share/hc-route",
        "/Users/o/.local/share/hc-route/pi-rules.md",
        "/Users/o/.claude/prod-guard-tokens.txt",
        "/Users/o/.claude/infra-guard-kosher.txt",
        "/Users/o/.cargo/bin",
        "/Users/o/Library/Application Support/cos/locks",
    ];
    assert_eq!(allow, expect);
    let private = sandbox::settings("ollama", &vars(true)).unwrap();
    let allow = strs(&private["filesystem"]["allowRead"]);
    assert!(!allow.iter().any(|a| a.contains(".git/objects")));
    assert!(!private.to_string().contains("${"));
}

#[test]
fn offline_drops_every_network_allowance() {
    let s = sandbox::offline("ollama", &vars(true)).unwrap();
    assert_eq!(strs(&s["network"]["allowedDomains"]), Vec::<String>::new());
    assert!(s["network"].get("allowLocalPorts").is_none());
}

#[test]
fn policy_json_contract() {
    let v = vars(false);
    let p = sandbox::policy("abc", &v, &["rm -rf".to_string()]);
    let lane = v.lane.display().to_string();
    assert_eq!(p["schema"], 1);
    assert_eq!(p["nonce"], "abc");
    assert_eq!(p["repo"], format!("{lane}/repo"));
    assert_eq!(p["report"], format!("{lane}/report.md"));
    assert_eq!(
        strs(&p["writable"]),
        [
            format!("{lane}/repo"),
            format!("{lane}/report.md"),
            format!("{lane}/tmp")
        ]
    );
    assert_eq!(strs(&p["read_allow"])[0], lane);
    assert_eq!(p["infra_guard"], true);
    assert_eq!(strs(&p["deny_prefixes"]), ["rm -rf"]);
}

fn lane_argv(provider: &str, resume: bool) -> Vec<String> {
    hc_run(&PiLane {
        hc_name: "step1-x",
        batch: "b1",
        role: "builder",
        decision_id: "D",
        lane: Path::new("/L"),
        home: Path::new("/Users/o"),
        path_env: "/usr/bin:/bin",
        term: "xterm",
        lang: "C",
        srt: Path::new("/opt/homebrew/bin/srt"),
        pi: Path::new("/opt/homebrew/bin/pi"),
        pi_guard: Path::new("/S/pi-guard.ts"),
        claude_guard: Path::new("/G/claude-guard"),
        rules: Path::new("/R.md"),
        provider,
        model: "m",
        thinking: "high",
        resume,
    })
}

fn pair(v: &[String], a: &str, b: &str) -> bool {
    v.windows(2).any(|w| w[0] == a && w[1] == b)
}

#[test]
fn pi_argv_carries_every_safety_token() {
    for provider in ["openai-codex", "xai", "openrouter", "ollama"] {
        let v = lane_argv(provider, false);
        let env = v.iter().position(|t| t == "/usr/bin/env").unwrap();
        let pi = v.iter().position(|t| t == "/opt/homebrew/bin/pi").unwrap();
        assert_eq!(v[env + 1], "-i");
        assert!(env < pi);
        for (a, b) in [
            ("--pi-guard-srt", "/opt/homebrew/bin/srt"),
            ("--agent-dir", "/L/agent"),
            ("--tools", "read,bash,edit,write"),
            ("-e", "/S/pi-guard.ts"),
            ("--pi-guard-bin", "/G/claude-guard"),
            ("--pi-guard-lane", "/L"),
            ("--append-system-prompt", "/R.md"),
            ("--session-id", "D"),
            ("--tui-mode", "regular"),
            ("--label", "group=b1"),
            ("--label", "role=builder"),
            ("--label", "decision=D"),
        ] {
            assert!(pair(&v, a, b), "{provider}: {a} {b}");
        }
        assert!(pair(&v, "--label", &format!("harness=pi-{provider}")));
        for t in ["-ne", "-na", "--no-mcp", "--offline", "@/L/task.md"] {
            assert!(v.iter().any(|x| x == t), "{provider}: {t}");
        }
        for t in ["-p", "--print", "--keep"] {
            assert!(!v.iter().any(|x| x == t), "{provider}: {t}");
        }
        assert!(v.iter().any(|x| x == "-ns"), "{provider}: -ns");
        assert!(v.iter().any(|x| x == "TMPDIR=/L/tmp"));
    }
    let resume = lane_argv("xai", true);
    assert!(!resume.iter().any(|x| x.starts_with('@')));
    assert!(pair(&resume, "--session-id", "D"));
}

#[test]
fn hc_names_and_lane_path() {
    assert!(valid_hc_name("step1-route_2"));
    assert!(!valid_hc_name("Step1"));
    assert!(!valid_hc_name(""));
    assert!(!valid_hc_name(&"a".repeat(33)));
    let p = lane_path(&[
        Some("/a/bin/pi".into()),
        None,
        Some("/a/bin/node".into()),
        Some("/usr/bin/git".into()),
    ]);
    assert_eq!(p, "/a/bin:/usr/bin:/bin:/usr/sbin:/sbin");
}

#[test]
fn local_rules_fit_under_4kb_and_name_the_essentials() {
    assert!(PI_RULES_LOCAL.len() < RULES_LOCAL_MAX);
    for phrase in [
        "Never push",
        "report.md",
        "No secrets",
        "5 minutes",
        "cos lock run --no-open",
    ] {
        assert!(PI_RULES_LOCAL.contains(phrase), "{phrase}");
    }
}

#[test]
fn remote_rules_inline_every_include() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    std::fs::create_dir_all(dir.join("rules")).unwrap();
    std::fs::write(dir.join("rules/a.md"), "BODY-A").unwrap();
    std::fs::write(dir.join("rules/b.md"), "BODY-B").unwrap();
    std::fs::write(
        dir.join("CLAUDE.md"),
        "# Rules\n@rules/a.md\nprose\n  @rules/b.md\n",
    )
    .unwrap();
    let out = render_rules(dir).unwrap();
    assert!(out.contains("BODY-A") && out.contains("BODY-B"));
    assert!(!out.contains('@'));
    std::fs::write(dir.join("CLAUDE.md"), "@rules/missing.md\n").unwrap();
    assert!(render_rules(dir).is_err());
}
