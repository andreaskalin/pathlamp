//! `git.diff` through the dispatcher, over fixture repositories built
//! with the real `git` (see `git_support`).
//!
//! A test inside the process cannot set `PATH` or `HOME`, so pathlamp's
//! git here reads whatever git configuration the reader has: these
//! tests assert only what no ordinary configuration changes (no `a/`
//! and `b/` prefixes, no exact `@@` line of a whole diff). A hostile
//! `~/.gitconfig`, the arguments git is given and `pathlamp run` are the
//! binary's tests (`crates/pathlamp/tests/git_diff.rs`); what is drawn
//! on the virtual client is the tui's (`crates/pathlamp-tui/tests/
//! git_diff.rs`).
//!
//! What every test expects of the document (the story's "Adjusted
//! 2026-12-07"): kind `diff`, id and path `git:diff:<absolute path>`,
//! one `line` block per diff line; a hunk line's spans are its marker
//! (`diff.added.marker`, `diff.removed.marker`, `diff.context.marker`)
//! and its code (`diff.added`, `diff.removed`, `diff.context`); any
//! other line is one `diff.meta` span, an `@@` line one `diff.hunk`
//! span.

#![cfg(unix)]

mod git_support;

use std::fs;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use git_support::{ESCAPE_LINE, Repo, fresh_dir};
use pathlamp_command::Event;
use pathlamp_core::Session;
use pathlamp_core::command::Error;
use pathlamp_layout::{Glyphs, LayoutOptions, render_plain};
use pathlamp_model::{Document, DocumentKind};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// `git.diff` with `params`, and the outcome of its job: an error at
/// dispatch, or the job's.
fn diff(session: &mut Session, params: Value) -> Result<Value, Error> {
    let handle = session.dispatch("git.diff", params)?;
    assert_eq!(handle["state"], "running", "{handle}");
    let job = handle["job"]
        .as_str()
        .unwrap_or_else(|| panic!("{handle}"))
        .to_owned();
    session.wait_job(&job, Some(TIMEOUT))
}

/// `git.diff` with `params`, which must succeed; its job's result.
fn diffed(session: &mut Session, params: Value) -> Value {
    diff(session, params.clone()).unwrap_or_else(|e| panic!("git.diff {params}: {e:?}"))
}

/// The id a diff of the file `path` has.
fn diff_id(path: &str) -> String {
    format!("git:diff:{path}")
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

/// The current document, which must be the diff of `path`.
fn current_diff(session: &Session, path: &str) -> Arc<Document> {
    let document = session.current_document().unwrap();
    assert_eq!(document.path, diff_id(path));
    assert_eq!(document.kind, DocumentKind::Diff);
    document
}

/// Each line of `document`: its text and its spans as (text, class).
fn lines(document: &Document) -> Vec<(String, Vec<(String, String)>)> {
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

/// The class of each line's last span: a hunk line's code class, or
/// `diff.meta` or `diff.hunk`.
fn classes(document: &Document) -> Vec<String> {
    lines(document)
        .into_iter()
        .map(|(_, spans)| spans.last().map(|s| s.1.clone()).unwrap_or_default())
        .collect()
}

fn count(document: &Document, class: &str) -> usize {
    classes(document).iter().filter(|c| *c == class).count()
}

/// The code of every hunk line whose code is classed `class`, in order.
fn code(document: &Document, class: &str) -> Vec<String> {
    lines(document)
        .into_iter()
        .filter_map(|(_, spans)| {
            (spans.len() == 2 && spans[1].1 == class).then(|| spans[1].0.clone())
        })
        .collect()
}

/// The texts of the `diff.hunk` lines, in order.
fn hunk_lines(document: &Document) -> Vec<String> {
    lines(document)
        .into_iter()
        .filter(|(_, spans)| spans.len() == 1 && spans[0].1 == "diff.hunk")
        .map(|(line, _)| line)
        .collect()
}

/// The old start, old length, new start and new length an `@@` line
/// says.
fn hunk_range(line: &str) -> (usize, usize, usize, usize) {
    let numbers = |side: &str| -> (usize, usize) {
        let (start, len) = side.split_once(',').unwrap_or((side, "1"));
        (start.parse().unwrap(), len.parse().unwrap())
    };
    let rest = line
        .strip_prefix("@@ -")
        .unwrap_or_else(|| panic!("{line}"));
    let (old, rest) = rest.split_once(" +").unwrap();
    let (new, _) = rest.split_once(" @@").unwrap();
    let (a, b) = numbers(old);
    let (c, d) = numbers(new);
    (a, b, c, d)
}

/// A repository with `notes.txt` (`one` to `four`) committed.
fn notes_repo(name: &str) -> Repo {
    let mut repo = Repo::new(name);
    repo.write("notes.txt", b"one\ntwo\nthree\nfour\n");
    repo.write("keep.txt", b"keep\n");
    repo.commit("Add notes");
    repo
}

/// [`notes_repo`] with `two` changed to `2` in the work tree: one hunk,
/// one removed and one added line, three of context.
fn one_change(name: &str) -> Repo {
    let repo = notes_repo(name);
    repo.write("notes.txt", b"one\n2\nthree\nfour\n");
    repo
}

// Criterion 1: the info of a `diff` document `git:diff:<absolute path>`,
// current afterwards, one `diff.hunk` block, the added and removed lines
// classed; without `path` the current document; on a diff document its
// file again.

#[test]
fn git_diff_is_a_job_that_returns_a_running_handle() {
    let repo = one_change("diff-handle");
    let mut session = Session::new();
    let handle = call(
        &mut session,
        "git.diff",
        json!({"path": repo.path("notes.txt")}),
    );
    assert_eq!(handle["state"], "running", "{handle}");
    let job = handle["job"].as_str().unwrap().to_owned();
    session.wait_job(&job, Some(TIMEOUT)).unwrap();
}

#[test]
fn the_result_is_the_info_of_a_diff_document_and_it_is_current() {
    let repo = one_change("diff-info");
    let file = repo.path("notes.txt");
    let mut session = Session::new();
    let result = diffed(&mut session, json!({ "path": file }));
    assert_eq!(result["path"], diff_id(&file), "{result}");
    assert_eq!(result["kind"], "diff", "{result}");
    assert!(result["revision"].is_u64(), "{result}");
    assert_ne!(result.get("truncated"), Some(&json!(true)), "{result}");
    assert_eq!(result.get("old_path"), None, "{result}");
    assert_eq!(current_path(&mut session), diff_id(&file));
    assert_eq!(call(&mut session, "doc.info", json!({}))["kind"], "diff");
    let document = current_diff(&session, &file);
    assert_eq!(result["blocks"], document.blocks.len(), "{result}");
    assert_eq!(
        document.blocks.len(),
        document.text.text().lines().count(),
        "a block per diff line"
    );
}

#[test]
fn a_single_hunk_change_has_one_hunk_block_and_its_lines_classed() {
    let repo = one_change("diff-classes");
    let file = repo.path("notes.txt");
    let mut session = Session::new();
    diffed(&mut session, json!({ "path": file }));
    let document = current_diff(&session, &file);
    assert_eq!(count(&document, "diff.hunk"), 1);
    assert_eq!(code(&document, "diff.removed"), ["two"]);
    assert_eq!(code(&document, "diff.added"), ["2"]);
    assert_eq!(code(&document, "diff.context"), ["one", "three", "four"]);
    let pair = |t: &str, c: &str| (t.to_owned(), c.to_owned());
    let all = lines(&document);
    let spans_of = |line: &str| {
        all.iter()
            .find(|(l, _)| l == line)
            .unwrap_or_else(|| panic!("no line {line:?} in {all:#?}"))
            .1
            .clone()
    };
    assert_eq!(
        spans_of("-two"),
        [
            pair("-", "diff.removed.marker"),
            pair("two", "diff.removed")
        ]
    );
    assert_eq!(
        spans_of("+2"),
        [pair("+", "diff.added.marker"), pair("2", "diff.added")]
    );
    assert_eq!(
        spans_of(" one"),
        [
            pair(" ", "diff.context.marker"),
            pair("one", "diff.context")
        ]
    );
    // Every other line is a header line, one `diff.meta` span; the
    // first is git's `diff --git`.
    for (line, spans) in &all {
        if spans.len() == 1 {
            assert!(
                spans[0].1 == "diff.meta" || spans[0].1 == "diff.hunk",
                "{line:?}: {spans:?}"
            );
            assert_eq!(&spans[0].0, line);
        } else {
            assert_eq!(spans.len(), 2, "{line:?}: {spans:?}");
        }
    }
    assert!(all[0].0.starts_with("diff --git "), "{all:#?}");
    assert_eq!(all[0].1[0].1, "diff.meta");
}

#[test]
fn the_text_is_git_s_unified_diff() {
    let repo = one_change("diff-text");
    let file = repo.path("notes.txt");
    let mut session = Session::new();
    diffed(&mut session, json!({ "path": file }));
    let text = doc_text(&mut session, &diff_id(&file));
    let body: Vec<&str> = text.lines().skip_while(|l| !l.starts_with("@@ ")).collect();
    assert!(body[0].starts_with("@@ -1,"), "{text}");
    assert_eq!(
        body[1..],
        [" one", "-two", "+2", " three", " four"],
        "{text}"
    );
}

#[test]
fn without_a_path_it_diffs_the_current_document_which_stays_open() {
    let repo = one_change("diff-current");
    let file = repo.path("notes.txt");
    let mut session = Session::new();
    open(&mut session, &file);
    let result = diffed(&mut session, json!({}));
    assert_eq!(result["path"], diff_id(&file), "{result}");
    assert_eq!(current_path(&mut session), diff_id(&file));
    let paths = open_paths(&mut session);
    assert!(paths.contains(&file), "the file's own document: {paths:?}");
    assert!(paths.contains(&diff_id(&file)), "{paths:?}");
}

#[test]
fn without_a_path_on_a_diff_document_it_diffs_that_file_again_and_replaces_it() {
    let repo = one_change("diff-again-current");
    let file = repo.path("notes.txt");
    let mut session = Session::new();
    open(&mut session, &file);
    diffed(&mut session, json!({}));
    assert_eq!(code(&current_diff(&session, &file), "diff.added"), ["2"]);
    // The agent writes more.
    repo.write("notes.txt", b"one\n2\nthree\nfour\nfive\n");
    let result = diffed(&mut session, json!({}));
    assert_eq!(result["path"], diff_id(&file), "{result}");
    let document = current_diff(&session, &file);
    assert_eq!(code(&document, "diff.added"), ["2", "five"]);
    let paths = open_paths(&mut session);
    let id = diff_id(&file);
    assert_eq!(paths.iter().filter(|p| **p == id).count(), 1, "{paths:?}");
}

#[test]
fn diffing_the_same_file_again_replaces_the_earlier_diff() {
    let repo = one_change("diff-again");
    let file = repo.path("notes.txt");
    let mut session = Session::new();
    diffed(&mut session, json!({ "path": file }));
    diffed(&mut session, json!({ "path": file }));
    let paths = open_paths(&mut session);
    let id = diff_id(&file);
    assert_eq!(paths.iter().filter(|p| **p == id).count(), 1, "{paths:?}");
}

#[test]
fn without_a_path_and_with_nothing_open_it_is_1001_no_current() {
    let mut session = Session::new();
    let error = diff(&mut session, json!({})).unwrap_err();
    assert_eq!(error.code(), 1001, "{error:?}");
    assert_eq!(error.kind(), "doc.no_current", "{error:?}");
}

#[test]
fn standard_input_and_a_directory_are_1003_not_a_file() {
    let repo = one_change("diff-not-file");
    std::fs::create_dir_all(repo.root().join("sub")).unwrap();
    let mut session = Session::new();
    for path in ["-".to_owned(), repo.path("sub")] {
        let error = diff(&mut session, json!({ "path": path })).unwrap_err();
        assert_eq!(error.code(), 1003, "{path}: {error:?}");
        assert_eq!(error.kind(), "doc.not_a_file", "{path}: {error:?}");
    }
}

#[test]
fn without_a_path_on_another_generated_document_it_is_1003_not_a_file() {
    let repo = one_change("diff-generated");
    let file = repo.path("notes.txt");
    let mut session = Session::new();
    open(&mut session, &file);
    // A blame, whose id starts with `git:` too, and the change list.
    let handle = call(&mut session, "git.blame", json!({}));
    let job = handle["job"].as_str().unwrap().to_owned();
    session.wait_job(&job, Some(TIMEOUT)).unwrap();
    assert_eq!(current_path(&mut session), format!("git:blame:{file}"));
    let error = diff(&mut session, json!({})).unwrap_err();
    assert_eq!(error.code(), 1003, "{error:?}");
    assert_eq!(error.kind(), "doc.not_a_file", "{error:?}");

    let handle = call(&mut session, "git.status", json!({}));
    let job = handle["job"].as_str().unwrap().to_owned();
    session.wait_job(&job, Some(TIMEOUT)).unwrap();
    assert_eq!(current_path(&mut session), "results:git.status");
    let error = diff(&mut session, json!({})).unwrap_err();
    assert_eq!(error.code(), 1003, "{error:?}");
    assert_eq!(error.kind(), "doc.not_a_file", "{error:?}");
}

#[test]
fn doc_reload_on_a_diff_document_is_1003_not_a_file() {
    let repo = one_change("diff-reload");
    let file = repo.path("notes.txt");
    let mut session = Session::new();
    diffed(&mut session, json!({ "path": file }));
    let error = session.dispatch("doc.reload", json!({})).unwrap_err();
    assert_eq!(error.code(), 1003, "{error:?}");
    assert_eq!(error.kind(), "doc.not_a_file", "{error:?}");
    assert_eq!(current_path(&mut session), diff_id(&file));
}

#[test]
fn git_diff_is_listed_in_discovery_with_an_optional_path() {
    let mut session = Session::new();
    let document = call(&mut session, "rpc.discover", json!({}));
    let entry = document["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "git.diff")
        .cloned()
        .unwrap_or_else(|| panic!("no git.diff in discovery"));
    let schema = &entry["x-params-schema"];
    assert!(schema["properties"].get("path").is_some(), "{entry}");
    let required = schema["required"].as_array().cloned().unwrap_or_default();
    assert!(!required.contains(&json!("path")), "{entry}");
}

#[test]
fn outside_a_repository_the_job_ends_1004_unavailable_not_a_repository() {
    let (_dir, dir) = fresh_dir("diff-outside");
    let file = dir.join("notes.txt");
    fs::write(&file, "one\n").unwrap();
    let mut session = Session::new();
    let error = diff(&mut session, json!({ "path": file })).unwrap_err();
    assert_eq!(error.code(), 1004, "{error:?}");
    assert_eq!(error.kind(), "git.unavailable", "{error:?}");
    assert_eq!(error.data("reason"), Some(&json!("not_a_repository")));
    let paths = open_paths(&mut session);
    assert!(paths.iter().all(|p| !p.starts_with("git:")), "{paths:?}");
}

#[test]
fn a_file_that_does_not_exist_and_that_git_has_no_change_for_is_the_error_a_read_gives() {
    let mut repo = Repo::new("diff-no-such-file");
    repo.write("keep.txt", b"keep\n");
    repo.commit("Add keep");
    let file = repo.path("no-such-file.txt");
    let mut session = Session::new();
    let error = diff(&mut session, json!({ "path": file })).unwrap_err();
    let read = session
        .dispatch("doc.open", json!({ "path": file }))
        .unwrap_err();
    assert_eq!(error.code(), read.code(), "{error:?} against {read:?}");
    assert_eq!(error.kind(), read.kind(), "{error:?} against {read:?}");
    let paths = open_paths(&mut session);
    assert!(paths.iter().all(|p| !p.starts_with("git:")), "{paths:?}");
}

// Criterion 2: the tokens of the added and context lines' code are the
// file's own; none on a removed line, a marker, an `@@` line or a
// header line.

/// `src/main.rs` as committed.
const MAIN_BEFORE: &str = "fn main() {\n    let x = 1; // one\n    println!(\"{x}\");\n}\n";

/// `src/main.rs` in the work tree: line 2 changed. The diff is one hunk
/// over the whole file, so the hunk's new side is the whole new file.
const MAIN_AFTER: &str = "fn main() {\n    let x = \"two\";\n    println!(\"{x}\");\n}\n";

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

/// For each added or context line of `document`: its block's index and
/// its line in the new file (1-based), counted from its hunk's `@@`.
fn new_lines(document: &Document) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut next = 0;
    for (i, (line, spans)) in lines(document).into_iter().enumerate() {
        match spans.last().map(|s| s.1.as_str()) {
            Some("diff.hunk") => next = hunk_range(&line).2,
            Some("diff.added" | "diff.context") => {
                out.push((i, next));
                next += 1;
            }
            _ => {}
        }
    }
    out
}

#[test]
fn the_diff_s_tokens_are_the_file_s_on_the_added_and_context_lines_and_nowhere_else() {
    let mut repo = Repo::new("diff-tokens");
    repo.write("src/main.rs", MAIN_BEFORE.as_bytes());
    repo.commit("Add main");
    repo.write("src/main.rs", MAIN_AFTER.as_bytes());
    let file = repo.path("src/main.rs");
    let mut session = Session::new();
    let events = session.registry().bus().subscribe("doc.progressed");
    open(&mut session, &file);
    highlight_current(&mut session);
    let of_file = tokens_of(&events, &file);
    assert!(
        of_file.iter().any(|t| t.2 == "token.keyword"),
        "the file is highlighted: {of_file:?}"
    );
    assert!(
        of_file.iter().any(|t| t.2 == "token.string"),
        "the added line has a string: {of_file:?}"
    );

    diffed(&mut session, json!({ "path": file }));
    highlight_current(&mut session);
    let of_diff = tokens_of(&events, &diff_id(&file));
    let document = current_diff(&session, &file);

    // Each of the file's tokens, moved from its line's start in the
    // file to the start of the same line's code span in the diff.
    let line_starts: Vec<usize> = std::iter::once(0)
        .chain(MAIN_AFTER.match_indices('\n').map(|(i, _)| i + 1))
        .collect();
    let shown = new_lines(&document);
    assert_eq!(
        shown.iter().map(|(_, n)| *n).collect::<Vec<_>>(),
        [1, 2, 3, 4],
        "the hunk shows the whole new file"
    );
    let mut expected: Vec<(usize, usize, String)> = of_file
        .iter()
        .map(|(start, end, class)| {
            let line = line_starts.iter().rposition(|&s| s <= *start).unwrap() + 1;
            let (block, _) = shown.iter().find(|(_, n)| *n == line).unwrap();
            let code = document.blocks[*block]
                .spans
                .last()
                .unwrap()
                .source
                .start
                .offset;
            let moved = code - line_starts[line - 1];
            (start + moved, end + moved, class.clone())
        })
        .collect();
    expected.sort();
    assert_eq!(of_diff, expected);

    // And every token is inside an added or context line's code span:
    // none on a removed line, a marker, an `@@` line or a header line.
    let code_spans: Vec<(usize, usize)> = shown
        .iter()
        .map(|(block, _)| {
            let code = document.blocks[*block].spans.last().unwrap();
            (code.source.start.offset, code.source.end.offset)
        })
        .collect();
    for (start, end, class) in &of_diff {
        assert!(
            code_spans.iter().any(|(s, e)| s <= start && end <= e),
            "{class} at {start}..{end} is outside every added or context line's code"
        );
    }
}

// Criterion 3: one `diff.hunk` block per hunk, in file order.

#[test]
fn a_multi_hunk_change_has_a_hunk_block_per_hunk_in_file_order() {
    let mut repo = Repo::new("diff-hunks");
    let before: String = (1..=30).map(|n| format!("line {n}\n")).collect();
    repo.write("long.txt", before.as_bytes());
    repo.commit("Add long");
    let after = before
        .replace("line 2\n", "line two\n")
        .replace("line 27\n", "line twenty-seven\n");
    repo.write("long.txt", after.as_bytes());
    let file = repo.path("long.txt");
    let mut session = Session::new();
    diffed(&mut session, json!({ "path": file }));
    let document = current_diff(&session, &file);
    let hunks = hunk_lines(&document);
    assert_eq!(hunks.len(), 2, "{hunks:?}");
    let ranges: Vec<_> = hunks.iter().map(|h| hunk_range(h)).collect();
    let covers = |(start, len): (usize, usize), line: usize| start <= line && line < start + len;
    assert!(covers((ranges[0].2, ranges[0].3), 2), "{hunks:?}");
    assert!(covers((ranges[1].2, ranges[1].3), 27), "{hunks:?}");
    assert_eq!(code(&document, "diff.removed"), ["line 2", "line 27"]);
    assert_eq!(
        code(&document, "diff.added"),
        ["line two", "line twenty-seven"]
    );
    // In file order: the first hunk's lines come before the second's.
    let all = lines(&document);
    let at = |text: &str| all.iter().position(|(l, _)| l == text).unwrap();
    assert!(at(&hunks[0]) < at("+line two"));
    assert!(at("+line two") < at(&hunks[1]));
    assert!(at(&hunks[1]) < at("+line twenty-seven"));
}

// Criterion 4: binary, unchanged, staged, untracked, renamed, deleted,
// and a repository with no commit.

#[test]
fn a_binary_file_is_its_binary_line_and_no_hunk_not_an_error() {
    let mut repo = Repo::new("diff-binary");
    repo.write("b.bin", b"x\0y\n");
    repo.commit("Add binary");
    repo.write("b.bin", b"x\0z\n");
    let file = repo.path("b.bin");
    let mut session = Session::new();
    let result = diffed(&mut session, json!({ "path": file }));
    assert_eq!(result["kind"], "diff", "{result}");
    let document = current_diff(&session, &file);
    let all = lines(&document);
    let binary: Vec<_> = all
        .iter()
        .filter(|(l, _)| l.starts_with("Binary files ") && l.ends_with(" differ"))
        .collect();
    assert_eq!(binary.len(), 1, "{all:#?}");
    assert_eq!(binary[0].1.len(), 1, "{all:#?}");
    assert_eq!(binary[0].1[0].1, "diff.meta", "{all:#?}");
    assert_eq!(count(&document, "diff.hunk"), 0, "{all:#?}");
    assert!(
        classes(&document).iter().all(|c| c == "diff.meta"),
        "{all:#?}"
    );
}

#[test]
fn an_unchanged_file_is_the_one_notice_line_no_changes() {
    let repo = notes_repo("diff-unchanged");
    let file = repo.path("notes.txt");
    let mut session = Session::new();
    let result = diffed(&mut session, json!({ "path": file }));
    assert_eq!(result["path"], diff_id(&file), "{result}");
    assert_eq!(result["kind"], "diff", "{result}");
    assert_eq!(result["blocks"], 1, "{result}");
    let text = doc_text(&mut session, &diff_id(&file));
    assert_eq!(text.trim_end_matches('\n'), "no changes", "{text:?}");
    let document = current_diff(&session, &file);
    assert_eq!(count(&document, "diff.hunk"), 0);
}

#[test]
fn a_staged_change_is_shown_since_head_is_the_base() {
    let repo = one_change("diff-staged");
    repo.git(&["add", "notes.txt"]);
    let file = repo.path("notes.txt");
    let mut session = Session::new();
    diffed(&mut session, json!({ "path": file }));
    let document = current_diff(&session, &file);
    assert_eq!(count(&document, "diff.hunk"), 1);
    assert_eq!(code(&document, "diff.removed"), ["two"]);
    assert_eq!(code(&document, "diff.added"), ["2"]);
}

#[test]
fn a_change_partly_staged_is_shown_whole() {
    let repo = one_change("diff-staged-more");
    repo.git(&["add", "notes.txt"]);
    repo.write("notes.txt", b"one\n2\nthree\nfour\nfive\n");
    let file = repo.path("notes.txt");
    let mut session = Session::new();
    diffed(&mut session, json!({ "path": file }));
    let document = current_diff(&session, &file);
    assert_eq!(code(&document, "diff.added"), ["2", "five"]);
}

#[test]
fn an_untracked_file_is_one_hunk_of_added_lines() {
    let repo = notes_repo("diff-untracked");
    repo.write("fresh.txt", b"alpha\n\nbeta\n");
    let file = repo.path("fresh.txt");
    let mut session = Session::new();
    let result = diffed(&mut session, json!({ "path": file }));
    assert_eq!(result["path"], diff_id(&file), "{result}");
    assert_eq!(result["kind"], "diff", "{result}");
    assert_eq!(result.get("old_path"), None, "{result}");
    let document = current_diff(&session, &file);
    assert_eq!(count(&document, "diff.hunk"), 1);
    assert_eq!(code(&document, "diff.added"), ["alpha", "", "beta"]);
    assert_eq!(count(&document, "diff.removed"), 0);
    assert_eq!(count(&document, "diff.context"), 0);
    let hunks = hunk_lines(&document);
    assert_eq!(hunk_range(&hunks[0]), (0, 0, 1, 3), "{hunks:?}");
}

/// A repository with `old.rs`, ten lines, committed; then `git mv
/// old.rs new.rs` and its fifth line edited.
fn renamed(name: &str) -> Repo {
    let mut repo = Repo::new(name);
    let before: String = (1..=10).map(|n| format!("fn f{n}() {{}}\n")).collect();
    repo.write("old.rs", before.as_bytes());
    repo.commit("Add old");
    repo.git(&["mv", "old.rs", "new.rs"]);
    repo.write(
        "new.rs",
        before.replace("fn f5() {}", "fn five() {}").as_bytes(),
    );
    repo
}

#[test]
fn a_renamed_file_s_result_carries_its_old_path() {
    let repo = renamed("diff-rename-old");
    let file = repo.path("new.rs");
    let mut session = Session::new();
    let result = diffed(&mut session, json!({ "path": file }));
    assert_eq!(result["path"], diff_id(&file), "{result}");
    assert_eq!(result["old_path"], repo.path("old.rs"), "{result}");
}

#[test]
fn a_renamed_file_shows_the_rename_header_and_a_hunk_of_the_edited_line_only() {
    let repo = renamed("diff-rename");
    let file = repo.path("new.rs");
    let mut session = Session::new();
    diffed(&mut session, json!({ "path": file }));
    let document = current_diff(&session, &file);
    let all = lines(&document);
    for header in ["rename from old.rs", "rename to new.rs"] {
        let found = all
            .iter()
            .find(|(l, _)| l == header)
            .unwrap_or_else(|| panic!("no {header:?} in {all:#?}"));
        assert_eq!(found.1, [(header.to_owned(), "diff.meta".to_owned())]);
    }
    assert_eq!(count(&document, "diff.hunk"), 1, "{all:#?}");
    assert_eq!(code(&document, "diff.removed"), ["fn f5() {}"]);
    assert_eq!(code(&document, "diff.added"), ["fn five() {}"]);
}

#[test]
fn a_deleted_file_is_one_hunk_of_removed_lines() {
    let mut repo = Repo::new("diff-deleted");
    repo.write("gone.txt", b"first\nsecond\n");
    repo.write("keep.txt", b"keep\n");
    repo.commit("Add gone");
    fs::remove_file(repo.root().join("gone.txt")).unwrap();
    let file = repo.path("gone.txt");
    let mut session = Session::new();
    let result = diffed(&mut session, json!({ "path": file }));
    assert_eq!(result["path"], diff_id(&file), "{result}");
    let document = current_diff(&session, &file);
    assert_eq!(count(&document, "diff.hunk"), 1);
    assert_eq!(code(&document, "diff.removed"), ["first", "second"]);
    assert_eq!(count(&document, "diff.added"), 0);
    assert_eq!(count(&document, "diff.context"), 0);
}

#[test]
fn a_file_deleted_with_git_rm_is_one_hunk_of_removed_lines() {
    let mut repo = Repo::new("diff-git-rm");
    repo.write("gone.txt", b"first\nsecond\n");
    repo.write("keep.txt", b"keep\n");
    repo.commit("Add gone");
    repo.git(&["rm", "-q", "gone.txt"]);
    let file = repo.path("gone.txt");
    let mut session = Session::new();
    diffed(&mut session, json!({ "path": file }));
    let document = current_diff(&session, &file);
    assert_eq!(code(&document, "diff.removed"), ["first", "second"]);
}

#[test]
fn in_a_repository_with_no_commit_a_file_is_one_hunk_of_added_lines() {
    let repo = Repo::new("diff-unborn");
    repo.write("staged.txt", b"one\ntwo\n");
    repo.git(&["add", "staged.txt"]);
    repo.write("loose.txt", b"loose\n");
    let mut session = Session::new();
    for (name, expected) in [
        ("staged.txt", vec!["one", "two"]),
        ("loose.txt", vec!["loose"]),
    ] {
        let file = repo.path(name);
        let result = diffed(&mut session, json!({ "path": file }));
        assert_eq!(result["path"], diff_id(&file), "{result}");
        let document = current_diff(&session, &file);
        assert_eq!(count(&document, "diff.hunk"), 1, "{name}");
        assert_eq!(code(&document, "diff.added"), expected, "{name}");
        assert_eq!(count(&document, "diff.removed"), 0, "{name}");
    }
}

// Criterion 5: an added line with a raw ESC byte is drawn and given in
// caret form, never as the byte.

#[test]
fn render_plain_of_the_diff_shows_an_esc_in_an_added_line_in_caret_form() {
    let repo = notes_repo("diff-esc-render");
    let mut text = b"one\ntwo\nthree\nfour\n".to_vec();
    text.extend_from_slice(ESCAPE_LINE);
    repo.write("notes.txt", &text);
    let file = repo.path("notes.txt");
    let mut session = Session::new();
    diffed(&mut session, json!({ "path": file }));
    let document = current_diff(&session, &file);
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
fn doc_text_of_the_diff_gives_the_caret_form_and_its_json_has_no_esc_byte() {
    let repo = notes_repo("diff-esc-text");
    let mut text = b"one\ntwo\nthree\nfour\n".to_vec();
    text.extend_from_slice(ESCAPE_LINE);
    repo.write("notes.txt", &text);
    let file = repo.path("notes.txt");
    let mut session = Session::new();
    let result = diffed(&mut session, json!({ "path": file }));
    assert!(!serde_json::to_vec(&result).unwrap().contains(&0x1b));
    let result = call(&mut session, "doc.text", json!({ "path": diff_id(&file) }));
    let text = result["text"].as_str().unwrap();
    assert!(
        text.lines().any(|l| l == "+red ^[[31mALERT^[[0m done"),
        "{text}"
    );
    assert!(!text.contains('\x1b'), "{text:?}");
    let wire = serde_json::to_vec(&result).unwrap();
    assert!(!wire.contains(&0x1b));
}

#[test]
fn an_untracked_file_with_an_esc_is_drawn_in_caret_form_too() {
    let repo = notes_repo("diff-esc-untracked");
    repo.write("escape.txt", ESCAPE_LINE);
    let file = repo.path("escape.txt");
    let mut session = Session::new();
    diffed(&mut session, json!({ "path": file }));
    let document = current_diff(&session, &file);
    let lines = render_plain(&document, 80, &LayoutOptions::default(), Glyphs::Unicode);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("+red ^[[31mALERT^[[0m done")),
        "{lines:#?}"
    );
    assert!(lines.iter().all(|l| !l.contains('\x1b')), "{lines:#?}");
    let text = doc_text(&mut session, &diff_id(&file));
    assert!(!text.contains('\x1b'), "{text:?}");
}
