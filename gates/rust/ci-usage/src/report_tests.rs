use super::*;

fn run(id: u64, name: &str, event: &str, branch: &str) -> Run {
    Run {
        id,
        name: name.into(),
        event: event.into(),
        head_branch: Some(branch.into()),
        status: "completed".into(),
        run_attempt: 1,
    }
}

fn job(name: &str, runner: &str, seconds: u32, conclusion: &str) -> Job {
    Job {
        name: name.into(),
        labels: vec![runner.into()],
        started_at: Some("2026-09-25T10:00:00Z".into()),
        completed_at: Some(format!(
            "2026-09-25T10:{:02}:{:02}Z",
            seconds / 60,
            seconds % 60
        )),
        conclusion: Some(conclusion.into()),
        steps: 4,
    }
}

#[test]
fn every_job_is_billed_to_its_workflow_trigger_and_name() {
    let runs = vec![
        (
            run(1, "Quality Gates", "pull_request", "feat/x"),
            Some(vec![
                job("vitest 1/8", "ubuntu-latest", 90, "success"),
                job("vitest 2/8", "ubuntu-latest", 30, "success"),
            ]),
        ),
        (
            run(2, "Release", "workflow_dispatch", "main"),
            Some(vec![
                job("build-windows", "windows-latest", 600, "success"),
                job("build-macos", "self-hosted", 600, "success"),
            ]),
        ),
    ];
    let usage = tally(&runs);
    assert_eq!(usage.total.billed(Sku::Linux), 3);
    assert_eq!(usage.total.billed(Sku::Windows), 10);
    assert_eq!(usage.total.billed(Sku::SelfHosted), 10);
    assert_eq!(usage.total.billed_total(), 13);
    assert_eq!(usage.by_workflow["Quality Gates"].count, 1);
    assert_eq!(
        usage.by_trigger[&(
            "Release".to_string(),
            "workflow_dispatch".to_string(),
            "main"
        )]
            .billed_total(),
        10
    );
    assert_eq!(
        usage.by_job[&("Quality Gates".to_string(), "vitest 1/8".to_string())].billed(Sku::Linux),
        2
    );
}

#[test]
fn cancelled_minutes_are_billed_and_counted_apart() {
    let runs = vec![(
        run(1, "Web", "push", "main"),
        Some(vec![job("deploy order", "ubuntu-latest", 300, "cancelled")]),
    )];
    let usage = tally(&runs);
    assert_eq!(usage.total.billed_total(), 5);
    assert_eq!(usage.total.cancelled_minutes, 5);
}

#[test]
fn a_run_without_job_data_is_reported_not_guessed() {
    let runs = vec![(run(1, "Web", "push", "main"), None)];
    let usage = tally(&runs);
    assert_eq!(usage.runs_without_jobs, 1);
    assert_eq!(usage.total.billed_total(), 0);
}
