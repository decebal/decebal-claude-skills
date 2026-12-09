use super::*;

#[test]
fn a_date_round_trips_through_days() {
    for date in [
        "1970-01-01",
        "2000-02-29",
        "2026-09-30",
        "2026-10-01",
        "2100-03-01",
    ] {
        assert_eq!(format_date(parse_date(date).unwrap()), date);
    }
}

#[test]
fn the_epoch_is_day_zero() {
    assert_eq!(parse_date("1970-01-01"), Some(0));
    assert_eq!(parse_date("2026-09-30"), Some(20_726));
}

#[test]
fn a_timestamp_reads_to_the_second() {
    let start = parse_timestamp("2026-09-30T12:13:37Z").unwrap();
    let end = parse_timestamp("2026-09-30T12:15:36.190Z").unwrap();
    assert_eq!(end - start, 119);
}

#[test]
fn malformed_input_is_refused() {
    assert_eq!(parse_date("2026-13-01"), None);
    assert_eq!(parse_date("2026-09"), None);
    assert_eq!(parse_timestamp("2026-09-30 12:13:37"), None);
}
