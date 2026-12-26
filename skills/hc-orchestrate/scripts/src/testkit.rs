//! A scratch home with stub `hc`, `pi`, `srt`, `claude-guard` and `ollama`
//! and a real scratch git repository. No test runs the real tools.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::json;

use crate::config::{Config, Runtimes};
use crate::ctx::{Bins, Ctx, which};
use crate::proc;

pub struct Kit {
    pub _tmp: tempfile::TempDir,
    pub root: PathBuf,
    pub ctx: Ctx,
    pub worktree: PathBuf,
}

pub fn script(path: &Path, body: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, format!("#!/bin/sh\n{body}")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// `hc run` logs its argv to `hc.log`; when `pi_loads` exists it plays a pi
/// that loaded pi-guard: writes `guard.ready` with the policy nonce and a
/// session file. `hc get` prints the state in `hc_state` (default live).
const HC_STUB: &str = r#"
D="$(dirname "$0")"
echo "$*" >> "$D/hc.log"
case "$1" in
  run)
    lane=""
    prev=""
    for a in "$@"; do
      [ "$prev" = "--pi-guard-lane" ] && lane="$a"
      prev="$a"
    done
    if [ -n "$lane" ] && [ -f "$D/pi_loads" ]; then
      sed -n 's/.*"nonce": *"\([0-9a-f]*\)".*/\1/p' "$lane/policy.json" > "$lane/guard.ready"
      mkdir -p "$lane/sessions/s" && echo '{}' > "$lane/sessions/s/session.jsonl"
    fi
    echo '{"address":"t9"}'
    ;;
  get)
    if [ -f "$D/hc_state" ]; then s="$(cat "$D/hc_state")"; else s=live; fi
    echo "{\"address\":\"t9\",\"state\":\"$s\"}"
    ;;
esac
exit 0
"#;

const PI_STUB: &str = r#"
if [ "$1" = auth ]; then
  echo '{"status":"ready","provider":"x","authType":"oauth"}'
  exit 0
fi
exit 0
"#;

/// srt: drops `--settings <file> --` and runs the rest.
const SRT_STUB: &str = r#"
[ "$1" = "--version" ] && { echo 0.0.84; exit 0; }
shift 3
exec "$@"
"#;

pub fn git(dir: &Path, args: &[&str]) -> String {
    let git = which("git").expect("git on PATH");
    let d = dir.display().to_string();
    let mut full = vec!["-C", d.as_str()];
    full.extend_from_slice(args);
    let out = proc::run(&git, &full, None, None, None, Duration::from_secs(60)).unwrap();
    assert!(out.ok(), "git {args:?}: {}", out.stderr);
    out.stdout.trim().to_string()
}

pub fn kit() -> Kit {
    let tmp = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(tmp.path()).unwrap();
    let home = root.join("home");
    let bin = root.join("bin");
    script(&bin.join("hc"), HC_STUB);
    script(&bin.join("pi"), PI_STUB);
    script(&root.join("srt-pkg/bin/srt"), SRT_STUB);
    std::fs::write(
        root.join("srt-pkg/package.json"),
        r#"{"name":"@anthropic-ai/sandbox-runtime"}"#,
    )
    .unwrap();
    script(
        &bin.join("claude-guard"),
        "echo '{\"decision\":\"allow\",\"reason\":\"\"}'\n",
    );
    script(
        &bin.join("ollama"),
        "echo 'Model'; echo '  architecture qwen3'\n",
    );
    let agent = home.join(".pi/agent");
    std::fs::create_dir_all(&agent).unwrap();
    std::fs::write(
        agent.join("auth.json"),
        json!({"openai-codex": {"type": "oauth", "access": "A"}, "xai": {"type": "api_key", "key": "X"}})
            .to_string(),
    )
    .unwrap();
    std::fs::write(
        agent.join("models.json"),
        json!({"providers": {"ollama": {"baseUrl": "http://localhost:11434/v1", "api": "openai-completions"},
                             "other": {"baseUrl": "https://example.com"}}})
        .to_string(),
    )
    .unwrap();
    let mount = root.join("mount");
    std::fs::create_dir_all(&mount).unwrap();
    let share = home.join(".local/share/hc-route");
    std::fs::create_dir_all(&share).unwrap();
    std::fs::write(share.join("pi-guard.ts"), crate::doctor::PI_GUARD_TS).unwrap();
    std::fs::write(
        share.join("pi-rules-local.md"),
        crate::doctor::PI_RULES_LOCAL,
    )
    .unwrap();
    std::fs::write(share.join("pi-rules.md"), "rules\n").unwrap();
    let worktree = root.join("wt");
    std::fs::create_dir_all(&worktree).unwrap();
    git(&worktree, &["init", "-q", "-b", "main"]);
    git(&worktree, &["config", "user.name", "Owner"]);
    git(&worktree, &["config", "user.email", "owner@example.com"]);
    git(&worktree, &["config", "commit.gpgsign", "false"]);
    std::fs::write(worktree.join("README.md"), "hello\n").unwrap();
    std::fs::write(worktree.join(".gitignore"), "target/\n").unwrap();
    git(&worktree, &["add", "README.md", ".gitignore"]);
    git(&worktree, &["commit", "-q", "-m", "init"]);
    std::fs::create_dir_all(worktree.join("target/debug")).unwrap();
    std::fs::write(worktree.join("target/debug/marker"), "built").unwrap();
    let config = Config {
        path: Some("/usr/bin:/bin".into()),
        required_checks: Some(vec![1]),
        ollama_models_mount: Some(mount),
        ..Config::default()
    };
    let ctx = Ctx {
        state: home.join(".local/state/hc-route"),
        share,
        config_path: home.join(".config/hc-route/config.toml"),
        pi_agent_dir: agent,
        home,
        config,
        runtimes: Runtimes::builtin(),
        bins: Bins {
            hc: bin.join("hc"),
            pi: bin.join("pi"),
            srt: root.join("srt-pkg/bin/srt"),
            claude_guard: bin.join("claude-guard"),
            git: which("git").unwrap(),
            ollama: bin.join("ollama"),
        },
        now: None,
        guard_wait: Duration::from_millis(1500),
        report_stable: Duration::from_millis(300),
        poll: Duration::from_millis(20),
    };
    Kit {
        _tmp: tmp,
        root,
        ctx,
        worktree,
    }
}

impl Kit {
    pub fn pass_checks(&self) {
        let ev = self.root.join("evidence.txt");
        std::fs::write(&ev, "check 1 passed").unwrap();
        crate::providers::record_check(&self.ctx, 1, &ev).unwrap();
    }

    pub fn hc_log(&self) -> String {
        std::fs::read_to_string(self.root.join("bin/hc.log")).unwrap_or_default()
    }

    pub fn pi_loads(&self) {
        std::fs::write(self.root.join("bin/pi_loads"), "").unwrap();
    }

    pub fn lane_file(&self, text: &str) -> String {
        let p = self
            .root
            .join(format!("lane-{}.md", crate::crypto::nonce()));
        std::fs::write(&p, text).unwrap();
        p.display().to_string()
    }

    pub fn advise_args(&self, lane: &str, manual: &str) -> crate::advise::Args {
        crate::advise::Args {
            batch: "b1".into(),
            lane: lane.into(),
            role: "builder".into(),
            worktree: self.worktree.display().to_string(),
            branch: "main".into(),
            tier: "rock".into(),
            goal: "add a function".into(),
            done_when: "tests pass".into(),
            task: "write the parser".into(),
            lane_file: self.lane_file("## lane\nowns src/parse.rs\n"),
            claude_argv: json!([
                self.root.join("bin/hc").display().to_string(),
                "run",
                "claude"
            ])
            .to_string(),
            manual: manual.into(),
            writes: vec!["commit".into()],
            private: false,
            template: None,
        }
    }
}
