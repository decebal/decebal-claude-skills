// pi-guard: passes every pi tool call and `!command` to `claude-guard pi-lane`
// and blocks unless it answers allow. It holds no rules. Any failure blocks:
// a missing flag, a spawn error, a non-zero exit, output that is not one
// allow line, or no answer within 5 seconds. An allowed shell command runs
// under `srt` with the lane's sandbox.json, so it and everything it starts
// stay inside the sandbox while pi itself does not.
import { createLocalBashOperations } from "@earendil-works/pi-coding-agent";
import { spawn } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const TIMEOUT_MS = 5000;

type Verdict = { allow: boolean; reason: string };

export function ask(bin: string, lane: string, tool: string, input: unknown): Promise<Verdict> {
  if (!bin || !lane) return Promise.resolve({ allow: false, reason: "pi-guard flags not set" });
  return new Promise((resolve) => {
    let done = false;
    const finish = (v: Verdict) => {
      if (done) return;
      done = true;
      clearTimeout(timer);
      resolve(v);
    };
    let child;
    try {
      // Own process group, so the timeout kills anything the guard started.
      child = spawn(bin, ["pi-lane"], { stdio: ["pipe", "pipe", "ignore"], detached: true });
    } catch (e) {
      finish({ allow: false, reason: `guard did not start: ${e}` });
      return;
    }
    const timer = setTimeout(() => {
      try {
        process.kill(-child.pid, "SIGKILL");
      } catch {}
      finish({ allow: false, reason: "guard timed out" });
    }, TIMEOUT_MS);
    let out = "";
    child.stdout.on("data", (d: Buffer) => {
      out += d.toString();
    });
    child.on("error", (e: Error) => finish({ allow: false, reason: `guard error: ${e.message}` }));
    child.on("close", (code: number | null) => {
      if (code !== 0) return finish({ allow: false, reason: `guard exited ${code}` });
      const lines = out.split("\n").filter((l) => l.trim() !== "");
      if (lines.length !== 1) return finish({ allow: false, reason: "guard output unreadable" });
      try {
        const v = JSON.parse(lines[0]);
        if (v.decision === "allow") return finish({ allow: true, reason: String(v.reason ?? "") });
        finish({ allow: false, reason: String(v.reason ?? "denied") });
      } catch {
        finish({ allow: false, reason: "guard output unreadable" });
      }
    });
    child.stdin.on("error", () => {});
    child.stdin.end(JSON.stringify({ tool, input, lane }));
  });
}

function quote(s: string): string {
  return `'${s.replace(/'/g, `'\\''`)}'`;
}

// srt keeps its proxy socket in TMPDIR; the lane's tmp path is too long for a
// unix socket, so srt gets /tmp and the command gets the lane's tmp.
export function sandboxed(srt: string, lane: string, command: string): string {
  // The owner's git config is unreadable in the sandbox, and git stops on it.
  const git =
    "GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_COUNT=1 " +
    "GIT_CONFIG_KEY_0=core.excludesFile GIT_CONFIG_VALUE_0=/dev/null";
  const inner = `export TMPDIR=${quote(join(lane, "tmp"))} ${git}; ${command}`;
  return `TMPDIR=/tmp ${quote(srt)} --settings ${quote(join(lane, "sandbox.json"))} -c ${quote(inner)}`;
}

export default function (pi: any) {
  pi.registerFlag("pi-guard-bin", { description: "claude-guard binary", type: "string", default: "" });
  pi.registerFlag("pi-guard-lane", { description: "hc-route lane directory", type: "string", default: "" });
  pi.registerFlag("pi-guard-srt", { description: "srt binary", type: "string", default: "" });
  let bin = "";
  let lane = "";
  let srt = "";

  pi.on("session_start", async () => {
    bin = String(pi.getFlag("pi-guard-bin") ?? "");
    lane = String(pi.getFlag("pi-guard-lane") ?? "");
    srt = String(pi.getFlag("pi-guard-srt") ?? "");
    if (!bin || !lane || !srt) return;
    const policy = JSON.parse(readFileSync(join(lane, "policy.json"), "utf8"));
    writeFileSync(join(lane, "guard.ready"), String(policy.nonce));
  });

  pi.on("tool_call", async (event: any) => {
    const v = await ask(bin, lane, event.toolName, event.input);
    if (!v.allow) return { block: true, reason: `pi-guard: ${v.reason}` };
    if (event.toolName === "bash") {
      if (!srt) return { block: true, reason: "pi-guard: srt flag not set" };
      event.input.command = sandboxed(srt, lane, String(event.input.command));
    }
    return undefined;
  });

  pi.on("user_bash", async (event: any) => {
    const v = await ask(bin, lane, "user_bash", { command: event.command });
    if (!v.allow || !srt) {
      const reason = v.allow ? "srt flag not set" : v.reason;
      return {
        result: { output: `pi-guard: ${reason}\n`, exitCode: 1, cancelled: false, truncated: false },
      };
    }
    const local = createLocalBashOperations();
    return {
      operations: {
        exec(command: string, cwd: string, options: any) {
          return local.exec(sandboxed(srt, lane, command), cwd, options);
        },
      },
    };
  });
}
