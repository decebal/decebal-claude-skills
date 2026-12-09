use std::fs;
use std::path::Path;
use std::process::Command;

pub struct Repo {
    pub clean: String,
    pub conflict: String,
    pub main: String,
}

pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// `main` and two branches off its first commit: `clean` adds a file, `conflict`
/// edits the line `main` also edits. `origin/main` points at `main`.
pub fn repo(dir: &Path) -> Repo {
    git(dir, &["init", "--quiet", "-b", "main"]);
    fs::write(dir.join("a.txt"), "one\n").unwrap();
    git(dir, &["add", "a.txt"]);
    git(dir, &["commit", "--quiet", "-m", "base"]);

    git(dir, &["switch", "--quiet", "-c", "clean"]);
    fs::write(dir.join("b.txt"), "new\n").unwrap();
    git(dir, &["add", "b.txt"]);
    git(dir, &["commit", "--quiet", "-m", "clean"]);
    let clean = git(dir, &["rev-parse", "HEAD"]);

    git(dir, &["switch", "--quiet", "main"]);
    git(dir, &["switch", "--quiet", "-c", "conflict"]);
    fs::write(dir.join("a.txt"), "theirs\n").unwrap();
    git(dir, &["commit", "--quiet", "-am", "conflict"]);
    let conflict = git(dir, &["rev-parse", "HEAD"]);

    git(dir, &["switch", "--quiet", "main"]);
    fs::write(dir.join("a.txt"), "ours\n").unwrap();
    git(dir, &["commit", "--quiet", "-am", "main moves"]);
    let main = git(dir, &["rev-parse", "HEAD"]);
    git(dir, &["update-ref", "refs/remotes/origin/main", &main]);

    Repo {
        clean,
        conflict,
        main,
    }
}
