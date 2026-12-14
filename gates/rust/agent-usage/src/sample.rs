//! Per-lane CPU and memory from a process table, and a summary over many
//! samples. Pure: the caller runs `ps` and `hc`.

use std::collections::HashMap;

pub struct Proc {
    pub pid: u32,
    pub ppid: u32,
    /// `ps` %cpu: on macOS a decaying average, so a sample reflects the last
    /// minute or so rather than an instant.
    pub cpu_pct: f64,
    pub rss_kb: u64,
}

/// Parses `ps -A -o pid=,ppid=,%cpu=,rss=`.
pub fn parse_ps(text: &str) -> Vec<Proc> {
    text.lines()
        .filter_map(|line| {
            let mut f = line.split_whitespace();
            Some(Proc {
                pid: f.next()?.parse().ok()?,
                ppid: f.next()?.parse().ok()?,
                cpu_pct: f.next()?.parse().ok()?,
                rss_kb: f.next()?.parse().ok()?,
            })
        })
        .collect()
}

#[derive(Debug, PartialEq)]
pub struct TreeUsage {
    pub cpu_pct: f64,
    pub rss_kb: u64,
    pub procs: usize,
}

/// CPU and RSS summed over `root` and every descendant: a lane's builds and
/// tools count against the lane that started them.
pub fn tree_usage(procs: &[Proc], root: u32) -> TreeUsage {
    let mut children: HashMap<u32, Vec<usize>> = HashMap::new();
    for (i, p) in procs.iter().enumerate() {
        children.entry(p.ppid).or_default().push(i);
    }
    let mut usage = TreeUsage {
        cpu_pct: 0.0,
        rss_kb: 0,
        procs: 0,
    };
    let mut stack: Vec<usize> = procs
        .iter()
        .position(|p| p.pid == root)
        .into_iter()
        .collect();
    while let Some(i) = stack.pop() {
        let p = &procs[i];
        usage.cpu_pct += p.cpu_pct;
        usage.rss_kb += p.rss_kb;
        usage.procs += 1;
        if let Some(kids) = children.get(&p.pid) {
            stack.extend(kids.iter().copied().filter(|&k| procs[k].pid != p.pid));
        }
    }
    usage
}

/// One sample line as written by `agent-usage sample`.
pub struct Sample {
    pub cores: u32,
    pub load1: f64,
    /// (cpu %, rss KiB) per lane.
    pub lanes: Vec<(f64, u64)>,
}

pub struct SampleSummary {
    pub samples: usize,
    /// p50, p90, max of each measure across samples.
    pub lanes: [f64; 3],
    pub lane_cores: [f64; 3],
    pub lane_ram_gib: [f64; 3],
    pub per_lane_cpu_pct: [f64; 3],
    pub per_lane_ram_gib: [f64; 3],
    pub load_per_core: [f64; 3],
}

fn spread(mut values: Vec<f64>) -> [f64; 3] {
    values.sort_by(f64::total_cmp);
    let at = |q: f64| {
        values
            .get(((values.len().saturating_sub(1)) as f64 * q) as usize)
            .copied()
            .unwrap_or(0.0)
    };
    [at(0.5), at(0.9), values.last().copied().unwrap_or(0.0)]
}

const KIB_PER_GIB: f64 = 1024.0 * 1024.0;

pub fn summarize_samples(samples: &[Sample]) -> SampleSummary {
    let per_lane = samples.iter().flat_map(|s| s.lanes.iter());
    SampleSummary {
        samples: samples.len(),
        lanes: spread(samples.iter().map(|s| s.lanes.len() as f64).collect()),
        lane_cores: spread(
            samples
                .iter()
                .map(|s| s.lanes.iter().map(|l| l.0).sum::<f64>() / 100.0)
                .collect(),
        ),
        lane_ram_gib: spread(
            samples
                .iter()
                .map(|s| s.lanes.iter().map(|l| l.1).sum::<u64>() as f64 / KIB_PER_GIB)
                .collect(),
        ),
        per_lane_cpu_pct: spread(per_lane.clone().map(|l| l.0).collect()),
        per_lane_ram_gib: spread(per_lane.map(|l| l.1 as f64 / KIB_PER_GIB).collect()),
        load_per_core: spread(
            samples
                .iter()
                .map(|s| s.load1 / f64::from(s.cores.max(1)))
                .collect(),
        ),
    }
}

#[cfg(test)]
#[path = "sample_tests.rs"]
mod tests;
