//! An open file that is replaced by a link to another server is not read
//! through the link for its diff, its blame or its change marks either: each
//! says what `doc.reload` says of it. A path that the reader gives is
//! followed.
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

const TRACKED: &str = "src/a.txt";
const UNTRACKED: &str = "src/new.txt";

/// A repository with [`TRACKED`] committed, and [`UNTRACKED`] beside it.
fn repository(name: &str) -> Repo {
    let mut repo = Repo::new(name);
    repo.write(TRACKED, b"before\n");
    repo.commit("Add a");
    repo.write(UNTRACKED, b"before\n");
    repo
}

/// A session with `file` of `repo` open.
fn session(repo: &Repo, file: &str) -> Session {
    let mut session = Session::new();
    session.set_sight(Arc::new(Watched::default()).sight());
    call(&mut session, "doc.open", json!({"path": repo.path(file)})).unwrap();
    session
}

/// The answer to `method`, its job waited for when it has one.
fn call(session: &mut Session, method: &str, params: Value) -> Result<Value, Error> {
    let answer = session.dispatch(method, params)?;
    match answer["job"].as_str().map(str::to_owned) {
        Some(job) => session.wait_job(&job, Some(WAIT)),
        None => Ok(answer),
    }
}

/// The text of the current document.
fn text(session: &mut Session) -> String {
    let text = call(session, "doc.text", json!({})).unwrap();
    text["text"].as_str().unwrap().to_owned()
}

/// Has `link` lead away, with what was there, and another text in `file`.
fn replace(link: &Path, file: &Path) {
    let before = link.with_file_name("before");
    fs::rename(link, &before).unwrap();
    fs::rename(&before, link_to_share(link)).unwrap();
    fs::write(file, "behind the link\n").unwrap();
}

#[track_caller]
fn assert_gone(answer: Result<Value, Error>, what: &str) {
    let error = answer.expect_err(what);
    assert_eq!(error.kind(), "doc.not_found", "{what}: {error:?}");
    let message = error.message();
    assert!(message.contains("another server"), "{what}: {message}");
}

/// `method` about the open `file`, which has been replaced itself, or with the
/// directory that it is in.
#[track_caller]
fn assert_not_read(method: &str, file: &str) {
    for link in [file, "src"] {
        let repo = repository("open");
        let mut session = session(&repo, file);
        replace(&repo.root().join(link), &repo.root().join(file));
        let reload = call(&mut session, "doc.reload", json!({}));
        assert_gone(reload, "doc.reload");
        let answer = call(&mut session, method, json!({}));
        assert_gone(answer, &format!("{method} of {file}, {link} replaced"));
    }
}

#[test]
fn a_blame_of_a_tracked_file_that_leads_away_by_now_is_none() {
    assert_not_read("git.blame", TRACKED);
}

#[test]
fn a_diff_of_a_tracked_file_that_leads_away_by_now_is_none() {
    assert_not_read("git.diff", TRACKED);
}

#[test]
fn a_diff_of_an_untracked_file_that_leads_away_by_now_is_none() {
    assert_not_read("git.diff", UNTRACKED);
}

/// A diff that is open is made again of the file it is of.
#[test]
fn nor_is_an_open_diff_made_again_through_the_link() {
    let repo = repository("again");
    let mut session = session(&repo, UNTRACKED);
    call(&mut session, "git.diff", json!({})).unwrap();
    let file = repo.root().join(UNTRACKED);
    replace(&file, &file);
    let answer = call(&mut session, "git.diff", json!({}));
    assert_gone(answer, "git.diff of a diff");
}

/// The files whose marks jobs there have been, which are all waited for.
#[track_caller]
fn marked(session: &mut Session) -> Vec<String> {
    let listed = call(session, "job.list", json!({})).unwrap();
    let jobs = listed["jobs"].as_array().unwrap().iter();
    let marks = jobs.filter(|job| job["command"] == "git.marks");
    let marks = marks.map(|job| session.wait_job(job["job"].as_str().unwrap(), Some(WAIT)));
    let path = |answer: Result<Value, Error>| match answer {
        Ok(marks) => marks["path"].as_str().unwrap().to_owned(),
        Err(error) => error.message().to_owned(),
    };
    marks.map(path).collect()
}

/// The reader's `git.status`, in a file beside, lets the marks be asked for.
/// Its project is not looked for either, which would go through the link.
#[test]
fn the_marks_of_a_file_that_leads_away_by_now_are_not_looked_for() {
    for (file, link) in [
        (TRACKED, TRACKED),
        (UNTRACKED, UNTRACKED),
        (UNTRACKED, "src"),
        ("docs/in/a.txt", "docs"),
    ] {
        let mut repo = repository("marks");
        repo.write("docs/in/a.txt", b"before\n");
        repo.write("beside.txt", b"beside\n");
        repo.commit("Add more");
        let mut session = session(&repo, file);
        let link = repo.root().join(link);
        replace(&link, &repo.root().join(file));
        let watched = Arc::new(Watched::new(&[&link]));
        session.set_sight(watched.sight());
        let beside = repo.path("beside.txt");
        call(&mut session, "doc.open", json!({"path": beside})).unwrap();
        call(&mut session, "git.status", json!({})).unwrap();
        let what = format!("{file}, {} replaced", link.display());
        assert_eq!(marked(&mut session), [beside], "{what}");
        watched.assert_no_contact(&what);
    }
}

/// Its project was found while it was a file, and git is asked there after.
#[test]
fn nor_where_their_project_is_known_from_before() {
    let repo = repository("known");
    repo.git(&["init", "-q", "inner"]);
    for file in ["inner/a.txt", "inner/b.txt", "beside.txt"] {
        repo.write(file, b"before\n");
    }
    let mut session = session(&repo, "inner/a.txt");
    let [beside, inner] = ["beside.txt", "inner/b.txt"].map(|file| repo.path(file));
    call(&mut session, "doc.open", json!({"path": beside})).unwrap();
    call(&mut session, "git.status", json!({})).unwrap();
    assert_eq!(marked(&mut session), std::slice::from_ref(&beside));

    let file = repo.root().join("inner/a.txt");
    replace(&file, &file);
    call(&mut session, "doc.open", json!({"path": inner})).unwrap();
    call(&mut session, "git.status", json!({})).unwrap();
    assert_eq!(marked(&mut session), [beside, inner]);
}

/// A repository with files in `docs/in`, which are open in the session and
/// were replaced with `docs`, and a file beside them, whose `git.status` has
/// let the marks be asked for.
fn all_replaced(files: usize) -> (Repo, Session, Arc<Watched>) {
    let mut repo = repository("many");
    let names: Vec<String> = (0..files).map(|n| format!("docs/in/{n}.txt")).collect();
    for name in &names {
        repo.write(name, b"before\n");
    }
    repo.write("beside.txt", b"beside\n");
    repo.commit("Add more");
    let link = repo.root().join("docs");
    let watched = Arc::new(Watched::new(&[&link]));
    let mut session = Session::new();
    session.set_sight(watched.sight());
    for name in &names {
        call(&mut session, "doc.open", json!({"path": repo.path(name)})).unwrap();
    }
    replace(&link, &repo.root().join(&names[0]));
    let beside = repo.path("beside.txt");
    call(&mut session, "doc.open", json!({"path": beside})).unwrap();
    call(&mut session, "git.status", json!({})).unwrap();
    assert_eq!(marked(&mut session), [beside]);
    (repo, session, watched)
}

/// Each look is made on the loop that draws the screen, and on a share it may
/// be a question to the server.
#[test]
fn a_file_that_leads_away_by_now_is_asked_about_once_and_not_at_every_turn() {
    let (repo, mut session, watched) = all_replaced(20);
    watched.asked();
    let turns = |session: &mut Session| {
        for _ in 0..5 {
            call(session, "job.list", json!({})).unwrap();
        }
        watched.asked().len()
    };
    assert_eq!(turns(&mut session), 0, "looks in five turns");

    // Git has succeeded there, and each is asked about once more.
    call(&mut session, "git.status", json!({})).unwrap();
    let link = repo.root().join("docs");
    let asked = watched.asked();
    assert_eq!(asked.iter().filter(|path| **path == link).count(), 20);
    assert_eq!(turns(&mut session), 0, "looks in five turns after git");
}

/// As it was, with the text that `file` has now.
fn put_back(repo: &Repo, file: &str, text: &str) {
    let docs = repo.root().join("docs");
    let before = repo.root().join("before");
    fs::rename(docs.with_file_name(links_away::SHARE), &before).unwrap();
    fs::remove_file(&docs).unwrap();
    fs::rename(&before, &docs).unwrap();
    repo.write(file, text.as_bytes());
}

/// By a new revision, by the reader's git, or by the file being opened anew.
#[test]
fn guard_a_file_that_is_one_again_has_its_marks_looked_for() {
    for way in ["doc.reload", "git.status", "doc.close"] {
        let (repo, mut session, _) = all_replaced(1);
        let (file, beside) = (repo.path("docs/in/0.txt"), repo.path("beside.txt"));
        put_back(&repo, "docs/in/0.txt", "after\n");
        let params = match way {
            "git.status" => json!({}),
            _ => json!({"path": file}),
        };
        call(&mut session, way, params).unwrap();
        if way == "doc.close" {
            call(&mut session, "doc.open", json!({"path": file})).unwrap();
        }
        assert_eq!(marked(&mut session), [beside, file], "{way}");
    }
}

/// The path is the reader's own, also where it is that of an open document.
#[test]
fn guard_a_link_that_the_reader_names_is_followed() {
    for (method, file) in [("git.blame", TRACKED), ("git.diff", UNTRACKED)] {
        let mut repo = repository("named");
        let mut session = session(&repo, file);
        let link = repo.root().join(file);
        replace(&link, &link);
        if method == "git.blame" {
            repo.commit("What the link leads to");
        }
        call(&mut session, method, json!({"path": link})).unwrap();
        let text = text(&mut session);
        assert!(text.contains("behind the link"), "{method}: {text}");
    }
}

/// So is one with nothing behind it, which git still has a change of.
#[test]
fn guard_a_link_that_the_reader_names_and_that_leads_nowhere_is_diffed() {
    let repo = repository("dead");
    let mut session = session(&repo, UNTRACKED);
    let link = repo.root().join(TRACKED);
    fs::remove_file(&link).unwrap();
    link_to_share(&link);
    call(&mut session, "git.diff", json!({"path": link})).unwrap();
    assert!(text(&mut session).contains("-before"));
}

#[test]
fn guard_an_open_file_that_is_gone_or_a_link_that_stays_is_diffed() {
    let repo = repository("stays");
    let mut session = session(&repo, TRACKED);
    fs::remove_file(repo.root().join(TRACKED)).unwrap();
    call(&mut session, "git.diff", json!({})).unwrap();
    assert!(text(&mut session).contains("-before"));

    call(
        &mut session,
        "doc.open",
        json!({"path": repo.path(UNTRACKED)}),
    )
    .unwrap();
    let link = repo.root().join(UNTRACKED);
    fs::remove_file(&link).unwrap();
    repo.write("real.txt", b"after\n");
    link_to(&link, "../real.txt");
    call(&mut session, "git.diff", json!({})).unwrap();
    assert!(text(&mut session).contains("after"));
}
