use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use web_bundle_budget::{measure, Limits};

fn fixture_dir() -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock after epoch")
        .as_nanos();
    std::env::temp_dir().join(format!("web-bundle-budget-{}-{stamp}", std::process::id()))
}

#[test]
fn measures_nested_assets_and_reports_each_exceeded_budget() {
    let root = fixture_dir();
    let nested = root.join("assets/nested");
    fs::create_dir_all(&nested).expect("create fixture directories");
    fs::write(root.join("assets/app.js"), vec![0_u8; 2_048]).expect("write JavaScript fixture");
    fs::write(nested.join("lazy.js"), vec![0_u8; 4_096]).expect("write lazy fixture");
    fs::write(root.join("assets/app.css"), vec![0_u8; 1_024]).expect("write CSS fixture");
    fs::write(root.join("assets/logo.png"), vec![0_u8; 8_192]).expect("write ignored fixture");

    let measured = measure(&root).expect("measure fixture");
    assert_eq!(measured.javascript_bytes, 6_144);
    assert_eq!(measured.css_bytes, 1_024);
    assert_eq!(measured.largest_javascript_bytes, 4_096);
    assert_eq!(
        measured
            .overages(Limits {
                javascript_bytes: 6_143,
                css_bytes: 1_023,
                largest_javascript_bytes: 4_095,
            })
            .len(),
        3
    );

    fs::remove_dir_all(root).expect("remove fixture directory");
}
