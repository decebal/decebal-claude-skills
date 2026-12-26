use crate::policy::{Input, Manual, Runtime, agrees, decide, matches_pattern};

fn patterns() -> Vec<String> {
    crate::config::Runtimes::builtin()
        .policy
        .shared_state_patterns
}

const ROLES: [&str; 5] = ["builder", "tester", "reviewer", "scout", "orchestrator"];
const TIERS: [&str; 3] = ["rock", "sand", "water"];
const MANUALS: [&str; 6] = [
    "claude",
    "pi:openai-codex:gpt-6.2-sol",
    "pi:xai:grok-4.7",
    "pi:ollama:qwen3.6-64k",
    "pi:nowhere:m",
    "pi:google-ai-ultra:x",
];

#[test]
fn safety_invariant_over_every_step1_input() {
    let pats = patterns();
    let writes_sets: [Vec<String>; 4] = [
        vec![],
        vec!["commit".into()],
        vec!["commit".into(), "push".into()],
        vec!["push".into()],
    ];
    let mut cases = 0u32;
    for role in ROLES {
        for tier in TIERS {
            for writes in &writes_sets {
                for private in [false, true] {
                    for goal_blank in [false, true] {
                        for done_blank in [false, true] {
                            for hit in 0..5 {
                                for lane_ok in [true, false] {
                                    for killed in [false, true] {
                                        for template in [false, true] {
                                            for ollama_ready in [true, false] {
                                                for m in MANUALS {
                                                    cases += 1;
                                                    let word = |i| {
                                                        if hit == i { " then push it" } else { "" }
                                                    };
                                                    let goal = if goal_blank {
                                                        " ".to_string()
                                                    } else {
                                                        format!("add parser{}", word(1))
                                                    };
                                                    let done = if done_blank {
                                                        String::new()
                                                    } else {
                                                        format!("tests pass{}", word(2))
                                                    };
                                                    let task = format!("write code{}", word(3));
                                                    let lane = format!("owns src{}", word(4));
                                                    let manual = Manual::parse(m).unwrap();
                                                    let a = decide(&Input {
                                                        killed,
                                                        template,
                                                        private,
                                                        role,
                                                        tier,
                                                        writes,
                                                        goal: &goal,
                                                        done_when: &done,
                                                        task: &task,
                                                        lane_file: lane_ok.then_some(lane.as_str()),
                                                        patterns: &pats,
                                                        manual: &manual,
                                                        ollama_ready,
                                                    });
                                                    let clean = (role == "builder"
                                                        || role == "tester")
                                                        && tier == "rock"
                                                        && writes.iter().all(|w| w == "commit")
                                                        && !killed
                                                        && !template
                                                        && !goal_blank
                                                        && !done_blank
                                                        && hit == 0
                                                        && lane_ok;
                                                    if a.runtime == Runtime::Pi {
                                                        assert!(
                                                            clean,
                                                            "pi for an ineligible lane: {role} {tier} {writes:?} {a:?}"
                                                        );
                                                        let Manual::Pi { provider, .. } = &manual
                                                        else {
                                                            panic!("pi without a manual pi choice")
                                                        };
                                                        assert_eq!(
                                                            a.provider.as_deref(),
                                                            Some(provider.as_str())
                                                        );
                                                    }
                                                    assert_ne!(
                                                        a.provider.as_deref(),
                                                        Some("google-ai-ultra")
                                                    );
                                                    if private {
                                                        assert_ne!(
                                                            a.runtime,
                                                            Runtime::Claude,
                                                            "private lane got claude"
                                                        );
                                                        if a.runtime == Runtime::Pi {
                                                            assert_eq!(
                                                                a.provider.as_deref(),
                                                                Some("ollama")
                                                            );
                                                        }
                                                    } else {
                                                        assert_ne!(a.runtime, Runtime::None);
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(cases, 230_400);
}

fn base<'a>(manual: &'a Manual, pats: &'a [String]) -> Input<'a> {
    Input {
        killed: false,
        template: false,
        private: false,
        role: "builder",
        tier: "rock",
        writes: &[],
        goal: "add parser",
        done_when: "tests pass",
        task: "write code",
        lane_file: Some("owns src/parse.rs"),
        patterns: pats,
        manual,
        ollama_ready: true,
    }
}

#[test]
fn each_reason() {
    let pats = patterns();
    let pi = Manual::parse("pi:openai-codex:gpt-6.2-sol").unwrap();
    let writes = vec!["push".to_string()];
    let r = |i: Input| decide(&i).reason;
    assert_eq!(
        r(Input {
            killed: true,
            ..base(&pi, &pats)
        }),
        "killed"
    );
    assert_eq!(
        r(Input {
            template: true,
            ..base(&pi, &pats)
        }),
        "template"
    );
    assert_eq!(
        r(Input {
            role: "reviewer",
            ..base(&pi, &pats)
        }),
        "role"
    );
    assert_eq!(
        r(Input {
            tier: "sand",
            ..base(&pi, &pats)
        }),
        "tier"
    );
    assert_eq!(
        r(Input {
            writes: &writes,
            ..base(&pi, &pats)
        }),
        "writes"
    );
    assert_eq!(
        r(Input {
            goal: "",
            ..base(&pi, &pats)
        }),
        "missing_state"
    );
    assert_eq!(
        r(Input {
            lane_file: None,
            ..base(&pi, &pats)
        }),
        "brief_unreadable"
    );
    assert_eq!(
        r(Input {
            task: "commit then push the branch",
            ..base(&pi, &pats)
        }),
        "pattern"
    );
    assert_eq!(
        r(Input {
            lane_file: Some("then open a PR"),
            ..base(&pi, &pats)
        }),
        "pattern"
    );
    assert_eq!(
        r(Input {
            private: true,
            role: "reviewer",
            ..base(&pi, &pats)
        }),
        "private_needs_owner"
    );
    let nowhere = Manual::parse("pi:nowhere:m").unwrap();
    assert_eq!(r(base(&nowhere, &pats)), "filtered");
    let a = decide(&base(&pi, &pats));
    assert_eq!((a.runtime, a.reason.as_str()), (Runtime::Pi, "manual"));
}

#[test]
fn private_lanes() {
    let pats = patterns();
    let ollama = Manual::parse("pi:ollama:qwen3.6-64k").unwrap();
    let remote = Manual::parse("pi:openai-codex:gpt-6.2-sol").unwrap();
    let a = decide(&Input {
        private: true,
        ..base(&ollama, &pats)
    });
    assert_eq!(
        (a.runtime, a.provider.as_deref()),
        (Runtime::Pi, Some("ollama"))
    );
    let a = decide(&Input {
        private: true,
        ollama_ready: false,
        ..base(&ollama, &pats)
    });
    assert_eq!(
        (a.runtime, a.reason.as_str()),
        (Runtime::None, "private_needs_owner")
    );
    let a = decide(&Input {
        private: true,
        ..base(&remote, &pats)
    });
    assert_eq!(
        (a.runtime, a.reason.as_str()),
        (Runtime::None, "private_needs_owner")
    );
    let a = decide(&Input {
        private: true,
        killed: true,
        ..base(&ollama, &pats)
    });
    assert_eq!((a.runtime, a.reason.as_str()), (Runtime::None, "killed"));
    let a = decide(&Input {
        private: true,
        task: "deploy it",
        ..base(&ollama, &pats)
    });
    assert_eq!((a.runtime, a.reason.as_str()), (Runtime::None, "pattern"));
}

#[test]
fn patterns_match_whole_words_case_folded() {
    let pats = patterns();
    assert!(matches_pattern("Then PUSH.", &pats));
    assert!(matches_pattern("open a pr for it", &pats));
    assert!(matches_pattern("run gh pr list", &pats));
    assert!(!matches_pattern("pushover pushing tagline ghost", &pats));
    assert!(!matches_pattern("open the PR description file", &pats));
    assert!(!matches_pattern("cnn", &pats));
}

#[test]
fn manual_parse_and_agree() {
    assert!(Manual::parse("pi:xai").is_err());
    assert!(Manual::parse("codex").is_err());
    let m = Manual::parse("pi:ollama:qwen3.6-64k:latest").unwrap();
    assert_eq!(m.label(), "pi:ollama:qwen3.6-64k:latest");
    let pats = patterns();
    let pi = Manual::parse("pi:xai:grok-4.7").unwrap();
    assert!(agrees(&pi, &decide(&base(&pi, &pats))));
    assert!(!agrees(
        &pi,
        &decide(&Input {
            tier: "water",
            ..base(&pi, &pats)
        })
    ));
}
