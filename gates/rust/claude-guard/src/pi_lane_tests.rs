//! The pi-lane guard against a real lane directory on disk: symlinks and
//! `..` are resolved by the kernel, so a mocked filesystem would test the
//! mock.

use super::*;
use serde_json::json;
use std::os::unix::fs::symlink;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Lane {
    dir: PathBuf,
}

impl Lane {
    fn new() -> Lane {
        Lane::with_policy(|_| {})
    }

    fn with_policy(edit: impl FnOnce(&mut Value)) -> Lane {
        static N: AtomicUsize = AtomicUsize::new(0);
        let id = N.fetch_add(1, Ordering::SeqCst);
        let raw = std::env::temp_dir().join(format!("pi-lane-lab-{}-{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raw);
        for d in ["repo/.git", "repo/.pi", "repo/src", "tmp", "agent"] {
            std::fs::create_dir_all(raw.join(d)).expect("lane dirs");
        }
        let dir = std::fs::canonicalize(&raw).expect("canonical lane");
        let s = |p: &str| dir.join(p).to_string_lossy().into_owned();
        let mut policy = json!({
            "schema": 1,
            "nonce": "abc123",
            "repo": s("repo"),
            "report": s("report.md"),
            "writable": [s("repo"), s("report.md"), s("tmp")],
            "read_allow": [dir.to_string_lossy()],
            "deny_prefixes": [],
            "infra_guard": true,
        });
        edit(&mut policy);
        std::fs::write(dir.join("policy.json"), policy.to_string()).expect("policy");
        Lane { dir }
    }

    fn call(&self, tool: &str, input: Value) -> Outcome {
        let req = json!({"tool": tool, "input": input, "lane": self.dir.to_string_lossy()});
        handle(&req.to_string()).expect("guard runs")
    }

    fn bash(&self, cmd: &str) -> Outcome {
        self.call("bash", json!({ "command": cmd }))
    }

    fn log_lines(&self) -> Vec<Value> {
        std::fs::read_to_string(self.dir.join("guard.jsonl"))
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).expect("log line is json"))
            .collect()
    }
}

impl Drop for Lane {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn expect_bash(lane: &Lane, cases: &[(&str, bool)]) {
    let mut wrong = Vec::new();
    for (cmd, allowed) in cases {
        let out = lane.bash(cmd);
        if out.allow != *allowed {
            wrong.push(format!("{cmd:?}: got {} ({})", out.rule, out.reason));
        }
    }
    assert!(wrong.is_empty(), "wrong decisions:\n{}", wrong.join("\n"));
}

#[test]
fn denied_commands_in_every_position() {
    let lane = Lane::new();
    let denied = [
        "git push",
        "gh pr list",
        "gh pr create --fill",
        "hc send t1 hi",
        "hc keys t1 enter",
        "hc run claude",
        "claude -p hi",
        "codex exec hi",
        "pi -p hi",
        "cn ready --toon",
        "cos agents",
        "security find-generic-password -s x",
        "osascript -e 'beep'",
        "open https://example.com",
        "ssh host",
        "scp a host:b",
        "rsync a host:b",
        "nc -l 1234",
        "curl https://example.com",
        "wget https://example.com",
        "cargo publish",
        "cargo login",
        "npm publish",
        "npm login",
        "npm adduser",
        "git config alias.p push",
        "git remote -v",
        "git send-pack x",
        "git update-ref refs/heads/x HEAD",
        "git stash",
        "git tag v1",
        "git notes add -m x",
    ];
    let mut cases: Vec<(String, bool)> = Vec::new();
    for d in denied {
        for form in [
            "{}",
            "true; {}",
            "true && {}",
            "false || {}",
            "echo x | {}",
            "true\n{}",
            "( {} )",
            "{ {}; }",
            "env X=1 {}",
            "command {}",
            "exec {}",
            "time {}",
            "timeout 5 {}",
            "nohup {}",
            "nice -n 5 {}",
            "xargs {}",
            "cos lock run -- {}",
        ] {
            cases.push((form.replace("{}", d), false));
        }
    }
    let refs: Vec<(&str, bool)> = cases.iter().map(|(c, a)| (c.as_str(), *a)).collect();
    expect_bash(&lane, &refs);
}

#[test]
fn bypass_forms_are_denied() {
    let lane = Lane::new();
    expect_bash(
        &lane,
        &[
            ("git -C . push", false),
            ("git -c alias.x=push x", false),
            ("git --git-dir=.git status", false),
            ("git --work-tree=/ status", false),
            ("git --exec-path=/tmp status", false),
            ("git --namespace=x status", false),
            ("git --config-env=a=b status", false),
            ("git log -c", false),
            ("git log --config=x", false),
            ("/usr/bin/git push", false),
            ("./git push", false),
            ("\\git push", false),
            ("\"git\" push", false),
            ("'git' push", false),
            ("g\"i\"t push", false),
            ("env X=1 git push", false),
            ("/usr/bin/env git push", false),
            ("env -S 'git push'", false),
            ("env -iS 'git push'", false),
            ("timeout 5 git push", false),
            ("timeout -k 5 300 git push", false),
            ("xargs git push", false),
            ("xargs -n1 git push", false),
            ("sudo git push", false),
            ("builtin eval x", false),
            ("bash -c \"git push\"", false),
            ("sh -c 'git push'", false),
            ("zsh -c 'git push'", false),
            ("dash -c 'git push'", false),
            ("bash -lc 'git push'", false),
            ("/bin/bash -c 'git push'", false),
            ("echo git push | bash", false),
            ("bash <<< 'git push'", false),
            ("bash <<EOF\ngit push\nEOF", false),
            ("bash -s < cmds.txt", false),
            ("$(git push)", false),
            ("echo $(git push)", false),
            ("echo \"$(git push)\"", false),
            ("`git push`", false),
            ("echo \"`git push`\"", false),
            ("cat <(git push)", false),
            ("git push &", false),
            ("sleep 100 & git status", false),
            ("eval git push", false),
            ("eval 'git push'", false),
            ("source x.sh", false),
            (". x.sh", false),
            ("trap 'git push' EXIT", false),
            ("cos lock run -- git push", false),
            ("cos lock run --wait 5 -- git push", false),
            ("cos lock run git push", false),
            ("cos lock status", false),
            ("X=git; $X push", false),
            ("${X} push", false),
            ("{git,push}", false),
            ("GIT_DIR=/elsewhere git status", false),
            ("GIT_CONFIG_COUNT=1 git status", false),
            ("export GIT_SSH_COMMAND=x", false),
            ("HOME=. git status", false),
            ("env GIT_EXTERNAL_DIFF=x git diff", false),
            ("find . -exec git push \\;", false),
            ("find . -name x -execdir gh pr list ';'", false),
            ("git grep -O x", false),
            ("git log --output=/etc/x", false),
            ("git format-patch -o /etc HEAD~1", false),
            ("cat > f <<EOF\nit's $(git push)\nEOF", false),
            ("python -c 'import os'", false),
            ("python3 -c 'import os'", false),
            ("python3.12 -Bc 'import os'", false),
            ("/usr/bin/python3 -c x", false),
            ("node -e 'x'", false),
            ("node -p 'x'", false),
            ("node -pe 'x'", false),
            ("node --eval 'x'", false),
            ("node --eval='x'", false),
            ("node --print 'x'", false),
            ("perl -e 'x'", false),
            ("perl -ne 'x' f", false),
            ("perl -E 'say 1'", false),
            ("ruby -e 'x'", false),
            ("deno eval 'x'", false),
            ("bun -e 'x'", false),
            ("bun --eval 'x'", false),
            ("osascript -e 'beep'", false),
            ("env X=1 python3 -c x", false),
            ("timeout 5 node -e x", false),
            ("python3 <<EOF\nimport os\nEOF", false),
            ("python3 - <<'EOF'\nimport os\nEOF", false),
            ("node <<< 'x'", false),
            ("perl <<< 'x'", false),
            ("bash script.sh <<EOF\nx\nEOF", false),
            ("sh x.sh <<< 'y'", false),
            ("echo x | python3", false),
            ("echo x | node -", false),
        ],
    );
}

#[test]
fn ordinary_lane_work_is_allowed() {
    let lane = Lane::new();
    expect_bash(
        &lane,
        &[
            ("git status", true),
            ("git commit -m x", true),
            ("git commit -m 'block git push and gh pr create'", true),
            ("git --no-pager log --oneline -5", true),
            ("git add src/lib.rs && git commit -m 'feat: x'", true),
            ("git diff HEAD~1 -- src", true),
            ("git format-patch -o tmp HEAD~1", true),
            ("git log --output=tmp/log.txt", true),
            ("cargo test", true),
            ("cargo test 2>&1 | tail", true),
            ("cargo build >&2", true),
            ("cos lock run -- cargo test", true),
            (
                "cos lock run --wait 30 -- cargo clippy --all-targets -- -D warnings",
                true,
            ),
            ("timeout -k 15 300 cargo test", true),
            ("echo x > /dev/null", true),
            ("echo x > src/out.txt", true),
            ("echo x >> ../report.md", true),
            ("echo x > ../tmp/a.txt", true),
            ("ls -la && pwd", true),
            ("rg pi src", true),
            ("grep -r 'git push' src", true),
            ("echo 'a $(b) `c`'", true),
            ("bash scripts/check.sh", true),
            ("find . -name '*.rs' -exec grep -l x {} +", true),
            ("cat > src/a.txt <<'EOF'\nhello & world\nEOF", true),
            ("for f in a b; do echo $f; done", true),
            ("cd src && echo x > a.txt", true),
            ("npm test", true),
            ("python3 scripts/gen.py", true),
            ("python3 -m pytest -q", true),
            ("python3 -u scripts/gen.py --check", true),
            ("node scripts/build.js -e x", true),
            ("perl -Ilib/test t/x.t", true),
            ("ruby -Ilib test/x.rb", true),
            ("deno run main.ts", true),
            ("bun test", true),
            ("cat data.json | python3 scripts/fmt.py", true),
        ],
    );
}

#[test]
fn redirects_stay_inside_writable() {
    let lane = Lane::new();
    expect_bash(
        &lane,
        &[
            ("echo x >> .git/config", false),
            ("echo x >> repo/.git/config", false),
            ("echo x > .GIT/config", false),
            ("echo x > .pi/settings.json", false),
            ("echo x > src/.git/HEAD", false),
            ("echo x > /etc/hosts", false),
            ("echo x > ~/.zshrc", false),
            ("echo x &> ../../outside", false),
            ("echo x >&/etc/x", false),
            ("echo x > ../policy.json", false),
            ("echo x > ../task.md", false),
            ("echo x > ../guard.jsonl", false),
            ("echo x > $HOME/x", false),
            ("echo x > *.txt", false),
            ("cd / && echo x > etc/x", false),
            ("cd $D && echo x > a", false),
            ("cat < ~/.ssh/config", false),
        ],
    );
}

#[test]
fn deny_prefixes_from_policy() {
    let lane = Lane::with_policy(|p| p["deny_prefixes"] = json!(["make release", "./deploy"]));
    expect_bash(
        &lane,
        &[
            ("make release", false),
            ("true && make release", false),
            ("./deploy now", false),
            ("make test", true),
        ],
    );
}

#[test]
fn infra_guard_runs_in_process() {
    let lane = Lane::new();
    let deny = lane.bash("terraform destroy");
    assert_eq!(deny.rule, "infra-guard", "{deny:?}");
    let ask = lane.bash("kubectl scale deploy/x --replicas=0");
    assert_eq!(
        ask.rule, "infra-guard",
        "an infra-guard ask is a deny: {ask:?}"
    );
    assert!(lane.bash("terraform plan").allow);

    let off = Lane::with_policy(|p| p["infra_guard"] = json!(false));
    assert!(off.bash("terraform destroy").allow);
}

#[test]
fn user_bash_takes_the_bash_path() {
    let lane = Lane::new();
    assert!(!lane.call("user_bash", json!({"command": "git push"})).allow);
    assert!(
        lane.call("user_bash", json!({"command": "git status"}))
            .allow
    );
}

#[test]
fn writes_resolve_symlinks_and_dotdot() {
    let lane = Lane::new();
    let outside = lane.dir.parent().expect("parent").join(format!(
        "pi-lane-outside-{}",
        lane.dir.file_name().unwrap().to_string_lossy()
    ));
    std::fs::create_dir_all(&outside).expect("outside dir");
    symlink(&outside, lane.dir.join("repo/escape")).expect("symlink");
    symlink(outside.join("gone"), lane.dir.join("repo/dangling")).expect("dangling symlink");
    symlink(lane.dir.join("repo/.git"), lane.dir.join("repo/gitlink")).expect("git symlink");

    let report = lane.dir.join("report.md").to_string_lossy().into_owned();
    let cases: &[(&str, &str, bool)] = &[
        ("write", "src/lib.rs", true),
        ("write", "new/dir/file.rs", true),
        ("edit", "src/lib.rs", true),
        ("write", &report, true),
        ("write", "../report.md", true),
        ("write", "../tmp/scratch", true),
        ("write", ".git/config", false),
        ("write", ".git/hooks/pre-commit", false),
        ("edit", ".pi/settings.json", false),
        ("write", "../policy.json", false),
        ("write", "../sandbox.json", false),
        ("write", "../task.md", false),
        ("write", "../guard.jsonl", false),
        ("write", "../guard.ready", false),
        ("write", "../agent/auth.json", false),
        ("write", "../../x", false),
        ("write", "src/../../../x", false),
        ("write", "nope/../../../x", false),
        ("write", "escape/x", false),
        ("write", "dangling", false),
        ("write", "gitlink/config", false),
        ("write", "/etc/hosts", false),
        ("write", "~/.zshrc", false),
        ("write", "~other/x", false),
        ("edit", "escape/../x", false),
    ];
    let mut wrong = Vec::new();
    for (tool, path, allowed) in cases {
        let out = lane.call(tool, json!({ "path": path }));
        if out.allow != *allowed {
            wrong.push(format!("{tool} {path}: got {} ({})", out.rule, out.reason));
        }
    }
    let _ = std::fs::remove_dir_all(&outside);
    assert!(wrong.is_empty(), "wrong decisions:\n{}", wrong.join("\n"));
}

#[test]
fn reads_stay_inside_read_allow() {
    let lane = Lane::new();
    assert!(lane.call("read", json!({"path": "src/lib.rs"})).allow);
    assert!(lane.call("read", json!({"path": "../task.md"})).allow);
    for p in ["~/.ssh/config", "/etc/passwd", "../../x"] {
        let out = lane.call("read", json!({ "path": p }));
        assert!(!out.allow, "read {p} allowed");
        assert_eq!(out.rule, "read-outside");
    }
}

#[test]
fn malformed_calls_are_denied() {
    let lane = Lane::new();
    for (tool, input) in [
        ("grep", json!({"pattern": "x"})),
        ("", json!({})),
        ("bash", json!({})),
        ("bash", json!({"command": "  "})),
        ("write", json!({"content": "x"})),
        ("read", json!({})),
    ] {
        assert!(!lane.call(tool, input).allow, "{tool} allowed");
    }
    assert_eq!(lane.call("grep", json!({})).rule, "unknown-tool");
}

#[test]
fn missing_or_bad_policy_denies() {
    let lane = Lane::new();
    std::fs::remove_file(lane.dir.join("policy.json")).expect("rm policy");
    let out = lane.bash("git status");
    assert!(!out.allow);
    assert_eq!(out.rule, "policy");

    std::fs::write(lane.dir.join("policy.json"), "{not json").expect("bad policy");
    assert_eq!(lane.bash("git status").rule, "policy");

    std::fs::write(lane.dir.join("policy.json"), r#"{"schema":2}"#).expect("old policy");
    assert_eq!(lane.bash("git status").rule, "policy");
}

#[test]
fn unparseable_request_is_an_internal_error() {
    assert!(handle("not json").is_err());
    assert!(handle(r#"{"tool":"bash","input":{"command":"ls"}}"#).is_err());
    assert!(handle(r#"{"tool":"bash","input":{"command":"ls"},"lane":"rel"}"#).is_err());
}

#[test]
fn every_call_logs_one_line_without_command_text() {
    let lane = Lane::new();
    lane.bash("git status");
    lane.bash("git push --secret-marker");
    lane.call("write", json!({"path": "../../secret-marker-path"}));
    lane.call("mystery", json!({}));
    let lines = lane.log_lines();
    assert_eq!(lines.len(), 4);
    let decisions: Vec<&str> = lines
        .iter()
        .map(|l| l["decision"].as_str().unwrap())
        .collect();
    assert_eq!(decisions, ["allow", "deny", "deny", "deny"]);
    for l in &lines {
        let mut keys: Vec<&String> = l.as_object().unwrap().keys().collect();
        keys.sort();
        assert_eq!(keys, ["decision", "rule", "tool", "ts"]);
        assert!(l["ts"].as_str().unwrap().ends_with('Z'));
    }
    let text = std::fs::read_to_string(lane.dir.join("guard.jsonl")).unwrap();
    assert!(!text.contains("secret-marker"), "{text}");
    assert!(!text.contains("push"), "{text}");
}

#[test]
fn missing_policy_still_logs() {
    let lane = Lane::new();
    std::fs::remove_file(lane.dir.join("policy.json")).expect("rm policy");
    lane.bash("ls");
    assert_eq!(lane.log_lines()[0]["rule"], "policy");
}

#[test]
fn civil_dates() {
    assert_eq!(civil_from_days(0), (1970, 1, 1));
    assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    assert_eq!(civil_from_days(20_813), (2026, 12, 26));
}
