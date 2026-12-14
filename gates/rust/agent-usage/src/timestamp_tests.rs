use super::*;

#[test]
fn utc_with_fraction_parses_to_epoch_seconds() {
    assert_eq!(parse_rfc3339("1970-01-02T00:00:01.500Z"), Some(86_401));
}

#[test]
fn an_offset_is_subtracted_to_reach_utc() {
    assert_eq!(
        parse_rfc3339("2026-12-15T10:00:00+01:00"),
        parse_rfc3339("2026-12-15T09:00:00Z")
    );
}

#[test]
fn malformed_input_is_rejected() {
    assert_eq!(parse_rfc3339("2026-13-01T00:00:00Z"), None);
    assert_eq!(parse_rfc3339("not a time"), None);
    assert_eq!(parse_date("2026-12"), None);
}
