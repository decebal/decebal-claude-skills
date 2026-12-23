use super::*;

const NOW: Policy = Policy {
    settle_secs: 0,
    tries: 3,
};

fn rec(dir: &Path, name: &str, out: &[u8], t: u64, p: Policy) -> Verdict {
    record(dir, name, out, t, p).unwrap()
}

#[test]
fn a_change_runs_until_acked_then_is_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    assert_eq!(rec(d, "job", b"a\n", 0, NOW), Verdict::Changed);
    assert_eq!(rec(d, "job", b"a\n", 1, NOW), Verdict::Changed);
    assert!(ack(d, "job").unwrap());
    assert_eq!(rec(d, "job", b"a\n", 2, NOW), Verdict::Unchanged);
    assert_eq!(rec(d, "job", b"b\n", 3, NOW), Verdict::Changed);
    assert_eq!(std::fs::read(output_path(d, "job")).unwrap(), b"b\n");
}

#[test]
fn an_unacked_change_gives_up_after_its_tries() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    for t in 0..3 {
        assert_eq!(rec(d, "job", b"a", t, NOW), Verdict::Changed);
    }
    assert_eq!(rec(d, "job", b"a", 3, NOW), Verdict::GaveUp);
    assert_eq!(rec(d, "job", b"b", 4, NOW), Verdict::Changed);
}

#[test]
fn a_change_waits_out_the_settle_time() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let p = Policy {
        settle_secs: 600,
        tries: 3,
    };
    assert_eq!(rec(d, "job", b"a", 1000, p), Verdict::Settling);
    assert_eq!(rec(d, "job", b"b", 1500, p), Verdict::Settling);
    assert_eq!(rec(d, "job", b"b", 2000, p), Verdict::Settling);
    assert_eq!(rec(d, "job", b"b", 2100, p), Verdict::Changed);
}

#[test]
fn going_back_to_the_acked_output_drops_the_pending_change() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    rec(d, "job", b"a", 0, NOW);
    ack(d, "job").unwrap();
    assert_eq!(rec(d, "job", b"b", 1, NOW), Verdict::Changed);
    assert_eq!(rec(d, "job", b"a", 2, NOW), Verdict::Unchanged);
    assert!(!ack(d, "job").unwrap());
}

#[test]
fn empty_output_keeps_the_acked_state() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    rec(d, "job", b"a", 0, NOW);
    ack(d, "job").unwrap();
    assert_eq!(rec(d, "job", b" \n", 1, NOW), Verdict::Empty);
    assert_eq!(rec(d, "job", b"a", 2, NOW), Verdict::Unchanged);
}

#[test]
fn jobs_do_not_share_state() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    rec(d, "one", b"a", 0, NOW);
    ack(d, "one").unwrap();
    assert_eq!(rec(d, "two", b"a", 1, NOW), Verdict::Changed);
}

#[test]
fn xdg_state_home_wins_over_home() {
    assert_eq!(
        state_dir(Some("/x"), "/h"),
        PathBuf::from("/x/bot-precheck")
    );
    assert_eq!(
        state_dir(Some(""), "/h"),
        PathBuf::from("/h/.local/state/bot-precheck")
    );
    assert_eq!(
        state_dir(None, "/h"),
        PathBuf::from("/h/.local/state/bot-precheck")
    );
}
