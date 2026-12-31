//! Git is not started in a project whose `.git` leads to another server,
//! and is given no file of the project that does: git would look there.
//!
//! The session reads paths as Windows does, on a Unix system, where such a
//! link leads to what is beside it, so that following it would show.
#![cfg(unix)]

mod git_support;
#[path = "../../../test-support/links_away.rs"]
mod links_away;

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use git_support::Repo;
use links_away::{Watched, link_to, link_to_share};
use pathlamp_command::Error;
use pathlamp_core::Session;
use serde_json::{Value, json};

/// How long a test waits for a worker before it calls the job lost.
const WAIT: Duration = Duration::from_secs(20);

/// The commands that start git, all about the current document.
const COMMANDS: [&str; 4] = ["git.status", "git.diff", "git.blame", "git.show"];

/// A repository with `src/a.txt` committed.
fn repository(name: &str) -> Repo {
    let mut repo = Repo::new(name);
    repo.write("src/a.txt", b"one\ntwo\n");
    repo.commit("Add a");
    repo
}

/// A session with `src/a.txt` of `repo` open, which looks as `watched`
/// does.
fn session(repo: &Repo, watched: Watched) -> Session {
    let mut session = Session::new();
    session.set_sight(Arc::new(watched).sight());
    let path = json!({"path": repo.path("src/a.txt")});
    session.dispatch("doc.open", path).unwrap();
    session
}

/// `method` about the current document, its job waited for.
fn git(session: &mut Session, method: &str) -> Result<Value, Error> {
    let params = match method {
        "git.show" => json!({"id": "HEAD"}),
        _ => json!({}),
    };
    let handle = session.dispatch(method, params)?;
    let job = handle["job"].as_str().unwrap().to_owned();
    session.wait_job(&job, Some(WAIT))
}

/// Each command says that there is no repository, and `why`.
#[track_caller]
fn assert_none_starts(repo: &Repo, watched: impl Fn() -> Watched, why: &str) {
    for method in COMMANDS {
        let mut session = session(repo, watched());
        let error = git(&mut session, method).expect_err(method);
        assert_eq!(error.kind(), "git.unavailable", "{method}: {error:?}");
        let data = serde_json::to_value(&error).unwrap()["data"].clone();
        assert_eq!(data["reason"], "not_a_repository", "{method}: {error:?}");
        assert!(error.message().contains(why), "{method}: {error:?}");
    }
}

fn move_away(git: &Path) {
    let before = git.with_file_name("before");
    fs::rename(git, &before).unwrap();
    fs::rename(&before, link_to_share(git)).unwrap();
}

#[test]
fn git_is_not_started_where_the_git_directory_leads_away() {
    let repo = repository("away");
    move_away(&repo.root().join(".git"));
    assert_none_starts(&repo, Watched::default, "another server");
}

/// Nor for the repository around it: git itself goes up from the directory
/// of the file, and meets the nearer `.git` first.
#[test]
fn nor_for_a_repository_around_that_one() {
    let mut repo = repository("around");
    repo.write("src/more.txt", b"more\n");
    repo.commit("Add more");
    let inner = repo.root().join("src/.git");
    fs::create_dir(link_to_share(&inner)).unwrap();
    assert_none_starts(&repo, Watched::default, "another server");
}

#[test]
fn nor_where_nobody_can_tell_where_the_git_directory_leads() {
    let repo = repository("untold");
    let git = repo.root().join(".git");
    fs::rename(&git, repo.base().join("real")).unwrap();
    link_to(&git, "../real");
    let watched = || Watched::default().with_unreadable(&git);
    assert_none_starts(&repo, watched, "cannot tell where it leads");
}

/// The two files whose commits `git.blame` passes over: the one at the top
/// of the project, and the one that a setting of the repository names. What
/// is in them here makes git fail, if it is read.
#[test]
fn a_list_of_commits_that_leads_away_is_not_given_to_git() {
    for (file, setting) in [(".git-blame-ignore-revs", None), ("revs", Some("revs"))] {
        let repo = repository("revs");
        if let Some(name) = setting {
            repo.git(&["config", "blame.ignoreRevsFile", name]);
        }
        let link = repo.root().join(file);
        fs::write(link_to_share(&link), "no commit\n").unwrap();
        let mut session = session(&repo, Watched::default());
        let answer = git(&mut session, "git.blame");
        assert!(answer.is_ok(), "{file}: {answer:?}");
    }
}

#[test]
fn guard_git_starts_where_the_git_directory_is_a_link_that_stays() {
    let repo = repository("near");
    let git_dir = repo.root().join(".git");
    fs::rename(&git_dir, repo.base().join("real")).unwrap();
    link_to(&git_dir, "../real");
    for method in COMMANDS {
        let mut session = session(&repo, Watched::default());
        let answer = git(&mut session, method);
        assert!(answer.is_ok(), "{method}: {answer:?}");
    }
}

#[test]
fn guard_a_list_of_commits_that_is_a_link_that_stays_is_given_to_git() {
    let repo = repository("revs-near");
    let list = repo.base().join("list");
    fs::write(&list, "no commit\n").unwrap();
    link_to(&repo.root().join(".git-blame-ignore-revs"), list);
    let mut session = session(&repo, Watched::default());
    let error = git(&mut session, "git.blame").unwrap_err();
    assert_eq!(error.kind(), "git.failed", "{error:?}");
}
