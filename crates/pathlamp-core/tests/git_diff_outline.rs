//! `doc.outline` of a `diff` document (git 2, hunk-navigation): the
//! hunks are its headings, so that the contents pane lists them and
//! `view.goto` steps between them.
//!
//! * In a diff of one file (every `git.diff`), each `@@` line is a
//!   level-1 heading: its `text` is the `@@` line, its location that
//!   line in the diff document, and it has no `kind`.
//! * In a diff of more than one file (`git.show` of a commit that
//!   changes several), each file's `diff --git` line is a level-1
//!   heading whose text is the file's path, and its `@@` lines are
//!   level-2 headings under it.
//! * A heading's `slug` is its text slugged as a markdown heading's is,
//!   unique by the same `-1`, `-2` suffixes: the slugs of a markdown
//!   document whose headings are the same texts at the same levels.
//!
//! The fixture repositories are built with the real `git` (see
//! `git_support`). A test inside the process cannot set `PATH` or
//! `HOME`, so pathlamp's git reads the reader's git configuration: the
//! `@@` lines are taken from the diff document itself, never written
//! out here, and the changes are far enough apart that no ordinary
//! context setting joins two hunks.

#![cfg(unix)]

mod git_support;

use std::sync::Arc;
use std::time::Duration;

use git_support::Repo;
use pathlamp_core::Session;
use pathlamp_core::command::Error;
use pathlamp_model::{Document, DocumentKind};
use pathlamp_text::TextStore;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// Runs the job `method` starts with `params` to its end; its result.
fn run_job(session: &mut Session, method: &str, params: Value) -> Value {
    job_outcome(session, method, params.clone())
        .unwrap_or_else(|e| panic!("{method} {params}: {e:?}"))
}

/// The outcome of the job `method` starts: an error at dispatch, or
/// the job's.
fn job_outcome(session: &mut Session, method: &str, params: Value) -> Result<Value, Error> {
    let handle = session.dispatch(method, params)?;
    let job = handle["job"]
        .as_str()
        .unwrap_or_else(|| panic!("{handle}"))
        .to_owned();
    session.wait_job(&job, Some(TIMEOUT))
}

/// `long.txt`, 60 lines `line 1` to `line 60`.
fn long_text() -> String {
    (1..=60).map(|n| format!("line {n}\n")).collect()
}

/// A repository with [`long_text`] committed as `long.txt`, then lines
/// 5, 30 and 55 changed in the work tree: three hunks, far apart.
fn three_hunks(name: &str) -> Repo {
    let mut repo = Repo::new(name);
    repo.write("long.txt", long_text().as_bytes());
    repo.commit("Add long");
    let changed = long_text()
        .replace("line 5\n", "line five\n")
        .replace("line 30\n", "line thirty\n")
        .replace("line 55\n", "line fifty-five\n");
    repo.write("long.txt", changed.as_bytes());
    repo
}

/// A repository whose `HEAD` commit changes two files: `a.txt` (lines
/// 3 and 35, two hunks) and `docs/b.txt` (line 3, one hunk). Both
/// files are 40 lines `line 1` to `line 40` before it, so the first
/// hunk of each has the same `@@` line.
fn two_files(name: &str) -> Repo {
    let mut repo = Repo::new(name);
    let text: String = (1..=40).map(|n| format!("line {n}\n")).collect();
    repo.write("a.txt", text.as_bytes());
    repo.write("docs/b.txt", text.as_bytes());
    repo.commit("Add two files");
    let a = text
        .replace("line 3\n", "line three\n")
        .replace("line 35\n", "line thirty-five\n");
    repo.write("a.txt", a.as_bytes());
    repo.write(
        "docs/b.txt",
        text.replace("line 3\n", "line three\n").as_bytes(),
    );
    repo.commit("Change two files");
    repo
}

/// `git.diff` of `file`; the diff document, current afterwards.
fn diffed(session: &mut Session, file: &str) -> Arc<Document> {
    run_job(session, "git.diff", json!({ "path": file }));
    let document = session.current_document().unwrap();
    assert_eq!(document.path, format!("git:diff:{file}"));
    assert_eq!(document.kind, DocumentKind::Diff);
    document
}

/// `git.show id=HEAD` in the repository of `repo`'s `a.txt`; the
/// diff document, current afterwards.
fn shown(session: &mut Session, repo: &Repo) -> Arc<Document> {
    call(session, "doc.open", json!({ "path": repo.path("a.txt") }));
    run_job(session, "git.show", json!({ "id": "HEAD" }));
    let document = session.current_document().unwrap();
    assert_eq!(document.path, "git:show:HEAD");
    assert_eq!(document.kind, DocumentKind::Diff);
    document
}

/// `doc.outline` of the current document: its headings, after checking
/// that it is complete.
fn outline(session: &mut Session) -> Vec<Value> {
    let outline = call(session, "doc.outline", json!({}));
    assert_eq!(outline["complete"], true, "{outline}");
    outline["headings"].as_array().unwrap().clone()
}

/// A line of the diff document: its text and where its block starts.
struct DiffLine {
    text: String,
    start: Value,
}

/// The lines of `document` whose only span is classed `class` (`diff.hunk`
/// for the `@@` lines), in order.
fn lines_classed(document: &Document, class: &str) -> Vec<DiffLine> {
    let text = document.text.text();
    document
        .blocks
        .iter()
        .filter(|block| block.spans.len() == 1 && block.spans[0].class.as_deref() == Some(class))
        .map(|block| DiffLine {
            text: text[block.source.start.offset..block.source.end.offset].to_owned(),
            start: serde_json::to_value(block.source.start).unwrap(),
        })
        .collect()
}

/// The `diff --git` lines of `document`, in order.
fn file_lines(document: &Document) -> Vec<DiffLine> {
    lines_classed(document, "diff.meta")
        .into_iter()
        .filter(|line| line.text.starts_with("diff --git "))
        .collect()
}

/// What a heading is expected to be: its level, its text and its
/// location's position.
fn expected(level: u64, line: &DiffLine) -> (u64, String, Value) {
    (level, line.text.clone(), line.start.clone())
}

/// Each heading's level, text and location's position.
fn described(headings: &[Value]) -> Vec<(u64, String, Value)> {
    headings
        .iter()
        .map(|h| {
            (
                h["level"].as_u64().unwrap_or(0),
                h["text"].as_str().unwrap_or_default().to_owned(),
                h["location"]["pos"].clone(),
            )
        })
        .collect()
}

/// The slugs a markdown document gives headings of these levels and
/// texts, in order: what `pathlamp_markdown`'s slugger makes of them.
fn markdown_slugs(headings: &[(u64, String)]) -> Vec<String> {
    let markdown: String = headings
        .iter()
        .map(|(level, text)| {
            let hashes = "#".repeat(usize::try_from(*level).unwrap());
            format!("{hashes} {text}\n\n")
        })
        .collect();
    let document = pathlamp_markdown::parse("slugs.md", TextStore::from_bytes(markdown.as_bytes()));
    let outline = pathlamp_markdown::outline(&document);
    let texts: Vec<(u64, String)> = outline
        .iter()
        .map(|h| (u64::from(h.level), h.text.clone()))
        .collect();
    assert_eq!(texts, headings, "the markdown reads the same headings");
    outline.into_iter().map(|h| h.slug).collect()
}

fn slugs(headings: &[Value]) -> Vec<String> {
    headings
        .iter()
        .map(|h| h["slug"].as_str().unwrap_or_default().to_owned())
        .collect()
}

// Criterion 1: a `diff` document with three hunks has three level-1
// headings whose texts are the `@@` lines and whose locations are those
// lines. (That the contents pane shows them is the tui's test,
// `crates/pathlamp-tui/tests/hunk_motion.rs`.)

#[test]
fn a_diff_of_three_hunks_has_three_level_1_headings_at_its_at_at_lines() {
    let repo = three_hunks("outline-three");
    let file = repo.path("long.txt");
    let mut session = Session::new();
    let document = diffed(&mut session, &file);
    let hunks = lines_classed(&document, "diff.hunk");
    assert_eq!(hunks.len(), 3, "the fixture has three hunks");
    let headings = outline(&mut session);
    let want: Vec<_> = hunks.iter().map(|line| expected(1, line)).collect();
    assert_eq!(described(&headings), want, "{headings:#?}");
    for heading in &headings {
        assert_eq!(
            heading["location"]["path"],
            format!("git:diff:{file}"),
            "the location is in the diff document: {heading}"
        );
        assert_eq!(heading.get("kind"), None, "a hunk has no kind: {heading}");
    }
}

#[test]
fn a_hunk_heading_s_slug_is_its_at_at_line_slugged_as_a_markdown_heading_s() {
    let repo = three_hunks("outline-slugs");
    let mut session = Session::new();
    diffed(&mut session, &repo.path("long.txt"));
    let headings = outline(&mut session);
    assert_eq!(headings.len(), 3, "{headings:#?}");
    let texts: Vec<(u64, String)> = described(&headings)
        .into_iter()
        .map(|(level, text, _)| (level, text))
        .collect();
    assert_eq!(slugs(&headings), markdown_slugs(&texts), "{headings:#?}");
}

// Criterion 6: `git.show` of a commit that changes two files lists each
// file as a level-1 heading (its path) with its hunks as level-2
// headings under it. (The step of `target=hunk` across the files is the
// tui's test.)

#[test]
fn git_show_of_two_files_has_each_file_at_level_1_and_its_hunks_at_level_2() {
    let repo = two_files("outline-show");
    let mut session = Session::new();
    let document = shown(&mut session, &repo);
    let files = file_lines(&document);
    let hunks = lines_classed(&document, "diff.hunk");
    assert_eq!(files.len(), 2, "the commit changes two files");
    assert_eq!(hunks.len(), 3, "two hunks in a.txt, one in docs/b.txt");
    let headings = outline(&mut session);
    let path = |line: &DiffLine, name: &str| DiffLine {
        text: name.to_owned(),
        start: line.start.clone(),
    };
    let want = vec![
        expected(1, &path(&files[0], "a.txt")),
        expected(2, &hunks[0]),
        expected(2, &hunks[1]),
        expected(1, &path(&files[1], "docs/b.txt")),
        expected(2, &hunks[2]),
    ];
    assert_eq!(described(&headings), want, "{headings:#?}");
    for heading in &headings {
        assert_eq!(heading["location"]["path"], "git:show:HEAD", "{heading}");
        assert_eq!(heading.get("kind"), None, "{heading}");
    }
}

#[test]
fn git_show_s_slugs_are_unique_across_its_files_as_a_markdown_document_s() {
    let repo = two_files("outline-show-slugs");
    let mut session = Session::new();
    let document = shown(&mut session, &repo);
    let hunks = lines_classed(&document, "diff.hunk");
    assert_eq!(
        hunks[0].text, hunks[2].text,
        "the first hunks of the two files have the same `@@` line"
    );
    let headings = outline(&mut session);
    assert_eq!(headings.len(), 5, "{headings:#?}");
    let texts: Vec<(u64, String)> = described(&headings)
        .into_iter()
        .map(|(level, text, _)| (level, text))
        .collect();
    let slugs = slugs(&headings);
    assert_eq!(slugs, markdown_slugs(&texts), "{headings:#?}");
    assert_ne!(slugs[1], slugs[4], "two equal `@@` lines, two slugs");
}

// A file's heading is its path: a renamed file's new one, and, for a
// file git prints no `---`/`+++` lines for, the one in its `diff --git`
// line.

/// A repository whose `HEAD` commit changes `a.txt` (line 3), renames
/// `m-old.txt` to `n-new.txt` with line 3 edited, and adds the empty
/// file `0-empty.txt`, which git prints no `---` and `+++` lines for,
/// before the others.
fn renamed_and_empty(name: &str) -> Repo {
    let mut repo = Repo::new(name);
    let text: String = (1..=40).map(|n| format!("line {n}\n")).collect();
    repo.write("a.txt", text.as_bytes());
    repo.write("m-old.txt", text.as_bytes());
    repo.commit("Add two files");
    let edited = text.replace("line 3\n", "line three\n");
    repo.write("a.txt", edited.as_bytes());
    repo.git(&["mv", "m-old.txt", "n-new.txt"]);
    repo.write("n-new.txt", edited.as_bytes());
    repo.write("0-empty.txt", b"");
    repo.git(&["add", "-A"]);
    repo.commit("Change, rename and add");
    repo
}

#[test]
fn a_renamed_file_s_heading_is_its_new_path_and_each_file_has_its_own() {
    let repo = renamed_and_empty("outline-rename");
    let mut session = Session::new();
    let document = shown(&mut session, &repo);
    let files = file_lines(&document);
    let hunks = lines_classed(&document, "diff.hunk");
    assert_eq!(files.len(), 3, "{}", document.text.text());
    assert_eq!(hunks.len(), 2, "{}", document.text.text());
    let headings = outline(&mut session);
    let path = |line: &DiffLine, name: &str| DiffLine {
        text: name.to_owned(),
        start: line.start.clone(),
    };
    let want = vec![
        expected(1, &path(&files[0], "0-empty.txt")),
        expected(1, &path(&files[1], "a.txt")),
        expected(2, &hunks[0]),
        expected(1, &path(&files[2], "n-new.txt")),
        expected(2, &hunks[1]),
    ];
    assert_eq!(described(&headings), want, "{headings:#?}");
}

// `doc.outline path=<id>` of an open diff document answers from the
// open document, also while another document is current.

/// Opens `other` so that it is the current document.
fn make_current(session: &mut Session, other: &str) {
    call(session, "doc.open", json!({ "path": other }));
    assert_eq!(session.current_document().unwrap().path, other);
}

#[test]
fn a_git_diff_s_outline_by_its_id_gives_its_hunks_while_another_document_is_current() {
    let repo = three_hunks("outline-by-id");
    let file = repo.path("long.txt");
    let mut session = Session::new();
    let document = diffed(&mut session, &file);
    let hunks = lines_classed(&document, "diff.hunk");
    let other = repo.path("other.md");
    repo.write("other.md", b"# Other\n");
    make_current(&mut session, &other);
    let outline = call(
        &mut session,
        "doc.outline",
        json!({ "path": format!("git:diff:{file}") }),
    );
    assert_eq!(outline["complete"], true, "{outline}");
    let headings = outline["headings"].as_array().unwrap();
    let want: Vec<_> = hunks.iter().map(|line| expected(1, line)).collect();
    assert_eq!(described(headings), want, "{headings:#?}");
    for heading in headings {
        assert_eq!(heading["location"]["path"], format!("git:diff:{file}"));
    }
}

#[test]
fn a_git_show_s_outline_by_its_id_has_its_files_at_level_1_and_hunks_at_level_2() {
    let repo = two_files("outline-show-by-id");
    let mut session = Session::new();
    let document = shown(&mut session, &repo);
    let files = file_lines(&document);
    let hunks = lines_classed(&document, "diff.hunk");
    let other = repo.path("other.md");
    repo.write("other.md", b"# Other\n");
    make_current(&mut session, &other);
    let outline = call(
        &mut session,
        "doc.outline",
        json!({ "path": "git:show:HEAD" }),
    );
    assert_eq!(outline["complete"], true, "{outline}");
    let headings = outline["headings"].as_array().unwrap();
    let path = |line: &DiffLine, name: &str| DiffLine {
        text: name.to_owned(),
        start: line.start.clone(),
    };
    let want = vec![
        expected(1, &path(&files[0], "a.txt")),
        expected(2, &hunks[0]),
        expected(2, &hunks[1]),
        expected(1, &path(&files[1], "docs/b.txt")),
        expected(2, &hunks[2]),
    ];
    assert_eq!(described(headings), want, "{headings:#?}");
    for heading in headings {
        assert_eq!(heading["location"]["path"], "git:show:HEAD", "{heading}");
    }
}
