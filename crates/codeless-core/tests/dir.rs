//! `dir.open`, `dir.sort` and `dir.toggle_hidden` through
//! `Session::dispatch`, on a throwaway directory.

use std::fs;
use std::path::PathBuf;

use codeless_core::Session;
use serde_json::{Value, json};

/// `sub/`, `other/`, `big.txt` (30 bytes), `small.md` (3 bytes),
/// `mid.rs` (10 bytes) and the hidden `.hidden` and `.git/`.
fn project(name: &str) -> PathBuf {
    let base = fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("codeless-dir-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(base.join("sub")).unwrap();
    fs::create_dir_all(base.join("other")).unwrap();
    fs::create_dir_all(base.join(".git")).unwrap();
    fs::write(base.join("big.txt"), "x".repeat(30)).unwrap();
    fs::write(base.join("small.md"), "# s\n").unwrap();
    fs::write(base.join("mid.rs"), "y".repeat(10)).unwrap();
    fs::write(base.join(".hidden"), "h").unwrap();
    base
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn opened(name: &str) -> (Session, PathBuf) {
    let base = project(name);
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": base}));
    (session, base)
}

/// The names in the current document's text, one per line.
fn names(session: &mut Session) -> Vec<String> {
    let text = call(session, "doc.text", json!({}));
    let text = text["text"].as_str().unwrap();
    if text.is_empty() {
        Vec::new()
    } else {
        text.split('\n').map(str::to_owned).collect()
    }
}

fn cursor_line(session: &mut Session) -> u64 {
    call(session, "session.info", json!({}))["location"]["pos"]["line"]
        .as_u64()
        .unwrap()
}

#[test]
fn open_gives_a_directory_document_with_a_line_block_per_listed_entry() {
    let base = project("open");
    let mut session = Session::new();
    let result = call(&mut session, "dir.open", json!({"path": base}));
    let document = &result["document"];
    assert_eq!(document["kind"], "directory");
    let listed = call(&mut session, "fs.list", json!({"path": base}));
    let entries = listed["entries"].as_array().unwrap();
    let blocks = document["blocks"].as_array().unwrap();
    assert_eq!(blocks.len(), entries.len());
    assert!(blocks.iter().all(|b| b["kind"] == "line"));
}

#[test]
fn blocks_are_in_fs_list_order_with_directories_marked() {
    let (mut session, base) = opened("order");
    assert_eq!(
        names(&mut session),
        ["other/", "sub/", "big.txt", "mid.rs", "small.md"]
    );
    let listed = call(&mut session, "fs.list", json!({"path": base}));
    let listed: Vec<&str> = listed["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert_eq!(listed, ["other", "sub", "big.txt", "mid.rs", "small.md"]);
}

#[test]
fn each_block_carries_a_link_to_its_entry() {
    let (mut session, base) = opened("links");
    let blocks = call(&mut session, "doc.blocks", json!({}));
    let targets: Vec<&str> = blocks["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| {
            let span = &b["spans"][0];
            assert_eq!(span["kind"], "link");
            assert_eq!(span["link"]["kind"], "explicit");
            assert_eq!(span["source"], b["source"]);
            span["link"]["target"].as_str().unwrap()
        })
        .collect();
    let expected: Vec<String> = ["other", "sub", "big.txt", "mid.rs", "small.md"]
        .iter()
        .map(|n| base.join(n).to_string_lossy().into_owned())
        .collect();
    assert_eq!(targets, expected);
    let links = call(&mut session, "doc.links", json!({}));
    assert_eq!(links["links"].as_array().unwrap().len(), 5);
}

#[test]
fn open_makes_it_current_at_its_first_entry_and_raises_the_generation() {
    let base = project("current");
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": base}));
    let info = call(&mut session, "session.info", json!({}));
    assert_eq!(info["current"], json!(base));
    assert_eq!(info["location"]["pos"]["line"], 1);
    let generation = info["generation"].as_u64().unwrap();
    call(&mut session, "dir.open", json!({"path": base}));
    let info = call(&mut session, "session.info", json!({}));
    assert!(info["generation"].as_u64().unwrap() > generation);
    let history = call(&mut session, "nav.history", json!({}));
    assert_eq!(history["entries"].as_array().unwrap().len(), 1);
}

#[test]
fn open_errors() {
    let base = project("errors");
    let mut session = Session::new();
    let missing = session
        .dispatch("dir.open", json!({"path": base.join("nope")}))
        .unwrap_err();
    assert_eq!(missing.code(), 1001);
    let file = session
        .dispatch("dir.open", json!({"path": base.join("big.txt")}))
        .unwrap_err();
    assert_eq!(file.code(), 1003);
}

#[test]
fn following_a_link_to_a_file_opens_it_as_a_document() {
    let (mut session, base) = opened("follow");
    // other/, sub/, big.txt, mid.rs, small.md: big.txt is l3.
    let result = call(&mut session, "nav.follow", json!({"link": "l3"}));
    assert_eq!(result["kind"], "location");
    assert_eq!(
        result["location"]["path"],
        json!(base.join("big.txt").to_string_lossy())
    );
    let info = call(&mut session, "doc.info", json!({}));
    assert_eq!(info["kind"], "text");
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(back["path"], json!(base));
}

#[test]
fn sort_by_size_orders_files_ascending_and_reverse_flips_it() {
    let (mut session, _) = opened("sort");
    call(&mut session, "dir.sort", json!({"by": "size"}));
    assert_eq!(
        names(&mut session),
        ["other/", "sub/", "small.md", "mid.rs", "big.txt"]
    );
    call(
        &mut session,
        "dir.sort",
        json!({"by": "size", "reverse": true}),
    );
    assert_eq!(
        names(&mut session),
        ["big.txt", "mid.rs", "small.md", "sub/", "other/"]
    );
    call(&mut session, "dir.sort", json!({"by": "name"}));
    assert_eq!(
        names(&mut session),
        ["other/", "sub/", "big.txt", "mid.rs", "small.md"]
    );
    let blocks = call(&mut session, "doc.blocks", json!({}));
    assert_eq!(blocks["blocks"].as_array().unwrap().len(), 5);
    call(&mut session, "dir.sort", json!({"by": "mtime"}));
    call(&mut session, "dir.sort", json!({"by": "kind"}));
}

#[test]
fn sort_keeps_the_cursor_on_its_entry_and_raises_the_revision() {
    let (mut session, _) = opened("sort-cursor");
    call(&mut session, "nav.update", json!({"line": 3}));
    let before = call(&mut session, "doc.info", json!({}))["revision"]
        .as_u64()
        .unwrap();
    call(&mut session, "dir.sort", json!({"by": "size"}));
    // big.txt was on line 3; it is last by size.
    assert_eq!(cursor_line(&mut session), 5);
    let after = call(&mut session, "doc.info", json!({}))["revision"]
        .as_u64()
        .unwrap();
    assert!(after > before);
}

#[test]
fn toggle_hidden_adds_and_removes_dotfiles() {
    let (mut session, _) = opened("hidden");
    call(&mut session, "dir.toggle_hidden", json!({"enabled": true}));
    assert_eq!(
        names(&mut session),
        [
            ".git/", "other/", "sub/", ".hidden", "big.txt", "mid.rs", "small.md"
        ]
    );
    call(&mut session, "dir.toggle_hidden", json!({"enabled": false}));
    assert_eq!(
        names(&mut session),
        ["other/", "sub/", "big.txt", "mid.rs", "small.md"]
    );
}

#[test]
fn toggle_hidden_without_enabled_flips_and_twice_restores() {
    let (mut session, _) = opened("flip");
    let original = names(&mut session);
    call(&mut session, "dir.toggle_hidden", json!({}));
    assert_eq!(names(&mut session).len(), original.len() + 2);
    call(&mut session, "dir.toggle_hidden", json!({}));
    assert_eq!(names(&mut session), original);
}

#[test]
fn toggle_hidden_keeps_the_sort_and_the_cursor_on_its_entry() {
    let (mut session, _) = opened("hidden-cursor");
    call(&mut session, "dir.sort", json!({"by": "size"}));
    call(&mut session, "nav.update", json!({"line": 5}));
    call(&mut session, "dir.toggle_hidden", json!({"enabled": true}));
    let listed = names(&mut session);
    assert_eq!(listed.last().unwrap(), "big.txt");
    assert_eq!(cursor_line(&mut session), listed.len() as u64);
}

#[test]
fn the_cursor_goes_to_the_nearest_line_when_its_entry_is_gone() {
    let (mut session, _) = opened("nearest");
    call(&mut session, "dir.toggle_hidden", json!({"enabled": true}));
    // Line 4 is `.hidden`: hiding it leaves the line, now `mid.rs`.
    call(&mut session, "nav.update", json!({"line": 4}));
    call(&mut session, "dir.toggle_hidden", json!({"enabled": false}));
    assert_eq!(cursor_line(&mut session), 4);
    // Line 7 is `small.md`, still listed, now on line 5.
    call(&mut session, "dir.toggle_hidden", json!({"enabled": true}));
    call(&mut session, "nav.update", json!({"line": 7}));
    call(&mut session, "dir.toggle_hidden", json!({"enabled": false}));
    assert_eq!(cursor_line(&mut session), 5);
    // `.git/` on line 1 is gone: the nearest line is the first.
    call(&mut session, "dir.toggle_hidden", json!({"enabled": true}));
    call(&mut session, "nav.update", json!({"line": 1}));
    call(&mut session, "dir.toggle_hidden", json!({"enabled": false}));
    assert_eq!(cursor_line(&mut session), 1);
}

#[test]
fn sort_and_toggle_hidden_need_an_open_directory() {
    let base = project("none");
    let mut session = Session::new();
    for (method, params) in [
        ("dir.sort", json!({"by": "size"})),
        ("dir.toggle_hidden", json!({})),
    ] {
        assert_eq!(
            session.dispatch(method, params.clone()).unwrap_err().code(),
            1001
        );
    }
    call(
        &mut session,
        "doc.open",
        json!({"path": base.join("small.md")}),
    );
    for (method, params) in [
        ("dir.sort", json!({"by": "size"})),
        ("dir.toggle_hidden", json!({})),
    ] {
        assert_eq!(session.dispatch(method, params).unwrap_err().code(), 1001);
    }
}

#[test]
fn closing_the_directory_forgets_its_state() {
    let (mut session, base) = opened("close");
    call(&mut session, "dir.toggle_hidden", json!({"enabled": true}));
    call(&mut session, "doc.close", json!({}));
    call(&mut session, "dir.open", json!({"path": base}));
    assert_eq!(names(&mut session).len(), 5);
}
