//! The board as one self-contained HTML page, opened from disk.

use std::fmt::Write;

use crate::board::{Board, Entry};
use crate::bucket::{short, Bucket};

const SECTIONS: [(Bucket, &str); 5] = [
    (Bucket::Ready, "Ready to merge"),
    (Bucket::NeedsReview, "Needs review"),
    (Bucket::NeedsImplementation, "Needs implementation"),
    (Bucket::Blocked, "Blocked"),
    (Bucket::Draft, "Drafts"),
];

const STYLE: &str = "
:root{--bg:#fafaf9;--fg:#1c1917;--muted:#78716c;--line:#e7e5e4;--ready:#15803d;--review:#b45309;--blocked:#b91c1c;--draft:#78716c}
@media (prefers-color-scheme:dark){:root{--bg:#1c1917;--fg:#f5f5f4;--muted:#a8a29e;--line:#44403c;--ready:#4ade80;--review:#fbbf24;--blocked:#f87171;--draft:#a8a29e}}
body{background:var(--bg);color:var(--fg);font:15px/1.5 system-ui,sans-serif;margin:0 auto;max-width:960px;padding:24px 16px}
h1{font-size:22px;margin:0 0 4px}.meta{color:var(--muted);margin:0 0 24px}
h2{font-size:17px;margin:28px 0 8px;display:flex;gap:8px;align-items:baseline}
h2 .n{color:var(--muted);font-weight:400}
.ready h2{color:var(--ready)}.needs-review h2,.needs-implementation h2{color:var(--review)}.blocked h2{color:var(--blocked)}.draft h2{color:var(--draft)}
.pr{border-top:1px solid var(--line);padding:10px 0}
.pr a{color:inherit;font-weight:600;text-decoration:none}.pr a:hover{text-decoration:underline}
.sub{color:var(--muted);font-size:13px}ul{margin:4px 0 0;padding-left:20px}code{font-size:13px}
";

pub fn render(board: &Board) -> String {
    let mut html = String::new();
    let _ = write!(
        html,
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <title>PR board</title><style>{STYLE}</style></head><body>\
         <h1>PR board: {}</h1><p class=\"meta\">Against <code>{}</code> at <code>{}</code>. \
         {} ready, {} need review, {} need implementation, {} blocked, {} drafts.</p>",
        esc(&board.repo),
        esc(&board.trunk),
        esc(short(&board.trunk_sha)),
        board.count(Bucket::Ready),
        board.count(Bucket::NeedsReview),
        board.count(Bucket::NeedsImplementation),
        board.count(Bucket::Blocked),
        board.count(Bucket::Draft),
    );
    for (bucket, title) in SECTIONS {
        let entries: Vec<&Entry> = board
            .entries
            .iter()
            .filter(|e| e.bucket == bucket)
            .collect();
        let class = match bucket {
            Bucket::Ready => "ready",
            Bucket::NeedsReview => "needs-review",
            Bucket::NeedsImplementation => "needs-implementation",
            Bucket::Blocked => "blocked",
            Bucket::Draft => "draft",
        };
        let _ = write!(
            html,
            "<section class=\"{class}\"><h2>{title} <span class=\"n\">{}</span></h2>",
            entries.len()
        );
        for e in entries {
            let _ = write!(
                html,
                "<div class=\"pr\"><a href=\"{}\">#{} {}</a>\
                 <div class=\"sub\">{} · {} lane · head <code>{}</code></div><ul>",
                esc(&e.url),
                e.number,
                esc(&e.title),
                esc(&e.author),
                e.lane.as_str(),
                esc(short(&e.head_sha)),
            );
            for reason in &e.reasons {
                let _ = write!(html, "<li>{}</li>", esc(reason));
            }
            html.push_str("</ul></div>");
        }
        html.push_str("</section>");
    }
    html.push_str("</body></html>\n");
    html
}

pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}
