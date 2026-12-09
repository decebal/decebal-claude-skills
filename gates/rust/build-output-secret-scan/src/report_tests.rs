use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::report::{self, CLEAN, FAILED};

const CERT_L1: &str =
    "MIIKZAIBAzCCCiAGCSqGSIb3DQEHAaCCChEEggoNMIIKCTCCBL8GCSqGSIb3DQEHBqCCBLAwggSsAgEA";
const CERT_L2: &str =
    "MIIEpQYJKoZIhvcNAQcBMBwGCiqGSIb3DQEMAQYwDgQIq3v0Zk9x2a0CAggAgIIEeFakeFakeFake00";
const CERT_L3: &str = "QUJD";
/// Shaped like a Tauri signing key: the base64 of an rsign secret key file.
const KEY_A: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHJzaWduIGVuY3J5cHRlZCBzZWNyZXQga2V5ClJXUlRZMEl5NmJxZytDTDlwZUEvRGNUdWZxT3JsNkRLZzZObWtvNVlWbGdiTHFsaVNTVFk3bHpPYWpqWWcvSUNSTTZMZmN1ZW9lSDJmOEk1SkxHNTFHMThIak94djdobiswM0lBODh4RkFZby8wakszckNLZWxoZm1aMXZpVFdRbFRwTndhRVFwMkNFTzliSjdzek5jQUYxcUNvZEJmdXRHeHlzV2JtMVFYdFBNUW5wNjJqbDlTaGt0TFVYVGhaN0pDakR6N3JhWngvbUd1TzQ=";
/// A different key of the same kind: its first 64 characters equal KEY_A's.
const KEY_B: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHJzaWduIGVuY3J5cHRlZCBzZWNyZXQga2V5ClJXUlRZMEl5RGxhOHRGYUdPZGsyWHpXT1Y5bCtNZE5ObkF6dEI3QUxuUjkvUE1WcldKTUVWRmZ1aGFUc21rM1g5UkZ3NXJkYVlNRHp2MW5CaVNpUzFqSVVXMG9jYXJWQ3A1ZmNRRnZlREhIMHVVaHhGSnlsZ1VxUURBVVVrVVE3WUtsWTZxd2w0MGcrbjNyY3IxRlk4bTVLSm1NTXlua1V0UDV2YkFVRGhOTkp1ZWJkNVhpWUlKbldCWE1xTHRBeVJhSEt6YmdYemdEQVBybHE=";
const TOKEN: &str = "ghs_FAKEfakeFAKEfakeFAKEfakeFAKEfake0123";
const PW_L1: &str = "abcd-efgh-ijkl-mnop";
const PW_L2: &str = "qrst-uvwx-yzab-cdef";
const NAMES: &str = "APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD APPLE_PASSWORD TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD GITHUB_TOKEN";

fn release_env() -> HashMap<&'static str, String> {
    HashMap::from([
        (
            "APPLE_CERTIFICATE",
            format!("{CERT_L1}\n{CERT_L2}\n{CERT_L3}"),
        ),
        ("APPLE_CERTIFICATE_PASSWORD", "short-pw".to_string()),
        ("APPLE_PASSWORD", format!("{PW_L1}\r\n{PW_L2}\r\n")),
        ("TAURI_SIGNING_PRIVATE_KEY", KEY_A.to_string()),
        ("TAURI_SIGNING_PRIVATE_KEY_PASSWORD", String::new()),
        ("GITHUB_TOKEN", TOKEN.to_string()),
    ])
}

/// A target/ shaped like cargo's, holding nothing secret. It has four files.
struct Tree {
    dir: tempfile::TempDir,
}

impl Tree {
    fn new() -> Tree {
        let tree = Tree {
            dir: tempfile::tempdir().expect("temp dir"),
        };
        tree.write(
            "target/release/build/foo-1/output",
            b"cargo:rustc-env=SOMETHING=plain\n",
        );
        tree.write(
            "target/release/.fingerprint/foo-1/run.json",
            br#"{"rustc":1,"local":[{"RerunIfEnvChanged":{"var":"X","val":"harmless"}}]}"#,
        );
        let noise: Vec<u8> = (0..65_536u32)
            .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
            .collect();
        tree.write("target/release/deps/libfoo.rlib", &noise);
        tree.write(
            "target/release/deps/notes.txt",
            format!("short-pw {CERT_L3}\n").as_bytes(),
        );
        tree
    }

    fn path(&self, rel: &str) -> PathBuf {
        rel.split('/')
            .fold(self.dir.path().to_path_buf(), |p, part| p.join(part))
    }

    fn write(&self, rel: &str, bytes: &[u8]) {
        let path = self.path(rel);
        fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        fs::write(path, bytes).expect("write");
    }

    fn dirs(&self) -> Vec<PathBuf> {
        vec![self.path("target"), self.path("apps/desktop/target")]
    }

    fn scan(&self, env: &HashMap<&'static str, String>) -> (u8, String) {
        self.scan_chunked(env, 1 << 20)
    }

    fn scan_chunked(&self, env: &HashMap<&'static str, String>, chunk: usize) -> (u8, String) {
        run_scan(env, &self.dirs(), chunk)
    }

    /// The line the scanner prints for a finding.
    fn finding(&self, rel: &str, what: &str) -> String {
        format!(
            "::error title=Secret in build output::{} contains {what}",
            self.path(rel).display()
        )
    }
}

fn run_scan(env: &HashMap<&'static str, String>, dirs: &[PathBuf], chunk: usize) -> (u8, String) {
    let mut out = Vec::new();
    let lookup = |name: &str| env.get(name).map(|v| v.as_bytes().to_vec());
    let code = report::run(NAMES, lookup, dirs, chunk, &mut out).expect("report written");
    let out = String::from_utf8(out).expect("utf-8 log");
    assert_no_value(&out);
    (code, out)
}

/// No secret line, and not even the first 16 characters of one, is in the log.
fn assert_no_value(out: &str) {
    for value in [
        CERT_L1, CERT_L2, KEY_A, KEY_B, TOKEN, PW_L1, PW_L2, "short-pw", "Sup3r",
    ] {
        let head = &value[..value.len().min(16)];
        assert!(
            !out.contains(head),
            "the log contains part of a secret value"
        );
    }
}

fn listing(root: &Path) -> Vec<PathBuf> {
    let mut all = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).expect("read_dir") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                stack.push(path.clone());
            }
            all.push(path);
        }
    }
    all.sort();
    all
}

#[test]
fn a_clean_tree_passes_and_says_what_it_searched() {
    let tree = Tree::new();
    let before = listing(tree.dir.path());
    let (code, out) = tree.scan(&release_env());
    assert_eq!(code, CLEAN, "{out}");
    for line in [
        "APPLE_CERTIFICATE: searching for 2 line(s)".to_string(),
        "APPLE_CERTIFICATE_PASSWORD: no line of 16 or more characters, not searched".to_string(),
        "APPLE_PASSWORD: searching for 2 line(s)".to_string(),
        "TAURI_SIGNING_PRIVATE_KEY: searching for 1 line(s)".to_string(),
        "TAURI_SIGNING_PRIVATE_KEY_PASSWORD: empty, not searched".to_string(),
        "GITHUB_TOKEN: searching for 1 line(s)".to_string(),
        format!(
            "{}: does not exist, not scanned",
            tree.path("apps/desktop/target").display()
        ),
        format!(
            "No secret value found in 4 file(s) under: {}",
            tree.path("target").display()
        ),
    ] {
        assert!(
            out.lines().any(|l| l == line),
            "missing {line:?} in:\n{out}"
        );
    }
    assert_eq!(
        listing(tree.dir.path()),
        before,
        "the scan wrote into the tree"
    );
}

#[test]
fn planted_secrets_fail_the_job_and_name_the_file_and_the_secret() {
    let tree = Tree::new();
    tree.write(
        "target/release/.fingerprint/foo-1/leak.json",
        format!(
            r#"{{"local":[{{"RerunIfEnvChanged":{{"var":"GITHUB_TOKEN","val":"{TOKEN}"}}}}]}}"#
        )
        .as_bytes(),
    );
    let mut blob = vec![0x9fu8; 4096];
    blob.extend_from_slice(format!("\r\n{CERT_L2}\r\n").as_bytes());
    blob.extend_from_slice(&[0x5au8; 4096]);
    tree.write("target/release/build/foo-1/out/blob.bin", &blob);
    tree.write(
        "target/release/build/foo-1/out/env.txt",
        format!("pw={PW_L2}\n").as_bytes(),
    );

    let (code, out) = tree.scan(&release_env());
    assert_eq!(code, FAILED, "{out}");
    for line in [
        tree.finding(
            "target/release/.fingerprint/foo-1/leak.json",
            "the value of GITHUB_TOKEN",
        ),
        tree.finding(
            "target/release/build/foo-1/out/blob.bin",
            "1 of 2 lines of APPLE_CERTIFICATE",
        ),
        tree.finding(
            "target/release/build/foo-1/out/env.txt",
            "1 of 2 lines of APPLE_PASSWORD",
        ),
    ] {
        assert!(
            out.lines().any(|l| l == line),
            "missing {line:?} in:\n{out}"
        );
    }
    assert!(
        out.contains("::error title=Secret in build output::3 of 7 file(s) contain a secret."),
        "{out}"
    );
}

#[test]
fn every_line_of_a_multi_line_secret_is_its_value() {
    let tree = Tree::new();
    tree.write(
        "target/release/deps/cert.txt",
        format!("{CERT_L1}\n{CERT_L2}\n").as_bytes(),
    );
    let (code, out) = tree.scan(&release_env());
    assert_eq!(code, FAILED, "{out}");
    let line = tree.finding(
        "target/release/deps/cert.txt",
        "the value of APPLE_CERTIFICATE",
    );
    assert!(
        out.lines().any(|l| l == line),
        "missing {line:?} in:\n{out}"
    );
}

#[test]
fn a_secret_is_found_wherever_it_falls_against_the_read_boundary() {
    let chunk = 7;
    for offset in 0..3 * chunk + 2 {
        let tree = Tree::new();
        let mut bytes = vec![0u8; offset];
        bytes.extend_from_slice(KEY_A.as_bytes());
        bytes.extend_from_slice(&[0u8; 11]);
        tree.write("target/release/deps/big.rlib", &bytes);
        let (code, out) = tree.scan_chunked(&release_env(), chunk);
        assert_eq!(code, FAILED, "offset {offset}:\n{out}");
        let line = tree.finding(
            "target/release/deps/big.rlib",
            "the value of TAURI_SIGNING_PRIVATE_KEY",
        );
        assert!(
            out.lines().any(|l| l == line),
            "offset {offset}: missing {line:?} in:\n{out}"
        );
    }
}

#[test]
fn a_one_line_secret_rewrapped_at_64_columns_is_still_found() {
    let tree = Tree::new();
    let wrapped: Vec<&str> = KEY_A
        .as_bytes()
        .chunks(64)
        .map(|c| std::str::from_utf8(c).expect("ascii"))
        .collect();
    tree.write(
        "target/release/deps/wrapped.pem",
        format!("{}\n", wrapped.join("\n")).as_bytes(),
    );
    let (code, out) = tree.scan(&release_env());
    assert_eq!(code, FAILED, "{out}");
    let line = tree.finding(
        "target/release/deps/wrapped.pem",
        "the first 64 characters of a line of TAURI_SIGNING_PRIVATE_KEY, which other values of the same kind can share",
    );
    assert!(
        out.lines().any(|l| l == line),
        "missing {line:?} in:\n{out}"
    );
}

#[test]
fn another_key_of_the_same_kind_is_not_reported_as_this_value() {
    let tree = Tree::new();
    tree.write("target/release/deps/other.key", KEY_B.as_bytes());
    let (code, out) = tree.scan(&release_env());
    assert_eq!(code, FAILED, "{out}");
    assert!(
        !out.contains("the value of TAURI_SIGNING_PRIVATE_KEY"),
        "{out}"
    );
    let line = tree.finding(
        "target/release/deps/other.key",
        "the first 64 characters of a line of TAURI_SIGNING_PRIVATE_KEY, which other values of the same kind can share",
    );
    assert!(
        out.lines().any(|l| l == line),
        "missing {line:?} in:\n{out}"
    );
}

#[test]
fn two_secrets_in_one_file_are_both_named() {
    let tree = Tree::new();
    tree.write(
        "target/release/deps/both.txt",
        format!("{TOKEN} {CERT_L1}\n").as_bytes(),
    );
    let (code, out) = tree.scan(&release_env());
    assert_eq!(code, FAILED, "{out}");
    for line in [
        tree.finding(
            "target/release/deps/both.txt",
            "1 of 2 lines of APPLE_CERTIFICATE",
        ),
        tree.finding("target/release/deps/both.txt", "the value of GITHUB_TOKEN"),
    ] {
        assert!(
            out.lines().any(|l| l == line),
            "missing {line:?} in:\n{out}"
        );
    }
    assert!(out.contains("1 of 5 file(s) contain a secret."), "{out}");
}

#[test]
fn a_leak_under_the_rust_cache_path_alone_is_found() {
    let tree = Tree::new();
    tree.write(
        "apps/desktop/target/k.txt",
        format!("key={KEY_A}\n").as_bytes(),
    );
    let (code, out) = tree.scan(&release_env());
    assert_eq!(code, FAILED, "{out}");
    let line = tree.finding(
        "apps/desktop/target/k.txt",
        "the value of TAURI_SIGNING_PRIVATE_KEY",
    );
    assert!(
        out.lines().any(|l| l == line),
        "missing {line:?} in:\n{out}"
    );
}

#[test]
fn escaped_copies_of_a_password_are_found() {
    let password = r#"Sup3r\secret "passw0rd""#;
    let mut env = release_env();
    env.insert("APPLE_PASSWORD", password.to_string());
    let tree = Tree::new();
    // cargo's fingerprint JSON escapes the backslash and both quotes.
    tree.write(
        "target/release/.fingerprint/foo-1/run-env.json",
        br#"{"local":[{"RerunIfEnvChanged":{"var":"APPLE_PASSWORD","val":"Sup3r\\secret \"passw0rd\""}}]}"#,
    );
    // rustc's dep-info doubles the backslash and leaves the quotes.
    tree.write(
        "target/release/deps/foo-1.d",
        br#"# env-dep:APPLE_PASSWORD=Sup3r\\secret "passw0rd""#,
    );
    let (code, out) = tree.scan(&env);
    assert_eq!(code, FAILED, "{out}");
    for line in [
        tree.finding(
            "target/release/.fingerprint/foo-1/run-env.json",
            "the value of APPLE_PASSWORD",
        ),
        tree.finding("target/release/deps/foo-1.d", "the value of APPLE_PASSWORD"),
    ] {
        assert!(
            out.lines().any(|l| l == line),
            "missing {line:?} in:\n{out}"
        );
    }
}

#[test]
fn a_multi_line_secret_in_an_env_dep_line_is_its_value() {
    let tree = Tree::new();
    tree.write(
        "target/release/deps/bar-2.d",
        format!("# env-dep:APPLE_CERTIFICATE={CERT_L1}\\n{CERT_L2}\\n{CERT_L3}\n").as_bytes(),
    );
    let (code, out) = tree.scan(&release_env());
    assert_eq!(code, FAILED, "{out}");
    let line = tree.finding(
        "target/release/deps/bar-2.d",
        "the value of APPLE_CERTIFICATE",
    );
    assert!(
        out.lines().any(|l| l == line),
        "missing {line:?} in:\n{out}"
    );
}

#[test]
fn nothing_to_search_passes() {
    let tree = Tree::new();
    tree.write("target/release/deps/leak.txt", TOKEN.as_bytes());
    let env = HashMap::from([("APPLE_CERTIFICATE_PASSWORD", "short-pw".to_string())]);
    let (code, out) = tree.scan(&env);
    assert_eq!(code, CLEAN, "{out}");
    assert!(
        out.contains("No secret has a searchable value, so there is nothing to look for."),
        "{out}"
    );
}

#[test]
fn no_existing_directory_passes() {
    let tree = Tree::new();
    let (code, out) = run_scan(&release_env(), &[tree.path("nope")], 1 << 20);
    assert_eq!(code, CLEAN, "{out}");
    assert!(
        out.contains("None of the directories exist, so there is nothing to scan."),
        "{out}"
    );
}

#[cfg(unix)]
#[test]
fn a_fifo_is_not_opened_and_a_symlink_is_not_followed() {
    use std::os::unix::fs::symlink;
    use std::sync::mpsc;
    use std::time::Duration;

    let tree = Tree::new();
    let fifo = tree.path("target/release/build/foo-1/out/pipe");
    fs::create_dir_all(fifo.parent().expect("parent")).expect("mkdir");
    let made = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("mkfifo runs");
    assert!(made.success(), "mkfifo failed");
    let outside = tempfile::tempdir().expect("temp dir");
    let secret = outside.path().join("secret.txt");
    fs::write(&secret, TOKEN).expect("write");
    symlink(&secret, tree.path("target/release/deps/link.txt")).expect("symlink");

    let dirs = tree.dirs();
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let result = run_scan(&release_env(), &dirs, 1 << 20);
        let _ = send.send(result);
    });
    // Opening the FIFO would block forever; the bound turns that into a failure.
    let (code, out) = receive
        .recv_timeout(Duration::from_secs(30))
        .expect("the scan did not finish: it blocked opening the FIFO, or panicked");
    assert_eq!(code, CLEAN, "the symlink was followed:\n{out}");
    assert!(out.contains("No secret value found in 4 file(s)"), "{out}");
}

#[cfg(unix)]
#[test]
fn an_unreadable_file_fails_the_scan_closed() {
    use std::os::unix::fs::PermissionsExt;

    let tree = Tree::new();
    let locked = tree.path("target/release/deps/locked.txt");
    fs::write(&locked, b"x\n").expect("write");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).expect("chmod");
    if fs::File::open(&locked).is_ok() {
        eprintln!("skipped: this user can read a mode-000 file");
        return;
    }
    let (code, out) = tree.scan(&release_env());
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o600)).expect("chmod back");
    assert_eq!(code, FAILED, "{out}");
    assert!(
        out.contains(&format!("Could not read: {}: ", locked.display())),
        "{out}"
    );
    assert!(
        out.contains("::error title=Secret scan incomplete::1 path(s) could not be read"),
        "{out}"
    );
}
