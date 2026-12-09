use super::*;

fn job(labels: &[&str], started: &str, completed: &str, steps: usize, conclusion: &str) -> Job {
    Job {
        name: "job".into(),
        labels: labels.iter().map(|label| (*label).to_string()).collect(),
        started_at: Some(started.into()),
        completed_at: Some(completed.into()),
        conclusion: Some(conclusion.into()),
        steps,
    }
}

#[test]
fn a_job_is_rounded_up_to_the_whole_minute() {
    let five_seconds = job(
        &["ubuntu-latest"],
        "2026-09-30T10:00:00Z",
        "2026-09-30T10:00:05Z",
        3,
        "success",
    );
    let sixty_one = job(
        &["ubuntu-latest"],
        "2026-09-30T10:00:00Z",
        "2026-09-30T10:01:01Z",
        3,
        "success",
    );
    let exactly_two = job(
        &["ubuntu-latest"],
        "2026-09-30T10:00:00Z",
        "2026-09-30T10:02:00Z",
        3,
        "failure",
    );
    assert_eq!(billed_minutes(&five_seconds), 1);
    assert_eq!(billed_minutes(&sixty_one), 2);
    assert_eq!(billed_minutes(&exactly_two), 2);
}

#[test]
fn a_job_refused_before_a_runner_took_it_costs_nothing() {
    let refused = job(
        &["ubuntu-latest"],
        "2026-09-30T16:12:00Z",
        "2026-09-30T16:12:04Z",
        0,
        "failure",
    );
    let skipped = job(
        &["ubuntu-latest"],
        "2026-09-30T16:12:00Z",
        "2026-09-30T16:12:00Z",
        0,
        "skipped",
    );
    assert_eq!(billed_minutes(&refused), 0);
    assert_eq!(billed_minutes(&skipped), 0);
}

#[test]
fn the_runner_label_names_the_sku() {
    let labels = |values: &[&str]| {
        values
            .iter()
            .map(|value| (*value).to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(Sku::of(&labels(&["ubuntu-latest"])), Sku::Linux);
    assert_eq!(Sku::of(&labels(&["windows-latest"])), Sku::Windows);
    assert_eq!(Sku::of(&labels(&["macos-14"])), Sku::MacOs);
    assert_eq!(
        Sku::of(&labels(&["self-hosted", "macOS", "ARM64"])),
        Sku::SelfHosted
    );
}
