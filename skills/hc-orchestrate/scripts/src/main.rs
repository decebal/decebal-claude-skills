mod advise;
mod argv;
mod collect;
mod config;
mod crypto;
mod ctx;
mod doctor;
mod gate;
mod lane;
mod launch;
mod outcome;
mod policy;
mod proc;
mod providers;
mod sandbox;
mod sensitive;
mod spool;
mod store;
mod wait;

#[cfg(test)]
mod collect_tests;
#[cfg(test)]
mod guard_ext_tests;
#[cfg(test)]
mod launch_tests;
#[cfg(test)]
mod policy_tests;
#[cfg(test)]
mod sandbox_tests;
#[cfg(test)]
mod store_tests;
#[cfg(test)]
mod testkit;

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use serde_json::Value;

#[derive(Parser)]
#[command(
    name = "hc-route",
    about = "Start hc-orchestrate pi lanes in a clone, inside srt, behind pi-guard"
)]
struct Cli {
    /// Runtimes table replacing the compiled-in one.
    #[arg(long, global = true)]
    runtimes: Option<PathBuf>,
    #[command(subcommand)]
    cmd: Cmd,
}

// Parsed once per process; boxing the large variant buys nothing.
#[allow(clippy::large_enum_variant)]
#[derive(Subcommand)]
enum Cmd {
    /// Copy pi-guard, the local rules and the sandbox templates to the share dir; write the lane PATH.
    Install,
    /// Decide a lane's runtime from its flags and the manual choice; log it.
    Advise {
        #[arg(long)]
        batch: String,
        #[arg(long)]
        lane: String,
        #[arg(long)]
        role: String,
        #[arg(long)]
        worktree: String,
        #[arg(long)]
        branch: String,
        #[arg(long)]
        tier: String,
        #[arg(long)]
        goal: String,
        #[arg(long)]
        done_when: String,
        #[arg(long)]
        task: String,
        #[arg(long)]
        lane_file: String,
        /// JSON array: the Claude launch line.
        #[arg(long)]
        claude_argv: String,
        /// `claude` or `pi:<provider>:<model>`; required in rollout step 1.
        #[arg(long)]
        manual: String,
        #[arg(long, value_delimiter = ',')]
        writes: Vec<String>,
        #[arg(long)]
        private: bool,
        #[arg(long)]
        template: Option<String>,
        #[arg(long)]
        no_route: bool,
    },
    /// Start the decided runtime. Exit 3: runtime none; 4: guard not loaded; 5: refused.
    Launch {
        #[arg(long)]
        decision_id: String,
        #[arg(long)]
        resume: bool,
    },
    /// Wait for a lane's report, its terminal's exit, or the timeout.
    Wait {
        #[arg(long, conflicts_with = "batch")]
        decision_id: Option<String>,
        #[arg(long, requires = "any")]
        batch: Option<String>,
        #[arg(long)]
        any: bool,
        #[arg(long, default_value_t = wait::DEFAULT_TIMEOUT)]
        timeout: u64,
    },
    /// End a pi lane and fetch its commits into refs/hc-route/<id>.
    Collect {
        #[arg(long)]
        decision_id: String,
    },
    /// Run a command on a fresh checkout of refs/hc-route/<id>, sandboxed, offline.
    Gate {
        #[arg(long)]
        decision_id: String,
        #[arg(last = true, required = true)]
        command: Vec<String>,
    },
    /// Fast-forward the worktree's branch to refs/hc-route/<id>.
    Land {
        #[arg(long)]
        decision_id: String,
        #[arg(long)]
        review_clean: bool,
        #[arg(long)]
        reviewed_sensitive: bool,
    },
    /// Record how a lane ended; removes its lane directory.
    Outcome {
        #[arg(long)]
        decision_id: Option<String>,
        #[arg(long)]
        batch: Option<String>,
        #[arg(long)]
        lane: Option<String>,
        #[arg(long)]
        result: String,
        #[arg(long, default_value_t = 0)]
        rework: u32,
        #[arg(long, default_value_t = 0)]
        findings: u32,
        #[arg(long)]
        hit_quota: bool,
        #[arg(long)]
        guard_miss: bool,
        #[arg(long)]
        reviewed_sensitive: bool,
    },
    /// Provider readiness, installed files, the guard probe and Build checks.
    Doctor {
        #[arg(long, requires = "evidence")]
        record_check: Option<u32>,
        #[arg(long)]
        evidence: Option<PathBuf>,
    },
    /// List a batch's lane dirs, spool files and refs; --apply removes those with an outcome.
    Sweep {
        #[arg(long)]
        batch: String,
        #[arg(long)]
        apply: bool,
    },
}

fn print(v: &Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{v}");
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let ctx = match ctx::Ctx::from_env(cli.runtimes.as_deref()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("hc-route: {e}");
            return ExitCode::FAILURE;
        }
    };
    match dispatch(&ctx, cli.cmd) {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("hc-route: {e}");
            ExitCode::FAILURE
        }
    }
}

fn dispatch(ctx: &ctx::Ctx, cmd: Cmd) -> Result<u8, String> {
    match cmd {
        Cmd::Install => print(&doctor::install(ctx)?),
        Cmd::Advise {
            batch,
            lane,
            role,
            worktree,
            branch,
            tier,
            goal,
            done_when,
            task,
            lane_file,
            claude_argv,
            manual,
            writes,
            private,
            template,
            no_route,
        } => {
            let killed = no_route
                || !ctx.config.enabled()
                || std::env::var("HC_ROUTE").is_ok_and(|v| v == "off");
            let args = advise::Args {
                batch,
                lane,
                role,
                worktree,
                branch,
                tier,
                goal,
                done_when,
                task,
                lane_file,
                claude_argv,
                manual,
                writes,
                private,
                template,
            };
            print(&advise::run(ctx, &args, killed)?);
        }
        Cmd::Launch {
            decision_id,
            resume,
        } => {
            let done = launch::run(ctx, &decision_id, resume)?;
            print(&done.out);
            return Ok(done.exit as u8);
        }
        Cmd::Wait {
            decision_id,
            batch,
            any: _,
            timeout,
        } => {
            if decision_id.is_none() && batch.is_none() {
                return Err("give --decision-id, or --batch with --any".into());
            }
            print(&wait::run(
                ctx,
                decision_id.into_iter().collect(),
                batch.as_deref(),
                timeout,
            )?);
        }
        Cmd::Collect { decision_id } => print(&collect::run(ctx, &decision_id)?),
        Cmd::Gate {
            decision_id,
            command,
        } => {
            let (exit, out) = gate::gate(ctx, &decision_id, &command)?;
            print!("{}", out.stdout);
            eprint!("{}", out.stderr);
            return Ok(u8::try_from(exit).unwrap_or(1));
        }
        Cmd::Land {
            decision_id,
            review_clean,
            reviewed_sensitive,
        } => print(&gate::land(
            ctx,
            &decision_id,
            review_clean,
            reviewed_sensitive,
        )?),
        Cmd::Outcome {
            decision_id,
            batch,
            lane,
            result,
            rework,
            findings,
            hit_quota,
            guard_miss,
            reviewed_sensitive,
        } => print(&outcome::run(
            ctx,
            &outcome::Args {
                decision_id,
                batch,
                lane,
                result,
                rework,
                findings,
                hit_quota,
                guard_miss,
                reviewed_sensitive,
            },
        )?),
        Cmd::Doctor {
            record_check,
            evidence,
        } => match (record_check, evidence) {
            (Some(n), Some(path)) => {
                let fp = providers::record_check(ctx, n, &path)?;
                print(&serde_json::json!({"recorded": n, "fingerprint": fp}));
            }
            _ => print(&doctor::doctor(ctx)),
        },
        Cmd::Sweep { batch, apply } => print(&outcome::sweep(ctx, &batch, apply)?),
    }
    Ok(0)
}
