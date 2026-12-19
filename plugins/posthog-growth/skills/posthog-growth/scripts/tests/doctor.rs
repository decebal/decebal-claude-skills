use posthog_growth_doctor::{
    client_checks, fetch_project, fetch_project_within, judge_routing, judge_settings,
    parse_mcp_get, parse_origin, repo_slug, run_with_deadline, Registry, Status, DEFAULT_REGISTRY,
};
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "posthog-growth-doctor-{}-{}-{name}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

const GOOD_INIT: &str = r#"
posthog.init(key, {
  api_host: apiHost,
  autocapture: false,
  advanced_disable_feature_flags: true,
  advanced_disable_feature_flags_on_first_load: true,
  before_send: (event) => scrubUrls(event),
  cookieless_mode: 'on_reject',
  disable_session_recording: true,
  disable_surveys_automatic_display: true,
  mask_personal_data_properties: true,
  disable_conversations: true,
  remote_config_refresh_interval_ms: 0,
  logs: { captureConsoleLogs: false },
  opt_out_capturing_by_default: true,
  person_profiles: "identified_only",
  ...REPLAY_RECORDING_CONFIG,
});
"#;

const REPLAY: &str =
    "export const REPLAY_RECORDING_CONFIG = { session_recording: { maskAllInputs: true } };";

#[test]
fn bundled_registry_routes_longhand_to_us_and_everything_else_to_eu() {
    let registry = Registry::parse(DEFAULT_REGISTRY).unwrap();
    let longhand = registry
        .resolve(None, Some("git@github.com:technical-leaders/longhand.git"))
        .unwrap();
    assert_eq!(longhand.mcp_url, "https://mcp.posthog.com/mcp");
    assert_eq!(longhand.key_env, "POSTHOG_MCP_TOKEN");
    let other = registry
        .resolve(None, Some("https://github.com/someone/new-bet"))
        .unwrap();
    assert_eq!(other.name, "allsource-eu");
    assert_eq!(other.key_env, "POSTHOG_API_KEY");
    assert_eq!(other.project_id, Some(405_546));
    assert!(registry.resolve(Some("nope"), None).is_err());
}

#[test]
fn repo_slug_reads_ssh_and_https_remotes() {
    assert_eq!(
        repo_slug("git@github.com:Technical-Leaders/longhand.git").as_deref(),
        Some("technical-leaders/longhand")
    );
    assert_eq!(
        repo_slug("https://github.com/all-source-os/all-source/").as_deref(),
        Some("all-source-os/all-source")
    );
    assert_eq!(repo_slug("not a remote"), None);
}

#[test]
fn origin_is_read_from_git_config() {
    let config = "[core]\n\tbare = false\n[remote \"upstream\"]\n\turl = git@x:a/b.git\n[remote \"origin\"]\n\turl = git@github.com:o/r.git\n";
    assert_eq!(
        parse_origin(config).as_deref(),
        Some("git@github.com:o/r.git")
    );
}

#[test]
fn claude_output_keeps_the_variable_name_and_never_the_value() {
    let out = "posthog:\n  Scope: User config\n  Status: ✘ Failed to connect\n  Type: http\n  URL: https://mcp-eu.posthog.com/mcp\n  Headers:\n    Authorization: Bearer ${POSTHOG_API_KEY}\n";
    let view = parse_mcp_get(out);
    assert_eq!(view.url.as_deref(), Some("https://mcp-eu.posthog.com/mcp"));
    assert_eq!(view.key_env.as_deref(), Some("POSTHOG_API_KEY"));
    assert!(!view.literal_secret);
    assert!(!format!("{view:?}").contains("Bearer"));
}

#[test]
fn a_literal_token_is_flagged_without_being_kept() {
    let out =
        "  URL: https://mcp-eu.posthog.com/mcp\n    Authorization: Bearer phx_secretvalue123\n";
    let view = parse_mcp_get(out);
    assert!(view.literal_secret);
    assert!(!format!("{view:?}").contains("phx_secretvalue123"));
    let registry = Registry::parse(DEFAULT_REGISTRY).unwrap();
    let account = registry.by_name("allsource-eu").unwrap();
    let checks = judge_routing("claude", &view, account);
    assert!(checks
        .iter()
        .any(|c| c.id == "routing.claude.secret" && c.status == Status::Fail));
    assert!(checks
        .iter()
        .all(|c| !c.detail.contains("phx_secretvalue123")));
}

#[test]
fn codex_output_is_judged_against_the_account() {
    let out = "posthog\n  enabled: true\n  transport: streamable_http\n  url: https://mcp-eu.posthog.com/mcp\n  bearer_token_env_var: POSTHOG_API_KEY\n";
    let registry = Registry::parse(DEFAULT_REGISTRY).unwrap();
    let eu = registry.by_name("allsource-eu").unwrap();
    let us = registry.by_name("longhand-us").unwrap();
    let view = parse_mcp_get(out);
    assert!(judge_routing("codex", &view, eu)
        .iter()
        .all(|c| c.status == Status::Pass));
    let wrong = judge_routing("codex", &view, us);
    assert_eq!(wrong.iter().filter(|c| c.status == Status::Fail).count(), 2);
}

#[test]
fn no_server_resolved_is_a_failure() {
    let registry = Registry::parse(DEFAULT_REGISTRY).unwrap();
    let account = registry.by_name("allsource-eu").unwrap();
    let checks = judge_routing(
        "claude",
        &parse_mcp_get("No MCP server found with name: posthog"),
        account,
    );
    assert_eq!(checks[0].status, Status::Fail);
}

fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn a_contract_init_passes() {
    let repo = scratch("good");
    write(&repo, "src/lib/product-analytics.ts", GOOD_INIT);
    write(&repo, "src/lib/session-replay.ts", REPLAY);
    let checks = client_checks(&repo);
    assert!(
        checks.iter().all(|c| c.status == Status::Pass),
        "{checks:?}"
    );
}

#[test]
fn missing_and_forbidden_options_are_named() {
    let repo = scratch("bad");
    let init = GOOD_INIT
        .replace("disable_conversations: true,", "")
        .replace(
            "disable_surveys_automatic_display: true,",
            "disable_surveys: true,",
        );
    write(&repo, "src/analytics.ts", &init);
    let checks = client_checks(&repo);
    let failing: Vec<&str> = checks
        .iter()
        .filter(|c| c.status == Status::Fail)
        .map(|c| c.detail.as_str())
        .collect();
    assert!(failing
        .iter()
        .any(|d| d.contains("disable_conversations:true")));
    assert!(failing
        .iter()
        .any(|d| d.contains("disable_surveys_automatic_display:true")));
    assert!(failing.iter().any(|d| d.contains("disable_surveys:true")));
    assert!(failing.iter().any(|d| d.contains("maskAllInputs:true")));
}

#[test]
fn inits_in_node_modules_and_tests_are_ignored() {
    let repo = scratch("ignored");
    write(&repo, "node_modules/posthog-js/index.js", GOOD_INIT);
    write(&repo, "src/analytics.test.ts", GOOD_INIT);
    let checks = client_checks(&repo);
    assert_eq!(checks.len(), 1);
    assert_eq!(checks[0].id, "client.init");
    assert_eq!(checks[0].status, Status::Fail);
}

fn baseline() -> Value {
    json!({
        "id": 405_546,
        "session_recording_opt_in": true,
        "capture_console_log_opt_in": false,
        "capture_performance_opt_in": false,
        "autocapture_web_vitals_opt_in": true,
        "conversations_enabled": null,
        "logs_settings": null
    })
}

#[test]
fn the_baseline_passes_and_each_drift_fails() {
    assert!(judge_settings(&baseline())
        .iter()
        .all(|c| c.status == Status::Pass));

    let mut drifted = baseline();
    drifted["capture_console_log_opt_in"] = json!(true);
    drifted["conversations_enabled"] = json!(true);
    drifted
        .as_object_mut()
        .unwrap()
        .remove("autocapture_web_vitals_opt_in");
    let failing: Vec<String> = judge_settings(&drifted)
        .into_iter()
        .filter(|c| c.status == Status::Fail)
        .map(|c| c.id)
        .collect();
    assert_eq!(
        failing,
        [
            "settings.capture_console_log_opt_in",
            "settings.autocapture_web_vitals_opt_in",
            "settings.conversations_enabled"
        ]
    );
}

/// One-request HTTP fake. Returns the base URL and a handle yielding the
/// request head it saw.
fn fake_posthog(status: u16, body: String) -> (String, thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let handle = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut head = Vec::new();
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                break;
            }
            head.push(line.trim_end().to_string());
        }
        let mut stream = stream;
        write!(
            stream,
            "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        head
    });
    (base, handle)
}

#[test]
fn project_is_read_with_the_key_in_the_header_only() {
    let (base, handle) = fake_posthog(200, baseline().to_string());
    let project = fetch_project(&base, 405_546, "phx_fake_key").unwrap();
    assert_eq!(project["id"], 405_546);
    let head = handle.join().unwrap();
    assert_eq!(head[0], "GET /api/projects/405546/ HTTP/1.1");
    assert!(head
        .iter()
        .any(|h| h.eq_ignore_ascii_case("authorization: Bearer phx_fake_key")));
}

#[test]
fn a_rejected_key_reports_the_status_and_not_the_key() {
    let (base, handle) = fake_posthog(401, "{\"detail\":\"bad\"}".to_string());
    let error = fetch_project(&base, 1, "phx_fake_key").unwrap_err();
    handle.join().unwrap();
    assert!(error.contains("HTTP 401"), "{error}");
    assert!(!error.contains("phx_fake_key"));
}

#[test]
fn cli_checks_routing_with_both_clis_and_reads_settings() {
    let repo = scratch("cli");
    write(&repo, "src/a.ts", GOOD_INIT);
    write(&repo, "src/b.ts", REPLAY);
    let (base, handle) = fake_posthog(200, baseline().to_string());
    let output = Command::new(env!("CARGO_BIN_EXE_posthog-growth-doctor"))
        .args(["check", "--json", "--repo"])
        .arg(&repo)
        .args(["--api-host", &base])
        .arg("--claude-bin")
        .arg(fixture("fake-claude"))
        .arg("--codex-bin")
        .arg(fixture("fake-codex"))
        .env("POSTHOG_API_KEY", "phx_cli_fake_key")
        .output()
        .unwrap();
    handle.join().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(!stdout.contains("phx_cli_fake_key"));
    let report: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["account"], "allsource-eu");
    let ids: Vec<&str> = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap())
        .collect();
    for id in [
        "routing.claude",
        "routing.codex.key_env",
        "client.init",
        "settings.session_recording_opt_in",
    ] {
        assert!(ids.contains(&id), "{id} missing from {ids:?}");
    }
}

#[test]
fn cli_skips_settings_without_a_key_and_fails_on_wrong_routing() {
    let repo = scratch("cli-us");
    let output = Command::new(env!("CARGO_BIN_EXE_posthog-growth-doctor"))
        .args([
            "check",
            "--account",
            "longhand-us",
            "--only",
            "routing,settings",
            "--repo",
        ])
        .arg(&repo)
        .arg("--claude-bin")
        .arg(fixture("fake-claude"))
        .arg("--codex-bin")
        .arg(fixture("fake-codex"))
        .env_remove("POSTHOG_MCP_TOKEN")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(2), "{stdout}");
    assert!(stdout.contains("FAIL routing.claude:"), "{stdout}");
    assert!(stdout.contains("SKIP settings: setup required"), "{stdout}");
}

#[test]
fn a_hung_endpoint_returns_an_error_within_the_budget() {
    // Accepts the connection and never answers.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let holder = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        thread::sleep(Duration::from_secs(6));
        drop(stream);
    });
    let started = Instant::now();
    let error = fetch_project_within(&base, 1, "phx_fake_key", Duration::from_secs(2)).unwrap_err();
    let elapsed = started.elapsed();
    assert!(elapsed < Duration::from_secs(5), "took {elapsed:?}");
    assert!(
        error.contains("request failed") || error.contains("timed out"),
        "{error}"
    );
    assert!(!error.contains("phx_fake_key"));
    holder.join().unwrap();
}

#[test]
fn a_child_that_overruns_its_deadline_is_killed_and_reaped() {
    let started = Instant::now();
    let error = run_with_deadline(
        Path::new("sleep"),
        &["30"],
        Path::new("."),
        Duration::from_secs(1),
        None,
    )
    .unwrap_err();
    assert!(
        started.elapsed() < Duration::from_secs(4),
        "{:?}",
        started.elapsed()
    );
    assert!(error.contains("timed out after 1s"), "{error}");
}

#[test]
fn a_stdio_proxy_is_read_from_its_args() {
    let registry = Registry::parse(DEFAULT_REGISTRY).unwrap();
    let us = registry.by_name("longhand-us").unwrap();

    let referenced = parse_mcp_get(
        "  Type: stdio\n  Command: bunx\n  Args: mcp-remote https://mcp.posthog.com/mcp --header Authorization:Bearer ${POSTHOG_MCP_TOKEN}\n",
    );
    assert_eq!(
        referenced.url.as_deref(),
        Some("https://mcp.posthog.com/mcp")
    );
    assert_eq!(referenced.key_env.as_deref(), Some("POSTHOG_MCP_TOKEN"));
    assert!(judge_routing("claude", &referenced, us)
        .iter()
        .all(|c| c.status == Status::Pass));

    let literal = parse_mcp_get(
        "  Type: stdio\n  Command: bunx\n  Args: mcp-remote https://mcp.posthog.com/mcp --header Authorization:Bearer phx_literalvalue99\n",
    );
    assert!(literal.literal_secret);
    let checks = judge_routing("claude", &literal, us);
    assert!(checks
        .iter()
        .any(|c| c.id == "routing.claude.secret" && c.status == Status::Fail));
    assert!(checks
        .iter()
        .all(|c| !c.detail.contains("phx_literalvalue99")));
}
