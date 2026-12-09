//! Fold jobs into billed minutes per workflow, trigger and job, and render the
//! tables. Dollars use the per-SKU price from GitHub's usage report; a SKU the
//! report did not price shows minutes only.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::bill::{billed_minutes, held_seconds, Job, Run, Sku};
use crate::billing::Billing;
use crate::time::format_date;

#[derive(Debug, Default, Clone)]
pub struct Tally {
    pub count: u64,
    pub minutes: BTreeMap<Sku, u64>,
    pub raw_seconds: i64,
    pub cancelled_minutes: u64,
}

impl Tally {
    fn add(&mut self, job: &Job) {
        let sku = Sku::of(&job.labels);
        let minutes = billed_minutes(job);
        *self.minutes.entry(sku).or_default() += minutes;
        if sku != Sku::SelfHosted {
            self.raw_seconds += held_seconds(job).unwrap_or(0);
            if job.conclusion.as_deref() == Some("cancelled") {
                self.cancelled_minutes += minutes;
            }
        }
    }

    pub fn billed(&self, sku: Sku) -> u64 {
        self.minutes.get(&sku).copied().unwrap_or(0)
    }

    pub fn billed_total(&self) -> u64 {
        Sku::BILLED.iter().map(|sku| self.billed(*sku)).sum()
    }

    pub fn cost(&self, prices: &Prices) -> f64 {
        Sku::BILLED
            .iter()
            .filter_map(|sku| {
                prices
                    .get(sku)
                    .map(|price| price * self.billed(*sku) as f64)
            })
            .sum()
    }
}

pub type Prices = BTreeMap<Sku, f64>;

#[derive(Debug, Default)]
pub struct Usage {
    pub total: Tally,
    pub by_workflow: BTreeMap<String, Tally>,
    pub by_trigger: BTreeMap<(String, String, &'static str), Tally>,
    pub by_job: BTreeMap<(String, String), Tally>,
    pub runs: u64,
    pub runs_not_completed: u64,
    pub runs_without_jobs: u64,
}

pub fn tally(runs: &[(Run, Option<Vec<Job>>)]) -> Usage {
    let mut usage = Usage::default();
    for (run, jobs) in runs {
        usage.runs += 1;
        if run.status != "completed" {
            usage.runs_not_completed += 1;
            continue;
        }
        let Some(jobs) = jobs else {
            usage.runs_without_jobs += 1;
            continue;
        };
        let workflow = usage.by_workflow.entry(run.name.clone()).or_default();
        workflow.count += 1;
        let trigger = usage
            .by_trigger
            .entry((run.name.clone(), run.event.clone(), run.branch_class()))
            .or_default();
        trigger.count += 1;
        for job in jobs {
            usage.total.add(job);
            if let Some(tally) = usage.by_workflow.get_mut(&run.name) {
                tally.add(job);
            }
            if let Some(tally) =
                usage
                    .by_trigger
                    .get_mut(&(run.name.clone(), run.event.clone(), run.branch_class()))
            {
                tally.add(job);
            }
            let by_job = usage
                .by_job
                .entry((run.name.clone(), job.name.clone()))
                .or_default();
            if held_seconds(job).is_some() {
                by_job.count += 1;
            }
            by_job.add(job);
        }
    }
    usage
}

/// Prices from the usage report, keyed by the SKU it billed.
pub fn prices(billing: &Billing) -> Prices {
    Sku::BILLED
        .iter()
        .filter_map(|sku| {
            billing
                .by_sku
                .get(sku.billing_name())
                .filter(|total| total.price > 0.0)
                .map(|total| (*sku, total.price))
        })
        .collect()
}

pub fn render(
    repo: &str,
    since: i64,
    until: i64,
    usage: &Usage,
    billing: &Billing,
    top: usize,
) -> String {
    let prices = prices(billing);
    let total_cost = usage.total.cost(&prices);
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# GitHub Actions usage: {repo}, {} .. {}\n",
        format_date(since),
        format_date(until)
    );
    let _ = writeln!(
        out,
        "{} runs; {} not completed, {} without job data.\n",
        usage.runs, usage.runs_not_completed, usage.runs_without_jobs
    );
    let _ = writeln!(
        out,
        "| SKU | billed min (jobs) | billed min (GitHub) | $ (GitHub) |\n|---|---:|---:|---:|"
    );
    for sku in Sku::BILLED {
        let github = billing.by_sku.get(sku.billing_name());
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} |",
            sku.billing_name(),
            usage.total.billed(sku),
            github.map_or("-".into(), |total| format!("{:.0}", total.quantity)),
            github.map_or("-".into(), |total| format!("{:.2}", total.net)),
        );
    }
    let raw_minutes = usage.total.raw_seconds as f64 / 60.0;
    let _ = writeln!(
        out,
        "\nRunner time {raw_minutes:.0} min, billed {} min: {:.0} min is per-job rounding. Cancelled jobs billed {} min. Self-hosted (free) {} min.\n",
        usage.total.billed_total(),
        usage.total.billed_total() as f64 - raw_minutes,
        usage.total.cancelled_minutes,
        usage.total.billed(Sku::SelfHosted),
    );
    for problem in &billing.unreadable {
        let _ = writeln!(out, "Billing: {problem}.\n");
    }

    let _ = writeln!(out, "## By workflow\n\n| workflow | runs | Linux | Windows | macOS | $ | share |\n|---|---:|---:|---:|---:|---:|---:|");
    for (name, tally) in ranked(&usage.by_workflow, &prices) {
        let cost = tally.cost(&prices);
        let _ = writeln!(
            out,
            "| {name} | {} | {} | {} | {} | {cost:.2} | {:.0}% |",
            tally.count,
            tally.billed(Sku::Linux),
            tally.billed(Sku::Windows),
            tally.billed(Sku::MacOs),
            share(cost, total_cost),
        );
    }

    let _ = writeln!(out, "\n## By workflow, event and branch\n\n| workflow | event | branch | runs | billed min | min/run | $ |\n|---|---|---|---:|---:|---:|---:|");
    for ((name, event, branch), tally) in ranked(&usage.by_trigger, &prices) {
        let _ = writeln!(
            out,
            "| {name} | {event} | {branch} | {} | {} | {:.1} | {:.2} |",
            tally.count,
            tally.billed_total(),
            per(tally.billed_total(), tally.count),
            tally.cost(&prices),
        );
    }

    let _ = writeln!(out, "\n## Top {top} jobs\n\n| workflow | job | times run | billed min | min/run | cancelled min | $ |\n|---|---|---:|---:|---:|---:|---:|");
    for ((workflow, job), tally) in ranked(&usage.by_job, &prices).into_iter().take(top) {
        let _ = writeln!(
            out,
            "| {workflow} | {job} | {} | {} | {:.1} | {} | {:.2} |",
            tally.count,
            tally.billed_total(),
            per(tally.billed_total(), tally.count),
            tally.cancelled_minutes,
            tally.cost(&prices),
        );
    }
    out
}

fn ranked<'a, K: Clone>(map: &'a BTreeMap<K, Tally>, prices: &Prices) -> Vec<(K, &'a Tally)> {
    let mut rows: Vec<(K, &Tally)> = map
        .iter()
        .map(|(key, tally)| (key.clone(), tally))
        .collect();
    rows.sort_by(|a, b| {
        b.1.cost(prices)
            .total_cmp(&a.1.cost(prices))
            .then(b.1.billed_total().cmp(&a.1.billed_total()))
    });
    rows
}

fn share(part: f64, whole: f64) -> f64 {
    if whole > 0.0 {
        part * 100.0 / whole
    } else {
        0.0
    }
}

fn per(minutes: u64, count: u64) -> f64 {
    if count == 0 {
        0.0
    } else {
        minutes as f64 / count as f64
    }
}

#[cfg(test)]
#[path = "report_tests.rs"]
mod tests;
