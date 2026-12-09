use crate::patterns::{forms, searchable_lines, windows, Part, SearchSet, MIN_LINE_BYTES, WINDOW};

#[test]
fn lines_lose_their_carriage_returns_and_short_lines_are_dropped() {
    let lines = searchable_lines(b"abcd-efgh-ijkl-mnop\r\nshort\r\nqrst-uvwx-yzab-cdef\r\n");
    assert_eq!(
        lines,
        vec![
            b"abcd-efgh-ijkl-mnop".to_vec(),
            b"qrst-uvwx-yzab-cdef".to_vec()
        ]
    );
    assert!(searchable_lines(&[b'x'; MIN_LINE_BYTES - 1]).is_empty());
    assert_eq!(searchable_lines(&[b'x'; MIN_LINE_BYTES]).len(), 1);
}

#[test]
fn a_base64_line_has_one_form() {
    assert_eq!(forms(b"ghs_FAKEfakeFAKEfakeFAKE0123").len(), 1);
}

#[test]
fn a_password_with_a_backslash_and_quotes_has_its_escaped_forms() {
    let found = forms(br#"a\b "c" d-e-f-g-h"#);
    assert_eq!(
        found,
        vec![
            br#"a\b "c" d-e-f-g-h"#.to_vec(),
            br#"a\\b "c" d-e-f-g-h"#.to_vec(),
            br#"a\\b \"c\" d-e-f-g-h"#.to_vec(),
        ]
    );
}

#[test]
fn json_escapes_control_bytes_as_serde_json_does() {
    let found = forms(b"tab\there\x01bell-and-more-text");
    assert!(found.contains(&b"tab\\there\\u0001bell-and-more-text".to_vec()));
}

#[test]
fn a_long_line_is_searched_by_its_first_and_last_window() {
    let line: Vec<u8> = (0..100u8).map(|i| b'A' + i % 26).collect();
    let parts = windows(&line);
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0], (Part::Head, &line[..WINDOW]));
    assert_eq!(parts[1], (Part::Tail, &line[100 - WINDOW..]));
    assert_eq!(
        windows(&line[..WINDOW]),
        vec![(Part::Whole, &line[..WINDOW])]
    );
}

#[test]
fn notes_name_each_secret_and_never_its_value() {
    let (set, notes) = SearchSet::new(vec![
        ("EMPTY".to_string(), Vec::new()),
        ("SHORT".to_string(), b"short-pw".to_vec()),
        (
            "TWO".to_string(),
            b"first-line-of-secret\nsecond-line-of-secret\nQUJD".to_vec(),
        ),
    ]);
    assert_eq!(
        notes,
        vec![
            "EMPTY: empty, not searched",
            "SHORT: no line of 16 or more characters, not searched",
            "TWO: searching for 2 line(s)",
        ]
    );
    assert_eq!(set.secrets.len(), 1);
    assert_eq!(set.secrets[0].lines, 2);
}

#[test]
fn two_secrets_with_the_same_line_share_one_pattern() {
    let (set, _) = SearchSet::new(vec![
        ("A".to_string(), b"the-same-password-1".to_vec()),
        ("B".to_string(), b"the-same-password-1".to_vec()),
    ]);
    assert_eq!(set.patterns.len(), 1);
    let secrets: Vec<usize> = set.tags[0].iter().map(|t| t.secret).collect();
    assert_eq!(secrets, vec![0, 1]);
}
