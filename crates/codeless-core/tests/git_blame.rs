//! `git.blame` through the dispatcher, over a fixture repository built
//! with the real `git` (see `git_support`, [`BlameFixture`]).
//!
//! A test inside the process cannot set `PATH` or `HOME`: the empty
//! `PATH`, the arguments git is given and cancelling a running blame are
//! the binary's tests (`crates/codeless/tests/git_blame.rs`); what is
//! drawn on the virtual client is the tui's
//! (`crates/codeless-tui/tests/git_blame.rs`).

#![cfg(unix)]

mod git_support;

use std::fs;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use codeless_command::Event;
use codeless_core::Session;
use codeless_core::command::Error;
use codeless_layout::{Glyphs, LayoutOptions, layout, render_plain};
use git_support::{BlameFixture, FMT_AFTER, MAIN_RS, fresh_dir};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// `git.blame` with `params`, and the outcome of its job: an error at
/// dispatch, or the job's.
fn blame(session: &mut Session, params: Value) -> Result<Value, Error> {
    let handle = session.dispatch("git.blame", params)?;
    assert_eq!(handle["state"], "running", "{handle}");
    let job = handle["job"]
        .as_str()
        .unwrap_or_else(|| panic!("{handle}"))
        .to_owned();
    session.wait_job(&job, Some(TIMEOUT))
}

/// `git.blame` with `params`, which must succeed; its job's result.
fn blamed(session: &mut Session, params: Value) -> Value {
    blame(session, params.clone()).unwrap_or_else(|e| panic!("git.blame {params}: {e:?}"))
}

/// The id a blame of the file `path` has.
fn blame_id(path: &str) -> String {
    format!("git:blame:{path}")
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

fn open(session: &mut Session, path: &str) {
    call(session, "doc.open", json!({ "path": path }));
}

// Criterion 1: the result is the info of a `blame` document, a block a
// line, current afterwards under `git:blame:<absolute path>`.

#[test]
fn git_blame_is_a_job_that_returns_a_running_handle() {
    let fixture = BlameFixture::new("blame-handle");
    let mut session = Session::new();
    let handle = call(
        &mut session,
        "git.blame",
        json!({"path": fixture.repo.path("src/main.rs")}),
    );
    assert_eq!(handle["state"], "running", "{handle}");
    let job = handle["job"].as_str().unwrap().to_owned();
    session.wait_job(&job, Some(TIMEOUT)).unwrap();
}

#[test]
fn the_result_is_the_info_of_a_blame_document_with_a_block_per_line_and_it_is_current() {
    let fixture = BlameFixture::new("blame-info");
    let mut session = Session::new();
    let file = fixture.repo.path("src/main.rs");
    let result = blamed(&mut session, json!({ "path": file }));
    assert_eq!(result["path"], blame_id(&file), "{result}");
    assert_eq!(result["kind"], "blame", "{result}");
    assert_eq!(result["blocks"], MAIN_RS.lines().count(), "{result}");
    assert!(result["revision"].is_u64(), "{result}");
    assert_eq!(current_path(&mut session), blame_id(&file));
    assert_eq!(call(&mut session, "doc.info", json!({}))["kind"], "blame");
    let paths = open_paths(&mut session);
    assert!(paths.contains(&blame_id(&file)), "{paths:?}");
}

#[test]
fn without_a_path_it_blames_the_current_document_which_stays_open() {
    let fixture = BlameFixture::new("blame-current");
    let mut session = Session::new();
    let file = fixture.repo.path("src/main.rs");
    open(&mut session, &file);
    let result = blamed(&mut session, json!({}));
    assert_eq!(result["path"], blame_id(&file), "{result}");
    assert_eq!(result["blocks"], 4, "{result}");
    assert_eq!(current_path(&mut session), blame_id(&file));
    let paths = open_paths(&mut session);
    assert!(paths.contains(&file), "the file's own document: {paths:?}");
    assert!(paths.contains(&blame_id(&file)), "{paths:?}");
}

#[test]
fn without_a_path_and_with_nothing_open_it_is_1001_no_current() {
    let mut session = Session::new();
    let error = blame(&mut session, json!({})).unwrap_err();
    assert_eq!(error.code(), 1001, "{error:?}");
    assert_eq!(error.kind(), "doc.no_current", "{error:?}");
}

#[test]
fn a_directory_is_1003_not_a_file() {
    let fixture = BlameFixture::new("blame-dir");
    let mut session = Session::new();
    let error = blame(&mut session, json!({"path": fixture.repo.path("src")})).unwrap_err();
    assert_eq!(error.code(), 1003, "{error:?}");
    assert_eq!(error.kind(), "doc.not_a_file", "{error:?}");
}

#[test]
fn blaming_the_same_file_again_replaces_the_earlier_blame() {
    let fixture = BlameFixture::new("blame-again");
    let mut session = Session::new();
    let file = fixture.repo.path("src/main.rs");
    blamed(&mut session, json!({ "path": file }));
    blamed(&mut session, json!({ "path": file }));
    let paths = open_paths(&mut session);
    let id = blame_id(&file);
    assert_eq!(paths.iter().filter(|p| **p == id).count(), 1, "{paths:?}");
}

#[test]
fn git_blame_is_listed_in_discovery_with_an_optional_path() {
    let mut session = Session::new();
    let document = call(&mut session, "rpc.discover", json!({}));
    let entry = document["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "git.blame")
        .cloned()
        .unwrap_or_else(|| panic!("no git.blame in discovery"));
    let schema = &entry["x-params-schema"];
    assert!(schema["properties"].get("path").is_some(), "{entry}");
    let required = schema["required"].as_array().cloned().unwrap_or_default();
    assert!(!required.contains(&json!("path")), "{entry}");
}

// Criterion 2: the gutter text of each line.

#[test]
fn each_line_s_gutter_has_the_short_id_author_and_date_of_its_commit() {
    let fixture = BlameFixture::new("blame-gutter");
    let mut session = Session::new();
    let file = fixture.repo.path("src/main.rs");
    blamed(&mut session, json!({ "path": file }));
    let text = doc_text(&mut session, &blame_id(&file));
    let alice = BlameFixture::short(&fixture.alice);
    let bob = BlameFixture::short(&fixture.bob);
    // The author column is as wide as the widest author, `Alice`; Bob's
    // date is the one in his own zone (+0900), as git blame shows it.
    let expected = [
        format!("{alice} Alice 2023-11-14 │ fn main() {{"),
        format!("{bob} Bob   2024-03-10 │     let x = 2;"),
        format!("{alice} Alice 2023-11-14 │     println!(\"{{x}}\");"),
        format!("{alice} Alice 2023-11-14 │ }}"),
    ];
    assert_eq!(text.lines().collect::<Vec<_>>(), expected, "{text}");
}

#[test]
fn a_line_edited_in_the_working_tree_but_not_committed_shows_not_committed_yet() {
    let fixture = BlameFixture::new("blame-uncommitted");
    let edited = "fn main() {\n    let x = 2;\n    println!(\"x = {x}\");\n}\n";
    fixture.repo.write("src/main.rs", edited.as_bytes());
    let mut session = Session::new();
    let file = fixture.repo.path("src/main.rs");
    let result = blamed(&mut session, json!({ "path": file }));
    assert_eq!(result["blocks"], 4, "{result}");
    let text = doc_text(&mut session, &blame_id(&file));
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 4, "{text}");
    assert!(
        lines[2].starts_with("00000000 Not Committed Yet "),
        "{text}"
    );
    assert!(
        lines[2].ends_with(" │     println!(\"x = {x}\");"),
        "{text}"
    );
    // The committed lines keep their commits, the author column now as
    // wide as `Not Committed Yet`.
    let alice = BlameFixture::short(&fixture.alice);
    assert_eq!(
        lines[0],
        format!("{alice} {:<17} 2023-11-14 │ fn main() {{", "Alice"),
        "{text}"
    );
}

// Criterion 3: the highlighting tokens land on the code, never on the
// gutter.

fn tokens_of(events: &Receiver<Event>, path: &str) -> Vec<(usize, usize, String)> {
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
    // A document highlighted twice publishes its tokens twice.
    tokens.sort();
    tokens.dedup();
    tokens
}

/// Highlights the current document and waits for the job.
fn highlight_current(session: &mut Session) {
    let handle = session
        .highlight(None, None)
        .unwrap_or_else(|e| panic!("highlight: {e:?}"));
    session
        .wait_job(&handle.job, Some(TIMEOUT))
        .unwrap_or_else(|e| panic!("highlight job: {e:?}"));
}

#[test]
fn the_blame_document_s_tokens_are_the_file_s_moved_onto_each_line_s_code() {
    let fixture = BlameFixture::new("blame-tokens");
    let file = fixture.repo.path("src/main.rs");
    let mut session = Session::new();
    let events = session.registry().bus().subscribe("doc.progressed");
    open(&mut session, &file);
    highlight_current(&mut session);
    let of_file = tokens_of(&events, &file);
    assert!(
        of_file.iter().any(|t| t.2 == "token.keyword"),
        "the file is highlighted: {of_file:?}"
    );

    blamed(&mut session, json!({ "path": file }));
    highlight_current(&mut session);
    let of_blame = tokens_of(&events, &blame_id(&file));
    let document = session.current_document().unwrap().into_owned();
    assert_eq!(document.path, blame_id(&file));

    // Each of the file's tokens, moved from its line's start in the file
    // to the start of the same line's code span.
    let line_starts: Vec<usize> = std::iter::once(0)
        .chain(MAIN_RS.match_indices('\n').map(|(i, _)| i + 1))
        .collect();
    let mut expected: Vec<(usize, usize, String)> = of_file
        .iter()
        .map(|(start, end, class)| {
            let line = line_starts.iter().rposition(|&s| s <= *start).unwrap();
            let code = document.blocks[line]
                .spans
                .last()
                .unwrap()
                .source
                .start
                .offset;
            let moved = code - line_starts[line];
            (start + moved, end + moved, class.clone())
        })
        .collect();
    expected.sort();
    assert_eq!(of_blame, expected);

    // And none touches a gutter span.
    for (start, end, class) in &of_blame {
        for block in &document.blocks {
            let gutter = &block.spans[..block.spans.len() - 1];
            for span in gutter {
                let (s, e) = (span.source.start.offset, span.source.end.offset);
                assert!(
                    *end <= s || *start >= e,
                    "{class} at {start}..{end} overlaps the gutter span {:?} at {s}..{e}",
                    span.class
                );
            }
        }
    }
}

// Criterion 4, on the document git.blame made: its gutter is drawn in
// its classes, its code in `text`.

/// The runs of `line`, adjacent runs of the same class joined.
fn classed(line: &codeless_layout::Line) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for run in &line.runs {
        match out.last_mut() {
            Some((class, text)) if *class == run.class => text.push_str(&run.text),
            _ => out.push((run.class.clone(), run.text.clone())),
        }
    }
    out
}

#[test]
fn a_blame_line_is_laid_out_in_the_gutter_classes_and_its_code_in_text() {
    let fixture = BlameFixture::new("blame-classes");
    let file = fixture.repo.path("src/main.rs");
    let mut session = Session::new();
    blamed(&mut session, json!({ "path": file }));
    let document = session.current_document().unwrap().into_owned();
    let laid = layout(&document, 200, &LayoutOptions::default(), Glyphs::Unicode);
    let alice = BlameFixture::short(&fixture.alice);
    let owned = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(c, t)| ((*c).to_owned(), (*t).to_owned()))
            .collect()
    };
    assert_eq!(
        classed(&laid.lines[0]),
        owned(&[
            ("blame.id", &format!("{alice} ")),
            ("blame.author", "Alice "),
            ("blame.date", "2023-11-14 "),
            ("rule", "│ "),
            ("text", "fn main() {"),
        ])
    );
}

// Criterion 5: `.git-blame-ignore-revs` at the root is used when it is
// there.

#[test]
fn without_an_ignore_file_the_reformatted_lines_blame_to_the_reformatting_commit() {
    let fixture = BlameFixture::new("blame-no-ignore");
    let file = fixture.repo.path("fmt.txt");
    let mut session = Session::new();
    let result = blamed(&mut session, json!({ "path": file }));
    assert_eq!(result["blocks"], FMT_AFTER.lines().count(), "{result}");
    let text = doc_text(&mut session, &blame_id(&file));
    let ids: Vec<&str> = text.lines().map(|l| &l[..8]).collect();
    let format = BlameFixture::short(&fixture.format);
    let alice = BlameFixture::short(&fixture.alice);
    assert_eq!(ids, [format, format, alice], "{text}");
}

#[test]
fn with_the_reformatting_commit_in_the_ignore_file_its_lines_blame_to_the_commit_before() {
    let fixture = BlameFixture::new("blame-ignore");
    fixture.ignore_format();
    let file = fixture.repo.path("fmt.txt");
    let mut session = Session::new();
    blamed(&mut session, json!({ "path": file }));
    let text = doc_text(&mut session, &blame_id(&file));
    let alice = BlameFixture::short(&fixture.alice);
    let expected = [
        format!("{alice} Alice 2023-11-14 │ alpha beta"),
        format!("{alice} Alice 2023-11-14 │ gamma delta"),
        format!("{alice} Alice 2023-11-14 │ keep"),
    ];
    assert_eq!(text.lines().collect::<Vec<_>>(), expected, "{text}");
}

#[test]
fn the_ignore_file_at_the_root_is_used_for_a_file_in_a_subdirectory() {
    let mut fixture = BlameFixture::new("blame-ignore-sub");
    // A reformatting of `src/main.rs` too, listed with the other.
    fixture
        .repo
        .write("src/main.rs", MAIN_RS.replace("    ", "\t").as_bytes());
    let tabs = fixture.repo.commit_as("Tabs", "Carol", "1740000000 +0000");
    let list = format!("{}\n{tabs}\n", fixture.format);
    fixture
        .repo
        .write(".git-blame-ignore-revs", list.as_bytes());
    let file = fixture.repo.path("src/main.rs");
    let mut session = Session::new();
    blamed(&mut session, json!({ "path": file }));
    let text = doc_text(&mut session, &blame_id(&file));
    let ids: Vec<&str> = text.lines().map(|l| &l[..8]).collect();
    let alice = BlameFixture::short(&fixture.alice);
    let bob = BlameFixture::short(&fixture.bob);
    assert_eq!(ids, [alice, bob, alice, alice], "{text}");
}

// Criterion 6: the errors.

#[test]
fn outside_a_repository_the_job_ends_1004_unavailable_not_a_repository() {
    let dir = fresh_dir("blame-outside");
    let file = dir.join("notes.txt");
    fs::write(&file, "one\n").unwrap();
    let mut session = Session::new();
    let handle = call(&mut session, "git.blame", json!({ "path": file }));
    assert_eq!(handle["state"], "running", "{handle}");
    let job = handle["job"].as_str().unwrap().to_owned();
    let error = session.wait_job(&job, Some(TIMEOUT)).unwrap_err();
    assert_eq!(error.code(), 1004, "{error:?}");
    assert_eq!(error.kind(), "git.unavailable", "{error:?}");
    assert_eq!(error.data("reason"), Some(&json!("not_a_repository")));
    let status = call(&mut session, "job.status", json!({ "job": job }));
    assert_eq!(status["state"], "error", "{status}");
    assert_eq!(status["error"]["code"], 1004, "{status}");
    assert_eq!(
        status["error"]["data"]["kind"], "git.unavailable",
        "{status}"
    );
    assert_eq!(
        status["error"]["data"]["reason"], "not_a_repository",
        "{status}"
    );
    let paths = open_paths(&mut session);
    assert!(paths.iter().all(|p| !p.starts_with("git:")), "{paths:?}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn an_untracked_file_in_a_repository_is_1001_not_tracked() {
    let fixture = BlameFixture::new("blame-untracked");
    fixture.repo.write("new.txt", b"fresh\n");
    let mut session = Session::new();
    let error = blame(&mut session, json!({"path": fixture.repo.path("new.txt")})).unwrap_err();
    assert_eq!(error.code(), 1001, "{error:?}");
    assert_eq!(error.kind(), "git.not_tracked", "{error:?}");
}

// Criterion 7: what is drawn never holds the raw ESC of an author's
// name; no `doc.opened` for a blame document.

#[test]
fn render_plain_of_a_blame_shows_an_esc_in_the_author_in_caret_form() {
    let fixture = BlameFixture::new("blame-esc-render");
    let file = fixture.repo.path("escape.txt");
    let mut session = Session::new();
    blamed(&mut session, json!({ "path": file }));
    let document = session.current_document().unwrap().into_owned();
    assert_eq!(document.path, blame_id(&file));
    let lines = render_plain(&document, 120, &LayoutOptions::default(), Glyphs::Unicode);
    let escape = BlameFixture::short(&fixture.escape);
    assert!(
        lines.iter().any(|l| l
            == &format!("{escape} Eve ^[[31mRed 2024-10-27 │ red ^[[31mALERT^[[0m done")),
        "{lines:#?}"
    );
    assert!(lines.iter().all(|l| !l.contains('\x1b')), "{lines:#?}");
}

#[test]
fn doc_text_of_a_blame_has_no_esc_byte() {
    let fixture = BlameFixture::new("blame-esc-text");
    let file = fixture.repo.path("escape.txt");
    let mut session = Session::new();
    blamed(&mut session, json!({ "path": file }));
    let result = call(&mut session, "doc.text", json!({ "path": blame_id(&file) }));
    let text = result["text"].as_str().unwrap();
    assert!(text.contains("Eve ^[[31mRed"), "{text}");
    assert!(!text.contains('\x1b'), "{text:?}");
}

#[test]
fn no_doc_opened_is_published_for_a_blame_document() {
    let fixture = BlameFixture::new("blame-opened");
    let file = fixture.repo.path("src/main.rs");
    let mut session = Session::new();
    open(&mut session, &file);
    let rx = session.registry().bus().subscribe("doc.opened");
    let result = blamed(&mut session, json!({}));
    assert_eq!(result["path"], blame_id(&file), "{result}");
    let paths: Vec<Value> = rx.try_iter().map(|e| e.data["path"].clone()).collect();
    assert_eq!(paths, Vec::<Value>::new());
}
