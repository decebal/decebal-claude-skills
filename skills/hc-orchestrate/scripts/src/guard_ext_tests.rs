//! pi-guard.ts under node against stub guards. Node strips the types itself;
//! pi is not involved, a fake API object records the handlers.

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

use crate::ctx::which;
use crate::proc;
use crate::testkit::script;

const HARNESS: &str = r#"
const mod = await import(process.argv[2]);
const handlers = {};
const flags = { "pi-guard-bin": process.argv[3], "pi-guard-lane": process.argv[4], "pi-guard-srt": "/opt/srt" };
const pi = { registerFlag() {}, getFlag(n) { return flags[n]; }, on(e, h) { handlers[e] = h; } };
mod.default(pi);
await handlers.session_start({}, {});
const event = { toolName: "bash", input: { command: "ls" } };
const tool = await handlers.tool_call(event, {});
const user = await handlers.user_bash({ command: "ls" }, {});
let userRan = null;
if (user && user.operations) userRan = await user.operations.exec("ls", "/", {});
console.log(JSON.stringify({ tool: tool ?? null, ran: event.input.command, user: user && user.result ? user : null, userRan }));
"#;

const STUB_PI: &str = r#"
export function createLocalBashOperations() {
  return { exec(command, cwd, options) { return command; } };
}
"#;

fn run_ext(dir: &Path, guard_body: &str) -> Value {
    let guard = dir.join(format!("guard-{}", crate::crypto::nonce()));
    script(&guard, guard_body);
    let lane = dir.join("lane");
    std::fs::create_dir_all(&lane).unwrap();
    std::fs::write(
        lane.join("policy.json"),
        json!({"schema": 1, "nonce": "n0nce"}).to_string(),
    )
    .unwrap();
    let ext = dir.join("pi-guard.ts");
    std::fs::write(&ext, crate::doctor::PI_GUARD_TS).unwrap();
    let stub = dir.join("node_modules/@earendil-works/pi-coding-agent");
    std::fs::create_dir_all(&stub).unwrap();
    std::fs::write(
        stub.join("package.json"),
        r#"{"name":"@earendil-works/pi-coding-agent","type":"module","main":"index.js"}"#,
    )
    .unwrap();
    std::fs::write(stub.join("index.js"), STUB_PI).unwrap();
    let harness = dir.join("harness.mjs");
    std::fs::write(&harness, HARNESS).unwrap();
    let node = which("node").expect("node is required to test pi-guard.ts");
    let args = [
        harness.display().to_string(),
        ext.display().to_string(),
        guard.display().to_string(),
        lane.display().to_string(),
    ];
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = proc::run(&node, &refs, Some(dir), None, None, Duration::from_secs(30)).unwrap();
    assert!(out.ok(), "node: {}", out.stderr);
    assert_eq!(
        std::fs::read_to_string(lane.join("guard.ready")).unwrap(),
        "n0nce"
    );
    serde_json::from_str(out.stdout.trim()).unwrap()
}

fn blocked(v: &Value) -> bool {
    v["tool"]["block"] == true && v["user"]["result"]["exitCode"] == 1
}

#[test]
fn allow_passes_and_sends_the_contract_payload() {
    let tmp = tempfile::tempdir().unwrap();
    let seen = tmp.path().join("stdin.json");
    let v = run_ext(
        tmp.path(),
        &format!(
            "cat >> {0}; echo >> {0}; echo '{{\"decision\":\"allow\",\"reason\":\"\"}}'\n",
            seen.display()
        ),
    );
    assert_eq!(v["tool"], Value::Null);
    assert_eq!(v["user"], Value::Null);
    for key in ["ran", "userRan"] {
        let cmd = v[key].as_str().unwrap();
        assert!(
            cmd.starts_with("TMPDIR=/tmp '/opt/srt' --settings '"),
            "{key}: {cmd}"
        );
        assert!(cmd.contains("/lane/sandbox.json' -c '"), "{key}: {cmd}");
        assert!(cmd.ends_with("; ls'"), "{key}: {cmd}");
    }
    let calls: Vec<Value> = std::fs::read_to_string(&seen)
        .unwrap()
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(calls[0]["tool"], "bash");
    assert_eq!(calls[0]["input"]["command"], "ls");
    assert!(calls[0]["lane"].as_str().unwrap().ends_with("/lane"));
    assert_eq!(calls[1]["tool"], "user_bash");
}

#[test]
fn deny_timeout_nonzero_and_garbage_all_block() {
    let tmp = tempfile::tempdir().unwrap();
    for body in [
        "echo '{\"decision\":\"deny\",\"reason\":\"git push\"}'\n",
        "sleep 7; echo '{\"decision\":\"allow\"}'\n",
        "echo '{\"decision\":\"allow\"}'; exit 3\n",
        "echo 'not json'\n",
        "echo '{\"decision\":\"allow\"}'; echo '{\"decision\":\"allow\"}'\n",
    ] {
        let v = run_ext(tmp.path(), body);
        assert!(blocked(&v), "{body}: {v}");
    }
    let v = run_ext(
        tmp.path(),
        "echo '{\"decision\":\"deny\",\"reason\":\"git push\"}'\n",
    );
    assert!(v["tool"]["reason"].as_str().unwrap().contains("git push"));
}

#[test]
fn missing_guard_binary_blocks() {
    let tmp = tempfile::tempdir().unwrap();
    let v = run_ext(tmp.path(), "exec /nonexistent/claude-guard\n");
    assert!(blocked(&v), "{v}");
}
