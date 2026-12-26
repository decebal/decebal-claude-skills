use serde_json::json;
use time::macros::datetime;

use crate::crypto;
use crate::providers::{
    Readiness, host_port, ollama_base_ok, ollama_show_is_local, parse_auth_check,
};
use crate::spool;
use crate::store;
use crate::testkit::kit;

#[test]
fn hmac_matches_rfc4231_case_2() {
    assert_eq!(
        crypto::hmac_hex(b"Jefe", b"what do ya want for nothing?"),
        "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
    );
}

#[test]
fn key_is_created_once() {
    let k = kit();
    let a = store::key(&k.ctx).unwrap();
    let b = store::key(&k.ctx).unwrap();
    assert_eq!(a.len(), 32);
    assert_eq!(a, b);
}

#[test]
fn tampered_spool_is_refused() {
    let k = kit();
    let out = crate::advise::run(&k.ctx, &k.advise_args("lane-a", "claude"), false).unwrap();
    let id = out["decision_id"].as_str().unwrap();
    assert!(spool::read(&k.ctx, id).is_ok());
    let path = k.ctx.spool_path(id);
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("write the parser", "push the branch")).unwrap();
    let err = spool::read(&k.ctx, id).unwrap_err();
    assert!(err.contains("HMAC mismatch"), "{err}");
}

#[test]
fn concurrent_appends_leave_whole_lines() {
    let k = kit();
    let threads: Vec<_> = (0..8)
        .map(|t| {
            let ctx = k.ctx.clone();
            std::thread::spawn(move || {
                for i in 0..50 {
                    let pad = "x".repeat(2000);
                    store::append(
                        &ctx,
                        &json!({"type": "t", "decision_id": format!("{t}-{i}"), "pad": pad}),
                    )
                    .unwrap();
                }
            })
        })
        .collect();
    threads.into_iter().for_each(|t| t.join().unwrap());
    let recs = store::recent(&k.ctx);
    assert_eq!(recs.len(), 400);
}

#[test]
fn lookup_crosses_the_month_boundary() {
    let mut k = kit();
    k.ctx.now = Some(datetime!(2026-11-30 23:59 UTC));
    store::append(
        &k.ctx,
        &json!({"type": "decision", "decision_id": "D1", "batch": "b", "lane": "l"}),
    )
    .unwrap();
    k.ctx.now = Some(datetime!(2026-12-01 00:01 UTC));
    assert_eq!(store::find_by_lane(&k.ctx, "b", "l").as_deref(), Some("D1"));
    k.ctx.now = Some(datetime!(2027-01-01 00:01 UTC));
    assert_eq!(store::find_by_lane(&k.ctx, "b", "l"), None);
}

#[test]
fn quota_cooldown_expires() {
    let mut k = kit();
    k.ctx.now = Some(datetime!(2026-12-26 10:00 UTC));
    store::mark_limited(&k.ctx, "xai").unwrap();
    assert!(store::is_limited(&k.ctx, "xai"));
    assert!(!store::is_limited(&k.ctx, "openrouter"));
    k.ctx.now = Some(datetime!(2026-12-26 14:59 UTC));
    assert!(store::is_limited(&k.ctx, "xai"));
    k.ctx.now = Some(datetime!(2026-12-26 15:00 UTC));
    assert!(!store::is_limited(&k.ctx, "xai"));
}

#[test]
fn parses_auth_check_and_ollama_signals() {
    assert_eq!(
        parse_auth_check(Some(0), r#"{"status":"ready","provider":"xai"}"#),
        Readiness::Ready
    );
    assert!(!parse_auth_check(Some(1), r#"{"status":"not_ready"}"#).is_ready());
    assert!(!parse_auth_check(Some(2), r#"{"status":"invalid"}"#).is_ready());
    assert!(!parse_auth_check(Some(0), "garbage").is_ready());
    assert_eq!(
        host_port("http://localhost:11434/v1"),
        Some(("localhost".into(), 11434))
    );
    assert!(
        ollama_base_ok(&json!({"providers": {"ollama": {"baseUrl": "http://127.0.0.1:11434/v1"}}}))
            .is_ok()
    );
    assert!(
        ollama_base_ok(&json!({"providers": {"ollama": {"baseUrl": "https://ollama.com:443"}}}))
            .is_err()
    );
    assert!(
        ollama_base_ok(&json!({"providers": {"ollama": {"baseUrl": "http://10.0.0.2:11434"}}}))
            .is_err()
    );
    assert!(ollama_show_is_local(Some(0), "  Model\n    architecture qwen3\n").is_ok());
    assert!(
        ollama_show_is_local(
            Some(0),
            "  Model\n    architecture qwen3\n    remote host https://ollama.com\n"
        )
        .is_err()
    );
    assert!(ollama_show_is_local(Some(0), "something else\n").is_err());
    assert!(ollama_show_is_local(Some(1), "Error: model not found").is_err());
}

#[test]
fn checks_are_keyed_on_the_installed_binaries() {
    let k = kit();
    assert_eq!(crate::providers::missing_checks(&k.ctx).unwrap(), vec![1]);
    k.pass_checks();
    assert!(crate::providers::missing_checks(&k.ctx).unwrap().is_empty());
    std::fs::write(&k.ctx.bins.claude_guard, "#!/bin/sh\necho changed\n").unwrap();
    assert_eq!(crate::providers::missing_checks(&k.ctx).unwrap(), vec![1]);
}
