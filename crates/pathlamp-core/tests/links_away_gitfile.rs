//! A `.git` that is a file says where the repository is. Git is not started
//! where that is another server, or behind a link that leads to one.
//!
//! The session reads paths as Windows does, on a Unix system, where
//! `\\srv\share` is a name in the directory of the file, so that git would
//! find the repository there.
#![cfg(unix)]

mod git_support;
#[path = "../../../test-support/links_away.rs"]
mod links_away;

use std::fs;
use std::sync::Arc;
use std::time::Duration;

use git_support::Repo;
use links_away::{SHARE, Watched, link_to_share};
use pathlamp_command::Error;
use pathlamp_core::Session;
use serde_json::{Value, json};

/// How long a test waits for a worker before it calls the job lost.
const WAIT: Duration = Duration::from_secs(20);

/// A repository with `src/a.txt` committed, and nothing at its `.git` yet:
/// the repository itself is at `real` in its top.
fn repository(name: &str, real: &str) -> Repo {
    let mut repo = Repo::new(name);
    repo.write("src/a.txt", b"one\ntwo\n");
    repo.commit("Add a");
    let real = repo.root().join(real);
    fs::create_dir_all(real.parent().unwrap()).unwrap();
    fs::rename(repo.root().join(".git"), real).unwrap();
    repo
}

/// `git.status` with `src/a.txt` open.
fn status(repo: &Repo) -> Result<Value, Error> {
    let mut session = Session::new();
    session.set_sight(Arc::new(Watched::default()).sight());
    let path = json!({"path": repo.path("src/a.txt")});
    session.dispatch("doc.open", path).unwrap();
    let handle = session.dispatch("git.status", json!({}))?;
    let job = handle["job"].as_str().unwrap().to_owned();
    session.wait_job(&job, Some(WAIT))
}

#[track_caller]
fn assert_not_started(repo: &Repo, why: &str) {
    let error = status(repo).expect_err(why);
    assert_eq!(error.kind(), "git.unavailable", "{error:?}");
    let data = serde_json::to_value(&error).unwrap()["data"].clone();
    assert_eq!(data["reason"], "not_a_repository", "{error:?}");
    assert!(error.message().contains(why), "{error:?}");
}

#[test]
fn git_is_not_started_where_a_git_file_names_another_server() {
    for end in ["\n", "", "\r\n"] {
        let repo = repository("names-server", SHARE);
        repo.write(".git", format!("gitdir: {SHARE}{end}").as_bytes());
        assert_not_started(&repo, "another server");
    }
}

#[test]
fn nor_where_it_names_a_path_through_a_link_that_leads_away() {
    let repo = repository("names-link", &format!("{SHARE}/git"));
    assert_eq!(
        link_to_share(&repo.root().join("l")),
        repo.root().join(SHARE)
    );
    for path in ["l/git".to_owned(), repo.path("l/git")] {
        repo.write(".git", format!("gitdir: {path}\n").as_bytes());
        assert_not_started(&repo, "another server");
    }
}

/// As a work tree and a submodule have it.
#[test]
fn guard_git_starts_where_a_git_file_names_a_directory_that_stays() {
    let repo = repository("names-near", "../real");
    for path in ["../real".to_owned(), repo.path("../real")] {
        repo.write(".git", format!("gitdir: {path}\n").as_bytes());
        let answer = status(&repo);
        assert!(answer.is_ok(), "{path}: {answer:?}");
    }
}

/// Git itself says what is wrong with it, as before.
#[test]
fn guard_a_git_file_that_names_nothing_is_no_repository() {
    let repo = repository("names-nothing", "../real");
    for text in ["", "no such thing\n", "gitdir: nowhere\n"] {
        repo.write(".git", text.as_bytes());
        let error = status(&repo).unwrap_err();
        assert!(!error.message().contains("server"), "{text}: {error:?}");
    }
}
