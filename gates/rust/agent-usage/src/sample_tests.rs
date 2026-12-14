use super::*;

const PS: &str = "    1     0   0.5  1000
  100     1  10.0  2000
  101   100  50.0  3000
  102   101  25.0  4000
  200     1  99.0  9000
";

#[test]
fn a_lane_counts_its_whole_process_tree_and_nothing_else() {
    let procs = parse_ps(PS);
    assert_eq!(
        tree_usage(&procs, 100),
        TreeUsage {
            cpu_pct: 85.0,
            rss_kb: 9000,
            procs: 3
        }
    );
}

#[test]
fn a_missing_root_uses_nothing() {
    let procs = parse_ps(PS);
    assert_eq!(tree_usage(&procs, 999).procs, 0);
}

#[test]
fn pid_zero_parenting_itself_does_not_loop() {
    let procs = parse_ps("0 0 1.0 10\n1 0 1.0 10\n");
    assert_eq!(tree_usage(&procs, 0).procs, 2);
}

#[test]
fn lane_cores_are_summed_cpu_percent_over_100() {
    let samples = vec![
        Sample {
            cores: 12,
            load1: 6.0,
            lanes: vec![(150.0, 1024 * 1024), (50.0, 1024 * 1024)],
        },
        Sample {
            cores: 12,
            load1: 12.0,
            lanes: vec![(400.0, 2 * 1024 * 1024)],
        },
    ];
    let summary = summarize_samples(&samples);
    assert_eq!(summary.samples, 2);
    assert!((summary.lane_cores[2] - 4.0).abs() < 1e-9);
    assert!((summary.lane_ram_gib[0] - 2.0).abs() < 1e-9);
    assert!((summary.load_per_core[2] - 1.0).abs() < 1e-9);
}
