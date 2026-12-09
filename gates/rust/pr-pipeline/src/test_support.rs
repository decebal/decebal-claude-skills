use crate::model::{Actor, ChangedFile, Commit, CommitAuthor, Pr, Review};

pub const HEAD: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
pub const OLD: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

pub fn pr(number: u64) -> Pr {
    Pr {
        number,
        title: format!("PR {number}"),
        url: format!("https://github.com/o/r/pull/{number}"),
        author: Actor {
            login: "first-author".to_owned(),
        },
        base_ref_name: "main".to_owned(),
        head_ref_oid: HEAD.to_owned(),
        changed_files: 1,
        files: vec![file("src/lib.rs")],
        commits: vec![commit(&["first-author"])],
        ..Pr::default()
    }
}

pub fn file(path: &str) -> ChangedFile {
    ChangedFile {
        path: path.to_owned(),
    }
}

pub fn commit(logins: &[&str]) -> Commit {
    Commit {
        authors: logins
            .iter()
            .map(|l| CommitAuthor {
                login: (*l).to_owned(),
                ..CommitAuthor::default()
            })
            .collect(),
        ..Commit::default()
    }
}

pub fn review(body: &str, submitted_at: &str) -> Review {
    Review {
        body: body.to_owned(),
        submitted_at: submitted_at.to_owned(),
        ..Review::default()
    }
}
