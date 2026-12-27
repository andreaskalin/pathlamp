//! A markdown file that the parser panics on is opened, parsed, reloaded,
//! searched and listed as a text document that says so (`parse_failed`).
//! The parser is made to panic, each test on a mark of its own.

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use pathlamp_command::code;
use pathlamp_core::Session;
use pathlamp_core::jobs::handle_job;
use pathlamp_markdown::panic_on;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// A directory with `files` in it, and its canonical path.
fn project(files: &[(&str, &str)]) -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-parser-net-")
        .tempdir()
        .unwrap();
    let dir = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir_all(dir.join(".git")).unwrap();
    for (name, text) in files {
        fs::write(dir.join(name), text).unwrap();
    }
    (temp, dir)
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn wait(session: &mut Session, method: &str, params: Value) -> Value {
    let handle = call(session, method, params);
    let job = handle_job(&handle).unwrap().to_owned();
    session.wait_job(&job, Some(TIMEOUT)).unwrap()
}

/// `info` is of a text document that says the parser failed, with `lines`
/// line blocks.
#[track_caller]
fn assert_failed(info: &Value, lines: usize) {
    assert_eq!(info["parse_failed"], json!(true), "{info}");
    assert_eq!(info["kind"], "text", "{info}");
    assert_eq!(info["blocks"], json!(lines), "{info}");
}

#[track_caller]
fn assert_parsed(info: &Value) {
    assert_eq!(info["kind"], "markdown", "{info}");
    assert_eq!(info.get("parse_failed"), None, "{info}");
}

#[test]
fn doc_open_and_doc_info_say_that_the_parser_failed() {
    panic_on("core-open");
    let (_temp, dir) = project(&[("a.md", "# core-open\n\nb *c*\n"), ("b.md", "# B\n")]);
    let mut session = Session::new();
    let bad = json!({"path": dir.join("a.md")});
    assert_failed(&call(&mut session, "doc.open", bad.clone()), 3);
    assert_failed(&call(&mut session, "doc.info", json!({})), 3);
    let good = json!({"path": dir.join("b.md")});
    assert_parsed(&call(&mut session, "doc.open", good));
    assert_parsed(&call(&mut session, "doc.info", json!({})));
    assert_failed(&call(&mut session, "doc.info", bad), 3);
}

#[test]
fn doc_parse_gives_the_text_document_and_says_so() {
    panic_on("core-parse");
    let text = "# core-parse\n\nb *c*\n";
    let (_temp, dir) = project(&[("a.md", text), ("b.md", "# B\n"), ("c.txt", "c\n")]);
    let mut session = Session::new();
    let document = |session: &mut Session, name: &str| {
        call(session, "doc.parse", json!({"path": dir.join(name)}))["document"].clone()
    };
    let bad = document(&mut session, "a.md");
    assert_eq!(bad["parse_failed"], json!(true));
    assert_eq!(bad["kind"], "text");
    let kinds: Vec<_> = bad["blocks"].as_array().unwrap().iter().collect();
    assert_eq!(kinds.len(), 3);
    assert!(kinds.iter().all(|block| block["kind"] == "line"), "{bad}");
    for name in ["b.md", "c.txt"] {
        let good = document(&mut session, name);
        assert_eq!(good.get("parse_failed"), None, "{name}");
    }
    let shown = call(&mut session, "doc.text", json!({"path": dir.join("a.md")}));
    assert_eq!(shown["text"], text);
}

#[test]
fn doc_reload_goes_to_such_a_text_and_back() {
    panic_on("core-reload");
    let (_temp, dir) = project(&[("a.md", "# A\n\nb\n")]);
    let file = dir.join("a.md");
    let mut session = Session::new();
    assert_parsed(&call(&mut session, "doc.open", json!({"path": file})));
    for round in 0..2 {
        fs::write(&file, "# A\n\ncore-reload\n\nb\n").unwrap();
        let info = call(&mut session, "doc.reload", json!({}));
        assert_failed(&info, 5);
        assert_eq!(info["revision"], json!(2 + 2 * round));
        fs::write(&file, "# A\n\nb\n").unwrap();
        let info = call(&mut session, "doc.reload", json!({}));
        assert_parsed(&info);
        assert_eq!(info["revision"], json!(3 + 2 * round));
        assert_eq!(info["blocks"], json!(2));
    }
}

/// The watcher goes on after it: the file is still watched.
#[test]
fn a_file_changed_to_such_a_text_is_watched_as_before() {
    panic_on("core-watch");
    let (_temp, dir) = project(&[("a.md", "# A\n")]);
    let file = dir.join("a.md");
    let (tx, changed) = mpsc::channel();
    let mut session = Session::new();
    session.set_change_poster(move |path| {
        let _ = tx.send(path);
    });
    call(&mut session, "doc.open", json!({"path": file}));
    let mut write = |text: &str| {
        fs::write(&file, text).unwrap();
        let path = changed.recv_timeout(TIMEOUT).expect("a post");
        call(&mut session, "doc.reload", json!({"path": path}))
    };
    assert_failed(&write("# A core-watch\n"), 1);
    // A late post of the write before may come first.
    let back = (0..5).map(|_| write("# A\n\nb\n")).last().unwrap();
    assert_parsed(&back);
}

#[test]
fn it_has_no_headings_and_a_link_to_one_of_them_is_not_found() {
    panic_on("core-anchor");
    let (_temp, dir) = project(&[
        ("a.md", "# Title\n\ncore-anchor\n"),
        ("b.md", "[t](a.md#title) [a](a.md)\n"),
    ]);
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({"path": dir.join("b.md")}));
    let links = call(&mut session, "doc.links", json!({"check": true}));
    assert_eq!(links["links"].as_array().unwrap().len(), 2, "{links}");
    let error = session
        .dispatch("nav.follow", json!({"link": "l1"}))
        .unwrap_err();
    assert_eq!(
        (error.code(), error.kind()),
        (code::NOT_FOUND, "nav.no_anchor")
    );
    call(&mut session, "nav.follow", json!({"link": "l2"}));
    assert_failed(&call(&mut session, "doc.info", json!({})), 3);
    for (method, params) in [
        ("doc.outline", json!({})),
        ("doc.outline", json!({"path": dir.join("a.md")})),
        ("search.headings", json!({"pattern": "title"})),
    ] {
        let answer = call(&mut session, method, params);
        assert_eq!(answer["headings"], json!([]), "{method}");
    }
    call(
        &mut session,
        "nav.goto",
        json!({"path": dir.join("a.md"), "line": 3}),
    );
    let crumbs = call(&mut session, "nav.breadcrumbs", json!({}));
    assert_eq!(crumbs["heading_trail"], json!([]));
}

#[test]
fn search_goes_over_such_a_file_like_any_other() {
    panic_on("core-search");
    let (_temp, dir) = project(&[
        ("a.md", "needle one\n"),
        ("b.md", "# core-search\n\nneedle two\n"),
        ("c.md", "needle three\n"),
    ]);
    let mut session = Session::new();
    let found = wait(
        &mut session,
        "search.tree",
        json!({"pattern": "needle", "path": dir}),
    );
    assert!(found.to_string().contains("b.md"), "{found}");
    assert!(found.to_string().contains("c.md"), "{found}");
    call(&mut session, "doc.open", json!({"path": dir.join("b.md")}));
    call(&mut session, "search.start", json!({"pattern": "needle"}));
    let matches = call(&mut session, "search.matches", json!({}));
    let matches = matches["matches"].as_array().unwrap();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0]["range"]["start"]["line"], 3);
}

#[test]
fn a_directory_with_such_a_file_is_indexed_listed_and_previewed() {
    panic_on("core-dir");
    let (_temp, dir) = project(&[
        ("a.md", "# A\n"),
        ("b.md", "# core-dir\n\nb\n"),
        ("c.rs", "fn needle() {}\n"),
    ]);
    let mut session = Session::new();
    session.set_cache_dir(None);
    call(
        &mut session,
        "config.set",
        json!({"name": "dir.preview_delay", "value": 0}),
    );
    call(&mut session, "dir.open", json!({"path": dir}));
    wait(&mut session, "sym.index", json!({"path": dir}));
    let symbols = call(&mut session, "sym.search", json!({"name": "needle"}));
    assert_eq!(symbols["symbols"].as_array().unwrap().len(), 1);

    call(
        &mut session,
        "dir.find",
        json!({"text": "b.md", "direction": "next"}),
    );
    let preview = wait(&mut session, "dir.preview", json!({}));
    assert_eq!(preview["kind"], "document", "{preview}");
    assert_eq!(preview["document"]["kind"], "text");
    assert_eq!(preview["document"]["parse_failed"], json!(true));
}
