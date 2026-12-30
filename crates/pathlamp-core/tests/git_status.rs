//! `git.status` through the dispatcher, over fixture repositories built
//! with the real `git` (see `git_support`).
//!
//! A test inside the process cannot set `PATH` or `HOME`, so pathlamp's
//! git here reads whatever git configuration the reader has: these
//! tests assert only what no ordinary configuration changes. A rename
//! (which `status.renames` could switch off), a hostile `~/.gitconfig`,
//! an empty `PATH`, the arguments git is given and `view.render` are the
//! binary's tests (`crates/pathlamp/tests/git_status.rs`).
//!
//! Git runs in the directory of the current document's file: each test
//! first opens a committed file of its repository. The process's own
//! working directory is in pathlamp's repository.
//!
//! What every test expects of the result: the info of the `results`
//! document `results:git.status`, current afterwards, one line per
//! changed file in git's order, `XY path` with the two status columns
//! as git prints them and the path relative to the repository's root;
//! each line but a deleted file's links to the file's absolute path,
//! `%` escaped as `%25` and `#` as `%23`, then `:1:1`; and `entries[]` with the file's
//! absolute `path`, `status`, `staged` and `unstaged` (and `old_path`
//! for a rename only).

#![cfg(unix)]

mod git_support;

use std::fs;
use std::time::Duration;

use git_support::{Repo, fresh_dir, git_command};
use pathlamp_core::Session;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

const ID: &str = "results:git.status";

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// A plain session with `relative` of `repo` current.
fn session_at(repo: &Repo, relative: &str) -> Session {
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": repo.path(relative)}),
    );
    session
}

/// `git.status`, and the outcome of its job.
fn status(session: &mut Session) -> Result<Value, pathlamp_core::command::Error> {
    let handle = session.dispatch("git.status", json!({}))?;
    assert_eq!(handle["state"], "running", "{handle}");
    let job = handle["job"]
        .as_str()
        .unwrap_or_else(|| panic!("{handle}"))
        .to_owned();
    session.wait_job(&job, Some(TIMEOUT))
}

/// `git.status`, which must succeed; its job's result.
fn listed(session: &mut Session) -> Value {
    status(session).unwrap_or_else(|e| panic!("git.status: {e:?}"))
}

/// The lines of the results document.
fn lines(session: &mut Session) -> Vec<String> {
    call(session, "doc.text", json!({"path": ID}))["text"]
        .as_str()
        .unwrap()
        .split('\n')
        .map(str::to_owned)
        .collect()
}

/// The results document's links: the line each is on, its id and its
/// target, in document order.
fn links(session: &mut Session) -> Vec<(usize, String, String)> {
    call(session, "doc.links", json!({"path": ID}))["links"]
        .as_array()
        .unwrap()
        .iter()
        .map(|link| {
            (
                link["source"]["start"]["line"].as_u64().unwrap() as usize,
                link["id"].as_str().unwrap().to_owned(),
                link["target"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// The target of the link on `line` (1-based), if it has one.
fn target_on(session: &mut Session, line: usize) -> Option<String> {
    links(session)
        .into_iter()
        .find(|(on, _, _)| *on == line)
        .map(|(_, _, target)| target)
}

/// The link target of `path`, an absolute path: `%` and `#` escaped,
/// then `:1:1`, so a name ending in `:<digits>` stays the name.
fn target(path: &str) -> String {
    format!("{}:1:1", path.replace('%', "%25").replace('#', "%23"))
}

fn current_path(session: &mut Session) -> Value {
    call(session, "doc.info", json!({}))["path"].clone()
}

/// A repository with three committed files, then `a-modified.txt`
/// changed in the work tree only, `b-staged.txt` changed and staged,
/// and `c-untracked.md` new and untracked. Git lists them in that order
/// (tracked first, then untracked, each sorted by path).
fn three_changes(name: &str) -> Repo {
    let mut repo = Repo::new(name);
    repo.write("a-modified.txt", b"one\n");
    repo.write("b-staged.txt", b"one\n");
    repo.write("keep.txt", b"keep\n");
    repo.commit("Add files");
    repo.write("a-modified.txt", b"one\ntwo\n");
    repo.write("b-staged.txt", b"one\ntwo\n");
    repo.git(&["add", "b-staged.txt"]);
    repo.write("c-untracked.md", b"# new\n");
    repo
}

#[test]
fn enter_on_a_changed_file_opens_it_whatever_it_is_called() {
    let mut repo = Repo::new("hard-names");
    let names = ["#L3", "a%20b.txt", "a%23b", "app:8080", "c#/a.txt"];
    // Beside them, what the names could be cut to.
    for decoy in ["c", "a b.txt", "a", "a#b", "app"] {
        repo.write(decoy, b"decoy\n");
    }
    repo.commit("Add decoys");
    for name in names {
        fs::create_dir_all(repo.root().join("c#")).unwrap();
        repo.write(name, b"new\n");
    }
    let mut session = session_at(&repo, "c");
    listed(&mut session);
    let shown = lines(&mut session);
    for name in names {
        let line = shown
            .iter()
            .position(|line| line.ends_with(&format!(" {name}")))
            .unwrap_or_else(|| panic!("{name}: {shown:?}"));
        let (_, id, _) = links(&mut session)
            .into_iter()
            .find(|(on, _, _)| *on == line + 1)
            .unwrap();
        let followed = call(&mut session, "nav.follow", json!({"link": id}));
        assert_eq!(followed["location"]["path"], repo.path(name), "{shown:?}");
        call(&mut session, "nav.back", json!({}));
    }
}

// Criterion 1: one modified, one staged and one untracked file.

#[test]
fn git_status_is_a_job_that_returns_a_running_handle() {
    let repo = three_changes("handle");
    let mut session = session_at(&repo, "keep.txt");
    let handle = call(&mut session, "git.status", json!({}));
    assert_eq!(handle["state"], "running", "{handle}");
    let job = handle["job"].as_str().unwrap().to_owned();
    session.wait_job(&job, Some(TIMEOUT)).unwrap();
}

#[test]
fn the_result_is_the_info_of_the_results_document_and_it_is_current() {
    let repo = three_changes("info");
    let mut session = session_at(&repo, "keep.txt");
    let result = listed(&mut session);
    assert_eq!(result["path"], ID, "{result}");
    assert_eq!(result["kind"], "results", "{result}");
    assert!(result["revision"].is_u64(), "{result}");
    assert_eq!(result["blocks"], 3, "{result}");
    assert_ne!(result.get("truncated"), Some(&json!(true)), "{result}");
    assert_eq!(current_path(&mut session), ID);
    assert_eq!(call(&mut session, "doc.info", json!({}))["kind"], "results");
}

#[test]
fn each_change_is_one_line_in_git_s_two_column_form() {
    let repo = three_changes("lines");
    let mut session = session_at(&repo, "keep.txt");
    listed(&mut session);
    assert_eq!(
        lines(&mut session),
        [" M a-modified.txt", "M  b-staged.txt", "?? c-untracked.md"]
    );
}

#[test]
fn each_line_links_to_its_file_s_absolute_path_at_line_1() {
    let repo = three_changes("links");
    let mut session = session_at(&repo, "keep.txt");
    listed(&mut session);
    let found: Vec<(usize, String)> = links(&mut session)
        .into_iter()
        .map(|(line, _, target)| (line, target))
        .collect();
    assert_eq!(
        found,
        [
            (1, target(&repo.path("a-modified.txt"))),
            (2, target(&repo.path("b-staged.txt"))),
            (3, target(&repo.path("c-untracked.md"))),
        ]
    );
}

#[test]
fn the_entries_say_status_staged_and_unstaged_with_absolute_paths() {
    let repo = three_changes("entries");
    let mut session = session_at(&repo, "keep.txt");
    let result = listed(&mut session);
    assert_eq!(
        result["entries"],
        json!([
            {
                "path": repo.path("a-modified.txt"),
                "status": "modified",
                "staged": false,
                "unstaged": true,
            },
            {
                "path": repo.path("b-staged.txt"),
                "status": "modified",
                "staged": true,
                "unstaged": false,
            },
            {
                "path": repo.path("c-untracked.md"),
                "status": "untracked",
                "staged": false,
                "unstaged": true,
            },
        ]),
        "{result}"
    );
}

#[test]
fn following_a_line_opens_its_file_and_back_returns_to_the_list() {
    let repo = three_changes("follow");
    let mut session = session_at(&repo, "keep.txt");
    listed(&mut session);
    let (_, id, _) = links(&mut session)
        .into_iter()
        .find(|(line, _, _)| *line == 2)
        .expect("a link on line 2");
    let followed = call(&mut session, "nav.follow", json!({ "link": id }));
    assert_eq!(followed["location"]["path"], repo.path("b-staged.txt"));
    assert_eq!(followed["location"]["pos"]["line"], 1);
    assert_eq!(current_path(&mut session), repo.path("b-staged.txt"));
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(back["path"], ID);
}

#[test]
fn listing_again_replaces_the_document_instead_of_adding_one() {
    let repo = three_changes("again");
    let mut session = session_at(&repo, "keep.txt");
    listed(&mut session);
    call(
        &mut session,
        "doc.open",
        json!({"path": repo.path("keep.txt")}),
    );
    repo.write("d-later.txt", b"later\n");
    listed(&mut session);
    let paths: Vec<String> = call(&mut session, "doc.list", json!({}))["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["path"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(paths.iter().filter(|p| *p == ID).count(), 1, "{paths:?}");
    assert_eq!(lines(&mut session).len(), 4);
}

#[test]
fn from_a_subdirectory_paths_are_still_from_the_root_of_the_repository() {
    let mut repo = Repo::new("subdir");
    repo.write("src/lib.rs", b"pub fn f() {}\n");
    repo.write("top.txt", b"top\n");
    repo.commit("Add files");
    repo.write("top.txt", b"changed\n");
    repo.write("src/new.rs", b"new\n");
    // Git runs in `src/`, the current file's directory.
    let mut session = session_at(&repo, "src/lib.rs");
    let result = listed(&mut session);
    assert_eq!(lines(&mut session), [" M top.txt", "?? src/new.rs"]);
    assert_eq!(result["entries"][0]["path"], repo.path("top.txt"));
    assert_eq!(result["entries"][1]["path"], repo.path("src/new.rs"));
    assert_eq!(
        target_on(&mut session, 1),
        Some(target(&repo.path("top.txt")))
    );
    assert_eq!(
        target_on(&mut session, 2),
        Some(target(&repo.path("src/new.rs")))
    );
}

#[test]
fn a_file_named_like_a_line_number_or_with_a_percent_opens_as_itself() {
    let mut repo = Repo::new("targets");
    repo.write("keep.txt", b"keep\n");
    repo.commit("Add keep");
    repo.write("a:2", b"one\ntwo\nthree\n");
    repo.write("p%41.txt", b"percent\n");
    let mut session = session_at(&repo, "keep.txt");
    listed(&mut session);
    assert_eq!(lines(&mut session), ["?? a:2", "?? p%41.txt"]);
    let found = links(&mut session);
    assert_eq!(found[0].2, format!("{}:1:1", repo.path("a:2")));
    assert_eq!(found[1].2, format!("{}:1:1", repo.path("p%2541.txt")));

    let followed = call(&mut session, "nav.follow", json!({ "link": found[0].1 }));
    assert_eq!(followed["location"]["path"], repo.path("a:2"), "{followed}");
    assert_eq!(followed["location"]["pos"]["line"], 1, "{followed}");
    call(&mut session, "nav.back", json!({}));
    let followed = call(&mut session, "nav.follow", json!({ "link": found[1].1 }));
    assert_eq!(
        followed["location"]["path"],
        repo.path("p%41.txt"),
        "{followed}"
    );
}

// Criterion 3: no changes, and a new file in a new directory.

#[test]
fn a_clean_work_tree_is_one_notice_line_and_no_entries() {
    let mut repo = Repo::new("clean");
    repo.write("keep.txt", b"keep\n");
    repo.commit("Add keep");
    let mut session = session_at(&repo, "keep.txt");
    let result = listed(&mut session);
    assert_eq!(result["path"], ID, "{result}");
    assert_eq!(result["entries"], json!([]), "{result}");
    assert_eq!(lines(&mut session), ["no changes"]);
    assert_eq!(links(&mut session), []);
    assert_eq!(current_path(&mut session), ID);
}

#[test]
fn a_new_file_in_a_new_directory_is_listed_by_its_own_path() {
    let mut repo = Repo::new("new-dir");
    repo.write("keep.txt", b"keep\n");
    repo.commit("Add keep");
    repo.write("d/e/f.txt", b"deep\n");
    let mut session = session_at(&repo, "keep.txt");
    let result = listed(&mut session);
    assert_eq!(lines(&mut session), ["?? d/e/f.txt"]);
    assert_eq!(result["entries"][0]["path"], repo.path("d/e/f.txt"));
    assert_eq!(
        target_on(&mut session, 1),
        Some(target(&repo.path("d/e/f.txt")))
    );
}

// Criterion 4: outside a repository, and file names that are not text.

#[test]
fn outside_a_repository_the_job_ends_1004_unavailable() {
    let (_dir, dir) = fresh_dir("status-outside");
    let file = dir.join("notes.txt");
    fs::write(&file, "one\n").unwrap();
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({ "path": file }));
    let error = status(&mut session).unwrap_err();
    assert_eq!(error.code(), 1004, "{error:?}");
    assert_eq!(error.kind(), "git.unavailable", "{error:?}");
    assert_eq!(error.data("reason"), Some(&json!("not_a_repository")));
    assert_eq!(current_path(&mut session), json!(file));
}

/// File names with what a terminal would act on: an ESC that starts a
/// colour, a newline, and a right-to-left override.
const ESCAPE_NAME: &str = "es\x1b[31mc.txt";
const NEWLINE_NAME: &str = "nl\nx.txt";
const BIDI_NAME: &str = "rtl\u{202e}txt.md";

fn hostile_names(name: &str) -> Repo {
    let mut repo = Repo::new(name);
    repo.write("keep.txt", b"keep\n");
    repo.commit("Add keep");
    for file in [ESCAPE_NAME, NEWLINE_NAME, BIDI_NAME] {
        repo.write(file, b"hostile\n");
    }
    repo
}

#[test]
fn a_hostile_file_name_stays_on_its_own_line_and_its_escape_is_shown_in_caret_form() {
    let repo = hostile_names("hostile");
    let mut session = session_at(&repo, "keep.txt");
    let result = listed(&mut session);
    let text = call(&mut session, "doc.text", json!({"path": ID}))["text"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(!text.contains('\x1b'), "a raw ESC in {text:?}");
    assert!(!text.contains('\u{202e}'), "a bidi override in {text:?}");
    let shown = lines(&mut session);
    assert_eq!(shown.len(), 3, "one line a file: {shown:?}");
    assert!(
        shown.iter().any(|line| line == "?? es^[[31mc.txt"),
        "{shown:?}"
    );
    assert!(
        shown
            .iter()
            .any(|line| line.starts_with("?? nl") && line.ends_with("x.txt")),
        "{shown:?}"
    );
    assert!(
        shown
            .iter()
            .any(|line| line.starts_with("?? rtl") && line.ends_with("txt.md")),
        "{shown:?}"
    );
    assert_eq!(result["blocks"], 3, "{result}");
}

#[test]
fn a_hostile_file_name_is_kept_as_it_is_in_the_entries_and_its_link() {
    // The data is the real name, for a script to use; JSON escapes what
    // a terminal would act on (docs/command-api.md).
    let repo = hostile_names("hostile-data");
    let mut session = session_at(&repo, "keep.txt");
    let result = listed(&mut session);
    let mut paths: Vec<String> = result["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["path"].as_str().unwrap().to_owned())
        .collect();
    paths.sort();
    let mut expected = vec![
        repo.path(ESCAPE_NAME),
        repo.path(NEWLINE_NAME),
        repo.path(BIDI_NAME),
    ];
    expected.sort();
    assert_eq!(paths, expected);
    let mut targets: Vec<String> = links(&mut session)
        .into_iter()
        .map(|(_, _, target)| target)
        .collect();
    targets.sort();
    let mut expected: Vec<String> = expected.iter().map(|p| target(p)).collect();
    expected.sort();
    assert_eq!(targets, expected);
}

// Criterion 6: a deleted file.

#[test]
fn a_deleted_file_is_listed_staged_or_not_and_its_line_links_nowhere() {
    let mut repo = Repo::new("deleted");
    repo.write("gone.rs", b"gone\n");
    repo.write("gone-staged.rs", b"gone\n");
    repo.write("keep.txt", b"keep\n");
    repo.commit("Add files");
    repo.git(&["rm", "-q", "gone-staged.rs"]);
    fs::remove_file(repo.root().join("gone.rs")).unwrap();
    let mut session = session_at(&repo, "keep.txt");
    let result = listed(&mut session);
    assert_eq!(lines(&mut session), ["D  gone-staged.rs", " D gone.rs"]);
    assert_eq!(
        result["entries"],
        json!([
            {
                "path": repo.path("gone-staged.rs"),
                "status": "deleted",
                "staged": true,
                "unstaged": false,
            },
            {
                "path": repo.path("gone.rs"),
                "status": "deleted",
                "staged": false,
                "unstaged": true,
            },
        ]),
        "{result}"
    );
    assert_eq!(links(&mut session), []);
}

#[test]
fn beside_a_deleted_file_the_other_lines_keep_their_links() {
    let mut repo = Repo::new("deleted-mixed");
    repo.write("a.txt", b"a\n");
    repo.write("b-gone.txt", b"b\n");
    repo.commit("Add files");
    repo.write("a.txt", b"a\nmore\n");
    fs::remove_file(repo.root().join("b-gone.txt")).unwrap();
    repo.write("c-new.txt", b"c\n");
    let mut session = session_at(&repo, "a.txt");
    listed(&mut session);
    assert_eq!(
        lines(&mut session),
        [" M a.txt", " D b-gone.txt", "?? c-new.txt"]
    );
    assert_eq!(
        target_on(&mut session, 1),
        Some(target(&repo.path("a.txt")))
    );
    assert_eq!(target_on(&mut session, 2), None);
    assert_eq!(
        target_on(&mut session, 3),
        Some(target(&repo.path("c-new.txt")))
    );
}

// A repository with no commit yet, and a conflict.

#[test]
fn a_repository_with_no_commit_lists_its_files_as_added_and_untracked() {
    let repo = Repo::new("unborn");
    repo.write("one.txt", b"one\n");
    repo.write("two.txt", b"two\n");
    repo.git(&["add", "one.txt"]);
    let mut session = session_at(&repo, "one.txt");
    let result = listed(&mut session);
    assert_eq!(lines(&mut session), ["A  one.txt", "?? two.txt"]);
    assert_eq!(
        result["entries"],
        json!([
            {
                "path": repo.path("one.txt"),
                "status": "added",
                "staged": true,
                "unstaged": false,
            },
            {
                "path": repo.path("two.txt"),
                "status": "untracked",
                "staged": false,
                "unstaged": true,
            },
        ]),
        "{result}"
    );
}

#[test]
fn a_file_with_a_merge_conflict_is_conflicted() {
    let mut repo = Repo::new("conflict");
    repo.write("c.txt", b"base\n");
    repo.commit("Base");
    repo.git(&["checkout", "-q", "-b", "side"]);
    repo.write("c.txt", b"side\n");
    repo.commit("Side");
    repo.git(&["checkout", "-q", "main"]);
    repo.write("c.txt", b"main\n");
    repo.commit("Main");
    // The merge stops with the conflict, exit status 1.
    let merge = git_command()
        .arg("-C")
        .arg(repo.root())
        .args(["merge", "-q", "side"])
        .output()
        .unwrap();
    assert!(!merge.status.success(), "the merge should conflict");
    let mut session = session_at(&repo, "c.txt");
    let result = listed(&mut session);
    assert_eq!(lines(&mut session), ["UU c.txt"]);
    assert_eq!(result["entries"][0]["path"], repo.path("c.txt"));
    assert_eq!(result["entries"][0]["status"], "conflicted", "{result}");
    assert_eq!(
        target_on(&mut session, 1),
        Some(target(&repo.path("c.txt")))
    );
}

// Discovery.

#[test]
fn git_status_is_listed_in_discovery_with_no_required_parameter() {
    let mut session = Session::new();
    let document = call(&mut session, "rpc.discover", json!({}));
    let entry = document["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "git.status")
        .cloned()
        .unwrap_or_else(|| panic!("no git.status in discovery"));
    let required = &entry["x-params-schema"]["required"];
    assert!(required.is_null() || required == &json!([]), "{entry}");
}

// status-refresh: the list is made again in the repository it is about.

/// Repositories `a` (a file changed) and `b` (clean) and the process's
/// working directory is neither (the repository of the tests).
fn two_repositories() -> (Repo, Repo) {
    let mut a = Repo::new("refresh-a");
    a.write("a-file.txt", b"one\n");
    a.write("a-other.txt", b"one\n");
    a.commit("Add files");
    a.write("a-file.txt", b"one\ntwo\n");
    let mut b = Repo::new("refresh-b");
    b.write("b-file.txt", b"one\n");
    b.commit("Add file");
    (a, b)
}

#[test]
fn listing_again_from_the_list_asks_the_repository_the_list_is_about() {
    let (a, _b) = two_repositories();
    let mut session = session_at(&a, "a-other.txt");
    listed(&mut session);
    assert_eq!(lines(&mut session), [" M a-file.txt"]);
    assert_eq!(current_path(&mut session), ID);
    listed(&mut session);
    assert_eq!(lines(&mut session), [" M a-file.txt"]);
    a.write("a-other.txt", b"one\ntwo\n");
    listed(&mut session);
    assert_eq!(lines(&mut session), [" M a-file.txt", " M a-other.txt"]);
}

#[test]
fn the_entry_follows_the_latest_document_a_list_for_b_stays_b_s() {
    let (a, b) = two_repositories();
    b.write("b-file.txt", b"one\ntwo\n");
    let mut session = session_at(&a, "a-other.txt");
    listed(&mut session);
    call(
        &mut session,
        "doc.open",
        json!({"path": b.path("b-file.txt")}),
    );
    listed(&mut session);
    assert_eq!(lines(&mut session), [" M b-file.txt"]);
    listed(&mut session);
    assert_eq!(lines(&mut session), [" M b-file.txt"]);
}

#[test]
fn a_branch_ahead_of_its_upstream_lists_its_changes_as_any_other() {
    let mut upstream = Repo::new("ahead-up");
    upstream.write("f.txt", b"one\n");
    upstream.commit("First");
    let clone = Repo::new("ahead-clone");
    clone.git(&[
        "remote",
        "add",
        "origin",
        &upstream.root().display().to_string(),
    ]);
    clone.git(&["pull", "-q", "origin", "main"]);
    clone.git(&["branch", "--set-upstream-to=origin/main", "main"]);
    let mut clone = clone;
    clone.write("g.txt", b"two\n");
    clone.git(&["add", "g.txt"]);
    clone.commit("One more");
    clone.write("f.txt", b"one\nchanged\n");
    let mut session = session_at(&clone, "f.txt");
    listed(&mut session);
    assert_eq!(lines(&mut session), [" M f.txt"]);
}
