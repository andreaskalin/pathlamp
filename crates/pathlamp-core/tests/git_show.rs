//! `git.show` through the dispatcher, over a fixture repository built
//! with the real `git` (see `git_support`).
//!
//! A test inside the process cannot set `PATH` or `HOME`, so pathlamp's
//! git here reads whatever git configuration the reader has: these
//! tests assert only what no configuration changes (the parents, the
//! message, a `+` line, the errors). The comparison with git's own
//! output under a hostile `~/.gitconfig`, an empty `PATH` and
//! cancelling a running `git show` are the binary's tests
//! (`crates/pathlamp/tests/git_show.rs`).
//!
//! Git runs in the directory of the current document's file: each test
//! first opens `notes.txt` of the fixture. The process's own working
//! directory is in pathlamp's repository, where no fixture commit
//! exists.

#![cfg(unix)]

mod git_support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use git_support::{Fixture, fresh_dir};
use pathlamp_core::config_files::{ConfigSpec, load};
use pathlamp_core::{EditorEnv, Opener, Session};
use pathlamp_layout::{Glyphs, LayoutOptions, render_plain};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// A plain session with the fixture's `notes.txt` current.
fn session_in(fixture: &Fixture) -> Session {
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": fixture.repo.path("notes.txt")}),
    );
    session
}

/// `git.show id=<id>`, and the outcome of its job.
fn show(session: &mut Session, id: &str) -> Result<Value, pathlamp_core::command::Error> {
    let handle = session.dispatch("git.show", json!({ "id": id }))?;
    assert_eq!(handle["state"], "running", "{handle}");
    let job = handle["job"]
        .as_str()
        .unwrap_or_else(|| panic!("{handle}"))
        .to_owned();
    session.wait_job(&job, Some(TIMEOUT))
}

/// `git.show id=<id>`, which must succeed; its job's result.
fn shown(session: &mut Session, id: &str) -> Value {
    show(session, id).unwrap_or_else(|e| panic!("git.show {id}: {e:?}"))
}

fn doc_text(session: &mut Session, path: &str) -> String {
    call(session, "doc.text", json!({ "path": path }))["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn current_path(session: &mut Session) -> Value {
    call(session, "doc.info", json!({}))["path"].clone()
}

fn open_paths(session: &mut Session) -> Vec<String> {
    call(session, "doc.list", json!({}))["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["path"].as_str().unwrap().to_owned())
        .collect()
}

// Criterion 1: the result is the info of a `diff` document
// `git:show:<id>` (a `text` document before git 2's diff-document),
// current afterwards, whose text is git's output.

#[test]
fn git_show_is_a_job_that_returns_a_running_handle() {
    let fixture = Fixture::new("handle");
    let mut session = session_in(&fixture);
    let handle = call(&mut session, "git.show", json!({"id": fixture.second}));
    assert_eq!(handle["state"], "running", "{handle}");
    let job = handle["job"].as_str().unwrap().to_owned();
    session.wait_job(&job, Some(TIMEOUT)).unwrap();
}

#[test]
fn the_result_is_the_info_of_a_diff_document_named_after_the_id_and_it_is_current() {
    let fixture = Fixture::new("info");
    let mut session = session_in(&fixture);
    let result = shown(&mut session, &fixture.second);
    let path = format!("git:show:{}", fixture.second);
    assert_eq!(result["path"], path, "{result}");
    assert_eq!(result["kind"], "diff", "{result}");
    assert!(result["revision"].is_u64(), "{result}");
    assert!(result["blocks"].as_u64().is_some_and(|n| n > 0), "{result}");
    assert_ne!(result.get("truncated"), Some(&json!(true)), "{result}");
    assert_eq!(current_path(&mut session), path);
    assert_eq!(call(&mut session, "doc.info", json!({}))["kind"], "diff");
}

#[test]
fn the_document_is_named_after_the_id_as_written() {
    let fixture = Fixture::new("as-written");
    let mut session = session_in(&fixture);
    let result = shown(&mut session, "HEAD~1");
    assert_eq!(result["path"], "git:show:HEAD~1", "{result}");
    assert_eq!(
        result["parents"],
        json!([fixture.main_change, fixture.side])
    );
}

#[test]
fn the_text_is_git_s_raw_output_with_the_message_and_the_diff() {
    let fixture = Fixture::new("text");
    let mut session = session_in(&fixture);
    shown(&mut session, &fixture.second);
    let text = doc_text(&mut session, &format!("git:show:{}", fixture.second));
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], format!("commit {}", fixture.second), "{text}");
    assert!(
        lines.contains(&format!("parent {}", fixture.root).as_str()),
        "{text}"
    );
    assert!(lines.contains(&"    Change two to three"), "{text}");
    assert!(lines.contains(&"-two"), "{text}");
    assert!(lines.contains(&"+three"), "{text}");
}

#[test]
fn a_short_id_is_shown_too() {
    let fixture = Fixture::new("short");
    let mut session = session_in(&fixture);
    let short = &fixture.second[..8];
    let result = shown(&mut session, short);
    assert_eq!(result["path"], format!("git:show:{short}"));
    assert_eq!(result["parents"], json!([fixture.root]));
}

#[test]
fn showing_the_same_id_again_replaces_the_document_instead_of_adding_one() {
    let fixture = Fixture::new("again");
    let mut session = session_in(&fixture);
    shown(&mut session, &fixture.second);
    shown(&mut session, &fixture.second);
    let path = format!("git:show:{}", fixture.second);
    let paths = open_paths(&mut session);
    assert_eq!(paths.iter().filter(|p| **p == path).count(), 1, "{paths:?}");
}

#[test]
fn git_show_is_listed_in_discovery_with_a_required_id() {
    let mut session = Session::new();
    let document = call(&mut session, "rpc.discover", json!({}));
    let entry = document["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "git.show")
        .cloned()
        .unwrap_or_else(|| panic!("no git.show in discovery"));
    assert_eq!(
        entry["x-params-schema"]["required"],
        json!(["id"]),
        "{entry}"
    );
}

// Criterion 2: the document is not a file.

/// A directory with stub programs and a configuration, removed on drop.
struct Stubs {
    dir: PathBuf,
    _temp: tempfile::TempDir,
}

impl Stubs {
    fn new(name: &str) -> Stubs {
        let (temp, dir) = fresh_dir(&format!("stubs-{name}"));
        fs::create_dir_all(dir.join("bin")).unwrap();
        Stubs { dir, _temp: temp }
    }

    /// An executable stub `bin/<name>` that writes its arguments to
    /// `<name>.args` and, for `env`, the `PATHLAMP_*` variables it was
    /// given to stdout; its absolute path.
    fn stub(&self, name: &str) -> String {
        let path = self.dir.join("bin").join(name);
        fs::write(
            &path,
            format!(
                "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\"; done > '{}'\n\
                 env | grep '^PATHLAMP_' | sort\n",
                self.captured_path(name).display()
            ),
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path.display().to_string()
    }

    fn captured_path(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.args"))
    }

    fn ran(&self, name: &str) -> bool {
        self.captured_path(name).exists()
    }

    /// A session whose configuration declares `user.env` (the stub
    /// `env`) and `[open_with.txt]` (the stub `viewer`), whose opener
    /// is the stub `opener` and whose editor is the stub `editor`, so
    /// that nothing real is ever started.
    fn session(&self) -> Session {
        let env = self.stub("env");
        let viewer = self.stub("viewer");
        let opener = self.stub("opener");
        let editor = self.stub("editor");
        let config = self.dir.join("config.toml");
        fs::write(
            &config,
            format!(
                "[commands.env]\nrun = \"{env}\"\nstdin = \"none\"\n\n\
                 [open_with.txt]\nrun = \"{viewer}\"\n"
            ),
        )
        .unwrap();
        let mut session = Session::with_config(
            &[],
            load(ConfigSpec {
                file: Some(config),
                ..ConfigSpec::default()
            }),
        );
        session
            .state_mut::<Opener>()
            .expect("the opener slot")
            .install(vec![opener]);
        let variables = Arc::new(Mutex::new(
            [("EDITOR".to_owned(), editor.into())]
                .into_iter()
                .collect::<std::collections::HashMap<String, std::ffi::OsString>>(),
        ));
        session
            .state_mut::<EditorEnv>()
            .expect("the editor environment slot")
            .install(Box::new(move |name| {
                variables.lock().unwrap().get(name).cloned()
            }));
        session
    }
}

#[test]
fn no_doc_opened_is_published_for_the_document() {
    let fixture = Fixture::new("opened");
    let mut session = session_in(&fixture);
    let rx = session.registry().bus().subscribe("doc.opened");
    shown(&mut session, &fixture.second);
    let paths: Vec<Value> = rx.try_iter().map(|e| e.data["path"].clone()).collect();
    assert_eq!(paths, Vec::<Value>::new());
}

#[test]
fn the_document_is_not_among_the_visited_files() {
    let fixture = Fixture::new("visited");
    let mut session = session_in(&fixture);
    shown(&mut session, &fixture.second);
    // Back to a file and on again, so that leaving the document would
    // also have recorded it.
    call(
        &mut session,
        "nav.goto",
        json!({"path": fixture.repo.path("notes.txt")}),
    );
    let entries = call(&mut session, "nav.visited", json!({}))["entries"].clone();
    let paths: Vec<&str> = entries
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["path"].as_str().unwrap())
        .collect();
    assert!(
        paths.contains(&fixture.repo.path("notes.txt").as_str()),
        "{paths:?}"
    );
    assert!(paths.iter().all(|p| !p.starts_with("git:")), "{paths:?}");
}

#[test]
fn doc_reload_on_it_is_1003_not_a_file() {
    let fixture = Fixture::new("reload");
    let mut session = session_in(&fixture);
    shown(&mut session, &fixture.second);
    let path = format!("git:show:{}", fixture.second);
    for params in [json!({}), json!({ "path": path })] {
        let error = session.dispatch("doc.reload", params.clone()).unwrap_err();
        assert_eq!(error.code(), 1003, "{params}: {error:?}");
        assert_eq!(error.kind(), "doc.not_a_file", "{params}: {error:?}");
    }
    assert_eq!(current_path(&mut session), path);
}

#[test]
fn the_editor_command_on_it_is_1003_not_a_file_and_nothing_starts() {
    let fixture = Fixture::new("editor");
    let stubs = Stubs::new("editor");
    let mut session = stubs.session();
    call(
        &mut session,
        "doc.open",
        json!({"path": fixture.repo.path("notes.txt")}),
    );
    shown(&mut session, &fixture.second);
    let error = session.dispatch("user.open_editor", json!({})).unwrap_err();
    assert_eq!(error.code(), 1003, "{error:?}");
    assert_eq!(error.kind(), "doc.not_a_file", "{error:?}");
    assert!(!stubs.ran("editor"));
}

#[test]
fn open_with_on_it_is_1003_not_a_file_and_nothing_starts() {
    let fixture = Fixture::new("open-with");
    let stubs = Stubs::new("open-with");
    let mut session = stubs.session();
    call(
        &mut session,
        "doc.open",
        json!({"path": fixture.repo.path("notes.txt")}),
    );
    shown(&mut session, &fixture.second);
    let error = session.dispatch("user.open_with", json!({})).unwrap_err();
    assert_eq!(error.code(), 1003, "{error:?}");
    assert_eq!(error.kind(), "doc.not_a_file", "{error:?}");
    assert!(!stubs.ran("viewer"));
    assert!(!stubs.ran("opener"));
}

#[test]
fn a_user_command_run_on_it_gets_no_file() {
    let fixture = Fixture::new("user");
    let stubs = Stubs::new("user");
    let mut session = stubs.session();
    call(
        &mut session,
        "doc.open",
        json!({"path": fixture.repo.path("notes.txt")}),
    );
    shown(&mut session, &fixture.second);
    let handle = call(&mut session, "user.env", json!({}));
    let job = handle["job"].as_str().unwrap().to_owned();
    let result = session.wait_job(&job, Some(TIMEOUT)).unwrap();
    assert_eq!(result["exit"], 0, "{result}");
    let stdout = result["stdout"].as_str().unwrap();
    let names: Vec<&str> = stdout
        .lines()
        .map(|line| line.split('=').next().unwrap())
        .collect();
    assert!(!names.contains(&"PATHLAMP_FILE"), "{stdout}");
    assert!(!names.contains(&"PATHLAMP_LANG"), "{stdout}");
    assert!(!stdout.contains("git:show:"), "{stdout}");
}

// Criterion 3: `parents`.

#[test]
fn parents_lists_the_parent_of_an_ordinary_commit() {
    let fixture = Fixture::new("parents-one");
    let mut session = session_in(&fixture);
    let result = shown(&mut session, &fixture.second);
    assert_eq!(result["parents"], json!([fixture.root]), "{result}");
}

#[test]
fn the_root_commit_has_an_empty_parent_list_not_an_error() {
    let fixture = Fixture::new("parents-root");
    let mut session = session_in(&fixture);
    let result = shown(&mut session, &fixture.root);
    assert_eq!(result["parents"], json!([]), "{result}");
    assert_eq!(result["path"], format!("git:show:{}", fixture.root));
}

#[test]
fn a_merge_commit_has_two_parents_in_git_s_order() {
    let fixture = Fixture::new("parents-merge");
    let mut session = session_in(&fixture);
    let result = shown(&mut session, &fixture.merge);
    assert_eq!(
        result["parents"],
        json!([fixture.main_change, fixture.side]),
        "{result}"
    );
}

#[test]
fn a_blob_has_an_empty_parent_list() {
    let fixture = Fixture::new("parents-blob");
    let mut session = session_in(&fixture);
    let id = format!("{}:notes.txt", fixture.second);
    let result = shown(&mut session, &id);
    assert_eq!(result["parents"], json!([]), "{result}");
    assert_eq!(
        doc_text(&mut session, &format!("git:show:{id}")),
        "one\nthree\n"
    );
}

// Criterion 4: the errors.

#[test]
fn an_id_git_does_not_know_ends_the_job_with_1001_unknown_commit() {
    let fixture = Fixture::new("unknown");
    let mut session = session_in(&fixture);
    for id in ["no-such-commit", "0123456789abcdef0123456789abcdef01234567"] {
        let error = show(&mut session, id).unwrap_err();
        assert_eq!(error.code(), 1001, "{id}: {error:?}");
        assert_eq!(error.kind(), "git.unknown_commit", "{id}: {error:?}");
    }
    assert_eq!(
        current_path(&mut session),
        json!(fixture.repo.path("notes.txt"))
    );
}

#[test]
fn an_id_that_starts_with_a_dash_is_refused_at_dispatch_and_writes_nothing() {
    let fixture = Fixture::new("dash");
    let mut session = session_in(&fixture);
    let jobs = call(&mut session, "job.list", json!({}))["jobs"].clone();
    for id in ["--output=x", "-p", "-"] {
        let error = session
            .dispatch("git.show", json!({ "id": id }))
            .unwrap_err();
        assert_eq!(error.code(), -32602, "{id}: {error:?}");
        assert_eq!(error.kind(), "git.invalid_id", "{id}: {error:?}");
    }
    assert_eq!(
        call(&mut session, "job.list", json!({}))["jobs"],
        jobs,
        "no job was started"
    );
    assert!(!fixture.repo.root().join("x").exists());
    assert!(!Path::new("x").exists());
}

#[test]
fn outside_a_repository_the_job_ends_1004_unavailable_not_a_repository() {
    let (_dir, dir) = fresh_dir("outside");
    let file = dir.join("notes.txt");
    fs::write(&file, "one\n").unwrap();
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({ "path": file }));
    let error = show(&mut session, "HEAD").unwrap_err();
    assert_eq!(error.code(), 1004, "{error:?}");
    assert_eq!(error.kind(), "git.unavailable", "{error:?}");
    assert_eq!(error.data("reason"), Some(&json!("not_a_repository")));
}

// Criterion 5: open a commit, then its parent, in the same repository.

#[test]
fn the_commit_of_a_blamed_line_and_then_its_parent_are_both_shown() {
    let fixture = Fixture::new("chain");
    let mut session = session_in(&fixture);
    let blamed = fixture.repo.blame_line("notes.txt", 2);
    assert_eq!(blamed, fixture.second, "the fixture's line 2 is `three`");
    let first = shown(&mut session, &blamed);
    let parent = first["parents"][0]
        .as_str()
        .unwrap_or_else(|| panic!("{first}"))
        .to_owned();
    assert_eq!(parent, fixture.root);
    // The current document is `git:show:<id>`, not a file: the parent is
    // looked up in the repository the first show ran in, not in the
    // process's working directory.
    let second = shown(&mut session, &parent);
    assert_eq!(second["path"], format!("git:show:{parent}"));
    assert_eq!(second["parents"], json!([]));
    assert_eq!(current_path(&mut session), format!("git:show:{parent}"));
    let text = doc_text(&mut session, &format!("git:show:{parent}"));
    assert!(text.lines().any(|l| l == "    Add notes"), "{text}");
}

#[test]
fn from_a_merge_its_second_parent_is_shown_in_the_same_repository() {
    let fixture = Fixture::new("chain-merge");
    let mut session = session_in(&fixture);
    let merge = shown(&mut session, &fixture.merge);
    let side = merge["parents"][1].as_str().unwrap().to_owned();
    let result = shown(&mut session, &side);
    assert_eq!(result["parents"], json!([fixture.second]));
}

// Criterion 6: a raw ESC byte in the diff is drawn and given in caret
// form, never as the byte.

#[test]
fn a_raw_esc_in_the_diff_is_drawn_in_caret_form() {
    let fixture = Fixture::new("esc-render");
    let mut session = session_in(&fixture);
    shown(&mut session, &fixture.escape);
    let document = session.current_document().unwrap().into_owned();
    assert_eq!(document.path, format!("git:show:{}", fixture.escape));
    // The document keeps git's bytes, as a file's document does; it is
    // drawn and given out sanitised.
    assert!(document.text.text().contains('\x1b'));
    let lines = render_plain(&document, 80, &LayoutOptions::default(), Glyphs::Unicode);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("+red ^[[31mALERT^[[0m done")),
        "{lines:#?}"
    );
    assert!(lines.iter().all(|l| !l.contains('\x1b')), "{lines:#?}");
}

#[test]
fn doc_text_gives_the_caret_form_and_its_json_has_no_esc_byte() {
    let fixture = Fixture::new("esc-text");
    let mut session = session_in(&fixture);
    shown(&mut session, &fixture.escape);
    let result = call(
        &mut session,
        "doc.text",
        json!({"path": format!("git:show:{}", fixture.escape)}),
    );
    let text = result["text"].as_str().unwrap();
    assert!(
        text.lines().any(|l| l == "+red ^[[31mALERT^[[0m done"),
        "{text}"
    );
    assert!(!text.contains('\x1b'), "{text:?}");
    let wire = serde_json::to_vec(&result).unwrap();
    assert!(!wire.contains(&0x1b));
}

// git 2, diff-document, criterion 6: the document is a `diff` document
// whose commit header lines are `diff.meta`, whose message lines are
// `diff.context` (one span each, no marker), and whose diff is classed
// as `git.diff`'s: a header line one `diff.meta` span, an `@@` line one
// `diff.hunk` span, a hunk line its marker span and its code span.

/// Each line of the current document: its text and its spans as (text,
/// class).
fn classed_lines(session: &Session) -> Vec<(String, Vec<(String, String)>)> {
    let document = session.current_document().unwrap().into_owned();
    assert_eq!(document.kind, pathlamp_model::DocumentKind::Diff);
    let text = document.text.text();
    document
        .blocks
        .iter()
        .map(|block| {
            let line = text[block.source.start.offset..block.source.end.offset].to_owned();
            let spans = block
                .spans
                .iter()
                .map(|s| (s.text.clone(), s.class.clone().unwrap_or_default()))
                .collect();
            (line, spans)
        })
        .collect()
}

fn one(text: &str, class: &str) -> Vec<(String, String)> {
    vec![(text.to_owned(), class.to_owned())]
}

fn two(marker: &str, code: &str, class: &str) -> Vec<(String, String)> {
    vec![
        (marker.to_owned(), format!("{class}.marker")),
        (code.to_owned(), class.to_owned()),
    ]
}

#[test]
fn a_commit_s_header_is_meta_its_message_context_and_its_diff_classed() {
    let fixture = Fixture::new("classes");
    let mut session = session_in(&fixture);
    let result = shown(&mut session, &fixture.second);
    assert_eq!(result["kind"], "diff", "{result}");
    assert_eq!(result["parents"], json!([fixture.root]), "{result}");
    let lines = classed_lines(&session);
    assert_eq!(
        lines.len(),
        doc_text(&mut session, &format!("git:show:{}", fixture.second))
            .lines()
            .count(),
        "a block per line"
    );
    let spans_of = |wanted: &dyn Fn(&str) -> bool| -> Vec<Vec<(String, String)>> {
        lines
            .iter()
            .filter(|(l, _)| wanted(l))
            .map(|(_, spans)| spans.clone())
            .collect()
    };
    let commit = format!("commit {}", fixture.second);
    let parent = format!("parent {}", fixture.root);
    assert_eq!(spans_of(&|l| l == commit), [one(&commit, "diff.meta")]);
    assert_eq!(spans_of(&|l| l == parent), [one(&parent, "diff.meta")]);
    for start in ["tree ", "author ", "committer "] {
        let found = spans_of(&|l| l.starts_with(start));
        assert_eq!(found.len(), 1, "{start}: {lines:#?}");
        assert_eq!(found[0].len(), 1, "{start}: {lines:#?}");
        assert_eq!(found[0][0].1, "diff.meta", "{start}: {lines:#?}");
    }
    let message = "    Change two to three";
    assert_eq!(spans_of(&|l| l == message), [one(message, "diff.context")]);
    let file = spans_of(&|l| l.starts_with("diff --git "));
    assert_eq!(file.len(), 1, "{lines:#?}");
    assert_eq!(file[0].len(), 1, "{lines:#?}");
    assert_eq!(file[0][0].1, "diff.meta", "{lines:#?}");
    let hunks = spans_of(&|l| l.starts_with("@@ "));
    assert_eq!(hunks.len(), 1, "{lines:#?}");
    assert_eq!(hunks[0].len(), 1, "{lines:#?}");
    assert_eq!(hunks[0][0].1, "diff.hunk", "{lines:#?}");
    assert_eq!(
        spans_of(&|l| l == " one"),
        [two(" ", "one", "diff.context")]
    );
    assert_eq!(
        spans_of(&|l| l == "-two"),
        [two("-", "two", "diff.removed")]
    );
    assert_eq!(
        spans_of(&|l| l == "+three"),
        [two("+", "three", "diff.added")]
    );
    // Before the first `diff --git`, no line has a marker span.
    let first_file = lines
        .iter()
        .position(|(l, _)| l.starts_with("diff --git "))
        .unwrap();
    for (line, spans) in &lines[..first_file] {
        assert!(spans.len() <= 1, "{line:?}: {spans:?}");
        assert!(
            spans
                .iter()
                .all(|s| s.1 == "diff.meta" || s.1 == "diff.context"),
            "{line:?}: {spans:?}"
        );
    }
}

#[test]
fn a_commit_of_several_files_has_each_file_s_header_and_hunks_classed() {
    let mut repo = git_support::Repo::new("several");
    repo.write("a.txt", b"one\ntwo\n");
    repo.write("b.txt", b"alpha\nbeta\n");
    repo.commit("Add two files");
    repo.write("a.txt", b"one\n2\n");
    repo.write("b.txt", b"alpha\nbeta\ngamma\n");
    let id = repo.commit("Change both");
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": repo.path("a.txt")}),
    );
    let result = shown(&mut session, &id);
    assert_eq!(result["kind"], "diff", "{result}");
    let lines = classed_lines(&session);
    let classes_of = |wanted: &dyn Fn(&str) -> bool| -> Vec<Vec<String>> {
        lines
            .iter()
            .filter(|(l, _)| wanted(l))
            .map(|(_, spans)| spans.iter().map(|s| s.1.clone()).collect())
            .collect()
    };
    assert_eq!(
        classes_of(&|l| l.starts_with("diff --git ")),
        [vec!["diff.meta"], vec!["diff.meta"]]
    );
    assert_eq!(
        classes_of(&|l| l.starts_with("@@ ")),
        [vec!["diff.hunk"], vec!["diff.hunk"]]
    );
    let added: Vec<&str> = lines
        .iter()
        .filter(|(_, spans)| spans.len() == 2 && spans[1].1 == "diff.added")
        .map(|(_, spans)| spans[1].0.as_str())
        .collect();
    assert_eq!(added, ["2", "gamma"]);
    let removed: Vec<&str> = lines
        .iter()
        .filter(|(_, spans)| spans.len() == 2 && spans[1].1 == "diff.removed")
        .map(|(_, spans)| spans[1].0.as_str())
        .collect();
    assert_eq!(removed, ["two"]);
}

// git 2 show-highlighting: each file of a commit is highlighted in its
// own language, on its added and context lines.

/// The `(start, end, class)` tokens the highlighting job of the
/// document `path` published, sorted and without repeats.
fn tokens_of(
    events: &std::sync::mpsc::Receiver<pathlamp_command::Event>,
    path: &str,
) -> Vec<(usize, usize, String)> {
    let mut tokens: Vec<(usize, usize, String)> = events
        .try_iter()
        .filter(|e| e.name == "doc.progressed")
        .map(|e| e.data["progress"].clone())
        .filter(|chunk| chunk["path"] == path)
        .flat_map(|chunk| chunk["tokens"].as_array().cloned().unwrap_or_default())
        .map(|t| {
            (
                t["start"].as_u64().unwrap() as usize,
                t["end"].as_u64().unwrap() as usize,
                t["class"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    tokens.sort();
    tokens.dedup();
    tokens
}

/// The tokens covering `needle` in the text of `path`, as classes.
fn classes_at(text: &str, tokens: &[(usize, usize, String)], needle: &str) -> Vec<String> {
    let at = text
        .find(needle)
        .unwrap_or_else(|| panic!("{needle:?} in {text}"));
    tokens
        .iter()
        .filter(|t| t.0 >= at && t.1 <= at + needle.len())
        .map(|t| t.2.clone())
        .collect()
}

#[test]
fn a_commit_s_files_are_highlighted_each_in_its_language_and_an_unknown_one_stays_plain() {
    let mut fixture = Fixture::new("show-highlight");
    let repo = &mut fixture.repo;
    repo.write("lib.rs", b"fn keep() {}\nfn old() {}\n");
    repo.write("tool.py", b"x = 1\n");
    repo.write("data.xyz", b"fn old\n");
    repo.commit("Add three files");
    repo.write("lib.rs", b"fn keep() {}\nfn fresh() {}\n");
    repo.write("tool.py", b"def fresh(): pass\n");
    repo.write("data.xyz", b"fn fresh\n");
    let id = repo.commit("Change three files");
    let mut session = session_in(&fixture);
    let events = session.registry().bus().subscribe("doc.progressed");
    shown(&mut session, &id);
    let handle = session.highlight(None, None).unwrap();
    session.wait_job(&handle.job, Some(TIMEOUT)).unwrap();
    let path = format!("git:show:{id}");
    let text = doc_text(&mut session, &path);
    let tokens = tokens_of(&events, &path);
    let rust_context = classes_at(&text, &tokens, "fn keep() {}");
    assert!(
        rust_context.iter().any(|c| c == "token.keyword"),
        "{rust_context:?}"
    );
    let rust_added = classes_at(&text, &tokens, "fn fresh() {}");
    assert!(
        rust_added.iter().any(|c| c == "token.keyword"),
        "{rust_added:?}"
    );
    let python = classes_at(&text, &tokens, "def fresh(): pass");
    assert!(python.iter().any(|c| c == "token.keyword"), "{python:?}");
    let removed = classes_at(&text, &tokens, "fn old() {}");
    assert!(removed.is_empty(), "removed lines have none: {removed:?}");
    let plain = classes_at(&text, &tokens, "fn fresh\n");
    assert!(plain.is_empty(), "an unknown language is plain: {plain:?}");
}

// Readable dates: the header's author and committer lines carry
// `YYYY-MM-DD HH:MM ±hhmm` in the commit's own zone.

#[test]
fn the_author_and_committer_dates_are_readable_in_each_commit_s_own_zone() {
    let mut fixture = Fixture::new("readable-dates");
    fixture.repo.write("zones.txt", b"east\n");
    let east = fixture.repo.commit_as("East", "Alice", "1700000100 +0100");
    fixture.repo.write("zones.txt", b"west\n");
    let west = fixture.repo.commit_as("West", "Alice", "1700000100 -0500");
    let mut session = session_in(&fixture);
    for (id, date) in [
        (&east, "2023-11-14 23:15 +0100"),
        (&west, "2023-11-14 17:15 -0500"),
    ] {
        shown(&mut session, id);
        let text = doc_text(&mut session, &format!("git:show:{id}"));
        for who in ["author", "committer"] {
            let line = format!("{who} Alice <alice@example.com> {date}");
            assert!(text.lines().any(|l| l == line), "{line}\n{text}");
        }
    }
}

#[test]
fn the_parents_are_unchanged_by_the_readable_dates() {
    let fixture = Fixture::new("readable-parents");
    let mut session = session_in(&fixture);
    let result = shown(&mut session, &fixture.merge);
    assert_eq!(
        result["parents"],
        json!([fixture.main_change, fixture.side]),
        "{result}"
    );
}
