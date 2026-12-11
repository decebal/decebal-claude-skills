use crate::board::{entry, Board};
use crate::bucket::Mergeable;
use crate::render::{esc, render};
use crate::test_support::pr;

#[test]
fn the_page_escapes_titles_and_reports_counts_per_bucket() {
    let mut hostile = pr(2);
    hostile.title = "<script>alert('x')</script>".to_owned();
    let board = Board {
        repo: "o/r".to_owned(),
        trunk: "main".to_owned(),
        trunk_sha: "cfd291b166a06d945d2cbc1ec25e69fa0950a8d3".to_owned(),
        entries: vec![
            entry(&hostile, "main", Mergeable::Clean),
            entry(&pr(1), "main", Mergeable::Conflict { files: vec![] }),
        ],
    };
    let html = render(&board);
    assert!(!html.contains("<script>"));
    assert!(html.contains("&lt;script&gt;alert(&#39;x&#39;)&lt;/script&gt;"));
    assert!(html.contains("0 ready, 1 need review, 0 need implementation, 1 blocked, 0 drafts"));
    assert!(html.contains("<code>cfd291b16</code>"));
    assert!(html.contains("conflicts with main"));
}

#[test]
fn esc_covers_the_five_html_metacharacters() {
    assert_eq!(
        esc(r#"<a href="x">&'</a>"#),
        "&lt;a href=&quot;x&quot;&gt;&amp;&#39;&lt;/a&gt;"
    );
}
