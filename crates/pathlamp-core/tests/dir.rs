//! `dir.open`, `dir.sort` and `dir.toggle_hidden` through
//! `Session::dispatch`, on a throwaway directory.

use std::fs;
use std::path::PathBuf;

use pathlamp_core::Session;
use serde_json::{Value, json};

/// `sub/`, `other/`, `big.txt` (30 bytes), `small.md` (3 bytes),
/// `mid.rs` (10 bytes) and the hidden `.hidden` and `.git/`.
fn project(name: &str) -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-dir-{name}-"))
        .tempdir()
        .unwrap();
    let base = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir_all(base.join("sub")).unwrap();
    fs::create_dir_all(base.join("other")).unwrap();
    fs::create_dir_all(base.join(".git")).unwrap();
    fs::write(base.join("big.txt"), "x".repeat(30)).unwrap();
    fs::write(base.join("small.md"), "# s\n").unwrap();
    fs::write(base.join("mid.rs"), "y".repeat(10)).unwrap();
    fs::write(base.join(".hidden"), "h").unwrap();
    (temp, base)
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn opened(name: &str) -> (tempfile::TempDir, Session, PathBuf) {
    let (dir, base) = project(name);
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": base}));
    (dir, session, base)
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
    let (_dir, base) = project("open");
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
    let (_dir, mut session, base) = opened("order");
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
    let (_dir, mut session, base) = opened("links");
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
    let (_dir, base) = project("current");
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
    let (_dir, base) = project("errors");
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
    let (_dir, mut session, base) = opened("follow");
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
    let (_dir, mut session, _) = opened("sort");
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
    let (_dir, mut session, _) = opened("sort-cursor");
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
    let (_dir, mut session, _) = opened("hidden");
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
    let (_dir, mut session, _) = opened("flip");
    let original = names(&mut session);
    call(&mut session, "dir.toggle_hidden", json!({}));
    assert_eq!(names(&mut session).len(), original.len() + 2);
    call(&mut session, "dir.toggle_hidden", json!({}));
    assert_eq!(names(&mut session), original);
}

#[test]
fn toggle_hidden_keeps_the_sort_and_the_cursor_on_its_entry() {
    let (_dir, mut session, _) = opened("hidden-cursor");
    call(&mut session, "dir.sort", json!({"by": "size"}));
    call(&mut session, "nav.update", json!({"line": 5}));
    call(&mut session, "dir.toggle_hidden", json!({"enabled": true}));
    let listed = names(&mut session);
    assert_eq!(listed.last().unwrap(), "big.txt");
    assert_eq!(cursor_line(&mut session), listed.len() as u64);
}

#[test]
fn the_cursor_goes_to_the_nearest_line_when_its_entry_is_gone() {
    let (_dir, mut session, _) = opened("nearest");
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
    let (_dir, base) = project("none");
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
    let (_dir, mut session, base) = opened("close");
    call(&mut session, "dir.toggle_hidden", json!({"enabled": true}));
    call(&mut session, "doc.close", json!({}));
    call(&mut session, "dir.open", json!({"path": base}));
    assert_eq!(names(&mut session).len(), 5);
}

fn current_path(session: &mut Session) -> String {
    call(session, "session.info", json!({}))["location"]["path"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn cursor_on(session: &mut Session, name: &str) {
    let line = names(session)
        .iter()
        .position(|n| n == name)
        .unwrap_or_else(|| panic!("no entry {name}"))
        + 1;
    call(session, "nav.update", json!({"line": line}));
}

#[test]
fn enter_opens_the_directory_under_the_cursor_and_pushes_history() {
    let (_dir, mut session, base) = opened("enter");
    fs::write(base.join("sub").join("inner.txt"), "i").unwrap();
    cursor_on(&mut session, "sub/");
    let before = call(&mut session, "session.info", json!({}))["generation"]
        .as_u64()
        .unwrap();
    let result = call(&mut session, "dir.enter", json!({}));
    assert_eq!(result["location"]["path"], json!(base.join("sub")));
    assert_eq!(names(&mut session), ["inner.txt"]);
    assert_eq!(cursor_line(&mut session), 1);
    let after = call(&mut session, "session.info", json!({}))["generation"]
        .as_u64()
        .unwrap();
    assert!(after > before);
    let history = call(&mut session, "nav.history", json!({}));
    let paths: Vec<&Value> = history["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| &e["location"]["path"])
        .collect();
    assert_eq!(paths, [&json!(base), &json!(base.join("sub"))]);
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(back["path"], json!(base));
    assert_eq!(cursor_line(&mut session), 2);
}

#[test]
fn enter_needs_a_directory_with_an_entry_under_the_cursor() {
    let (_dir, mut session, base) = opened("enter-bad");
    let empty = base.join("sub");
    call(&mut session, "dir.open", json!({"path": empty}));
    assert_eq!(
        session.dispatch("dir.enter", json!({})).unwrap_err().code(),
        1001
    );
    call(
        &mut session,
        "doc.open",
        json!({"path": base.join("small.md")}),
    );
    assert_eq!(
        session.dispatch("dir.enter", json!({})).unwrap_err().code(),
        1001
    );
    let mut bare = Session::new();
    for method in ["dir.enter", "dir.up"] {
        assert_eq!(bare.dispatch(method, json!({})).unwrap_err().code(), 1001);
    }
}

fn history_len(session: &mut Session) -> usize {
    call(session, "nav.history", json!({}))["entries"]
        .as_array()
        .unwrap()
        .len()
}

#[test]
fn up_from_a_markdown_file_opens_its_directory_on_the_file() {
    let (_dir, mut session, base) = opened("up-file");
    call(
        &mut session,
        "nav.goto",
        json!({"path": base.join("mid.rs")}),
    );
    let before = history_len(&mut session);
    let result = call(&mut session, "dir.up", json!({}));
    assert_eq!(result["location"]["path"], json!(base));
    assert_eq!(history_len(&mut session), before + 1);
    let line = names(&mut session)
        .iter()
        .position(|n| n == "mid.rs")
        .unwrap()
        + 1;
    assert_eq!(cursor_line(&mut session) as usize, line);
    call(
        &mut session,
        "nav.goto",
        json!({"path": base.join("small.md")}),
    );
    call(&mut session, "dir.up", json!({}));
    assert_eq!(cursor_line(&mut session), 5);
}

#[test]
fn up_from_a_file_not_listed_falls_back_to_the_first_entry() {
    let (_dir, mut session, base) = opened("up-hidden");
    call(
        &mut session,
        "nav.goto",
        json!({"path": base.join(".hidden")}),
    );
    call(&mut session, "dir.up", json!({}));
    assert_eq!(cursor_line(&mut session), 1);
}

#[test]
fn enter_on_a_file_entry_opens_the_file_and_back_returns_to_the_entry() {
    let (_dir, mut session, base) = opened("enter-file");
    cursor_on(&mut session, "small.md");
    let before = history_len(&mut session);
    let result = call(&mut session, "dir.enter", json!({}));
    assert_eq!(result["location"]["path"], json!(base.join("small.md")));
    assert_eq!(result["location"]["pos"]["line"], 1);
    assert_eq!(
        current_path(&mut session),
        base.join("small.md").to_string_lossy()
    );
    assert_eq!(history_len(&mut session), before + 1);
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(back["path"], json!(base));
    assert_eq!(cursor_line(&mut session), 5);
}

#[test]
fn enter_on_a_binary_file_entry_is_refused_and_changes_nothing() {
    let (_dir, mut session, base) = opened("enter-binary");
    fs::write(base.join("blob.bin"), [0u8, 159, 146, 150, 0, 1, 2]).unwrap();
    call(&mut session, "dir.toggle_hidden", json!({"enabled": false}));
    cursor_on(&mut session, "blob.bin");
    let before = call(&mut session, "session.info", json!({}));
    let history = history_len(&mut session);
    let error = session
        .dispatch("dir.enter", json!({}))
        .expect_err("binary file");
    assert_eq!(error.code(), 1003);
    assert_eq!(error.kind(), "fs.binary_file");
    assert_eq!(call(&mut session, "session.info", json!({})), before);
    assert_eq!(history_len(&mut session), history);
}

#[test]
fn enter_on_an_image_entry_is_refused_with_its_size() {
    let (_dir, mut session, base) = opened("enter-image");
    let png = [
        0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0,
        0, 3, 0, 0, 0, 2, 8, 6, 0, 0, 0,
    ];
    fs::write(base.join("pic.png"), png).unwrap();
    call(&mut session, "dir.toggle_hidden", json!({"enabled": false}));
    cursor_on(&mut session, "pic.png");
    let history = history_len(&mut session);
    let error = session.dispatch("dir.enter", json!({})).expect_err("image");
    assert_eq!(error.code(), 1003);
    assert_eq!(error.kind(), "fs.image");
    assert_eq!(current_path(&mut session), base.to_string_lossy());
    assert_eq!(history_len(&mut session), history);
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(24))]

    /// For any file entry, `dir.enter` then `dir.up` lands on it.
    #[test]
    fn enter_then_up_lands_on_the_entry(
        names in proptest::collection::btree_set("[a-z][a-z0-9_]{0,6}\\.(txt|md|rs)", 2..8),
        pick in 0usize..8,
    ) {
        let (_dir, base) = project("prop");
        let names: Vec<String> = names.into_iter().collect();
        for name in &names {
            fs::write(base.join(name), "text\n").unwrap();
        }
        let mut session = Session::new();
        call(&mut session, "dir.open", json!({"path": base}));
        let name = names[pick % names.len()].clone();
        cursor_on(&mut session, &name);
        let line = cursor_line(&mut session);
        call(&mut session, "dir.enter", json!({}));
        call(&mut session, "dir.up", json!({}));
        proptest::prop_assert_eq!(cursor_line(&mut session), line);
        proptest::prop_assert_eq!(names_at(&mut session, line), name);
    }
}

fn names_at(session: &mut Session, line: u64) -> String {
    names(session)[line as usize - 1].clone()
}

#[test]
fn up_lands_on_the_entry_just_left() {
    let (_dir, mut session, base) = opened("up");
    cursor_on(&mut session, "sub/");
    call(&mut session, "dir.enter", json!({}));
    let result = call(&mut session, "dir.up", json!({}));
    assert_eq!(result["location"]["path"], json!(base));
    assert_eq!(cursor_line(&mut session), 2);
    let history = call(&mut session, "nav.history", json!({}));
    assert_eq!(history["entries"].as_array().unwrap().len(), 3);
}

#[test]
fn up_from_a_directory_opened_directly_lands_on_the_directory_just_left() {
    let (_dir, base) = project("up-direct");
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": base.join("sub")}));
    let result = call(&mut session, "dir.up", json!({}));
    assert_eq!(result["location"]["path"], json!(base));
    assert_eq!(cursor_line(&mut session), 2);
}

#[test]
fn up_from_a_directory_not_listed_falls_back_to_memory_then_the_first_entry() {
    let (_dir, base) = project("up-hidden-dir");
    fs::create_dir_all(base.join(".git").join("inner")).unwrap();
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": base.join(".git")}));
    call(&mut session, "dir.up", json!({}));
    assert_eq!(cursor_line(&mut session), 1);
    cursor_on(&mut session, "sub/");
    call(&mut session, "dir.enter", json!({}));
    call(&mut session, "dir.open", json!({"path": base.join(".git")}));
    call(&mut session, "dir.up", json!({}));
    assert_eq!(cursor_line(&mut session), 2);
}

#[test]
fn up_at_the_filesystem_root_is_error_1002() {
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": "/"}));
    let error = session.dispatch("dir.up", json!({})).unwrap_err();
    assert_eq!(error.code(), 1002);
    assert_eq!(error.kind(), "dir.at_root");
    assert_eq!(current_path(&mut session), "/");
}

#[test]
fn memory_is_by_name_so_a_toggled_listing_still_finds_the_entry() {
    let (_dir, mut session, base) = opened("memory-hidden");
    fs::write(base.join("sub").join(".hidden.txt"), "h").unwrap();
    call(&mut session, "dir.toggle_hidden", json!({"enabled": true}));
    cursor_on(&mut session, "sub/");
    call(&mut session, "dir.enter", json!({}));
    call(&mut session, "dir.toggle_hidden", json!({"enabled": true}));
    call(&mut session, "dir.up", json!({}));
    assert_eq!(cursor_line(&mut session), 3);
    call(&mut session, "dir.toggle_hidden", json!({"enabled": false}));
    assert_eq!(cursor_line(&mut session), 2);
    call(&mut session, "dir.enter", json!({}));
    call(&mut session, "dir.toggle_hidden", json!({"enabled": false}));
    call(&mut session, "dir.up", json!({}));
    assert_eq!(
        names(&mut session)[cursor_line(&mut session) as usize - 1],
        "sub/"
    );
}

#[test]
fn reentering_a_directory_restores_its_remembered_entry() {
    let (_dir, mut session, base) = opened("reenter");
    fs::create_dir_all(base.join("sub").join("deep")).unwrap();
    fs::write(base.join("sub").join("f.txt"), "f").unwrap();
    cursor_on(&mut session, "sub/");
    call(&mut session, "dir.enter", json!({}));
    cursor_on(&mut session, "deep/");
    call(&mut session, "dir.enter", json!({}));
    call(&mut session, "dir.up", json!({}));
    call(&mut session, "dir.up", json!({}));
    cursor_on(&mut session, "sub/");
    call(&mut session, "dir.enter", json!({}));
    assert_eq!(
        names(&mut session)[cursor_line(&mut session) as usize - 1],
        "deep/"
    );
}

/// `project` with `sub/{a.txt,b.txt,inner/}` and `other/z.txt`.
fn tree_project(name: &str) -> (tempfile::TempDir, Session, PathBuf) {
    let (dir, base) = project(name);
    fs::create_dir_all(base.join("sub").join("inner")).unwrap();
    fs::write(base.join("sub").join("a.txt"), "a").unwrap();
    fs::write(base.join("sub").join("b.txt"), "b").unwrap();
    fs::write(base.join("other").join("z.txt"), "z").unwrap();
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": base}));
    (dir, session, base)
}

fn top_blocks(session: &mut Session) -> Vec<Value> {
    call(session, "doc.blocks", json!({}))["blocks"]
        .as_array()
        .unwrap()
        .clone()
}

fn children_of(block: &Value) -> usize {
    block["children"].as_array().map_or(0, Vec::len)
}

#[test]
fn expand_nests_one_block_per_child_under_the_entry() {
    let (_dir, mut session, base) = tree_project("tree-expand");
    call(
        &mut session,
        "dir.expand",
        json!({"path": base.join("sub")}),
    );
    let blocks = top_blocks(&mut session);
    assert_eq!(blocks.len(), 5, "top level unchanged");
    let sub = &blocks[1];
    assert_eq!(children_of(sub), 3);
    assert!(
        sub["children"]
            .as_array()
            .unwrap()
            .iter()
            .all(|b| b["kind"] == "line")
    );
    assert_eq!(
        names(&mut session)[..6],
        [
            "other/", "sub/", "  inner/", "  a.txt", "  b.txt", "big.txt"
        ]
    );
}

#[test]
fn a_relative_path_is_relative_to_the_open_directory() {
    let (_dir, mut session, _) = tree_project("tree-relative");
    call(&mut session, "dir.expand", json!({"path": "sub"}));
    assert_eq!(children_of(&top_blocks(&mut session)[1]), 3);
}

/// The path typed names the entry, but is not the text it is listed by.
#[test]
fn a_directory_expanded_by_another_spelling_stays_expanded_when_listed_afresh() {
    for typed in ["sub/", "./sub", "sub/."] {
        let (_dir, mut session, _) = tree_project("tree-spelling");
        call(&mut session, "dir.expand", json!({"path": typed}));
        call(&mut session, "dir.sort", json!({"by": "name"}));
        assert_eq!(children_of(&top_blocks(&mut session)[1]), 3, "{typed}");
        call(&mut session, "dir.collapse", json!({"path": "sub"}));
        call(&mut session, "dir.sort", json!({"by": "name"}));
        assert_eq!(children_of(&top_blocks(&mut session)[1]), 0, "{typed}");
    }
}

#[test]
fn collapse_removes_the_nested_blocks() {
    let (_dir, mut session, base) = tree_project("tree-collapse");
    let sub = json!({"path": base.join("sub")});
    call(&mut session, "dir.expand", sub.clone());
    call(&mut session, "dir.collapse", sub);
    assert_eq!(children_of(&top_blocks(&mut session)[1]), 0);
    assert_eq!(
        names(&mut session),
        ["other/", "sub/", "big.txt", "mid.rs", "small.md"]
    );
}

#[test]
fn expanding_one_directory_leaves_its_sibling_unexpanded() {
    let (_dir, mut session, base) = tree_project("tree-sibling");
    call(
        &mut session,
        "dir.expand",
        json!({"path": base.join("sub")}),
    );
    let blocks = top_blocks(&mut session);
    assert_eq!(children_of(&blocks[0]), 0, "other/ has no children shown");
    assert!(!names(&mut session).iter().any(|n| n.contains("z.txt")));
}

#[test]
fn expand_collapse_and_reexpand_restore_children_without_disturbing_the_other() {
    let (_dir, mut session, base) = tree_project("tree-two");
    let sub = json!({"path": base.join("sub")});
    let other = json!({"path": base.join("other")});
    call(&mut session, "dir.expand", sub.clone());
    call(&mut session, "dir.expand", other);
    call(&mut session, "dir.collapse", sub.clone());
    let blocks = top_blocks(&mut session);
    assert_eq!((children_of(&blocks[0]), children_of(&blocks[1])), (1, 0));
    call(&mut session, "dir.expand", sub);
    let blocks = top_blocks(&mut session);
    assert_eq!((children_of(&blocks[0]), children_of(&blocks[1])), (1, 3));
}

#[test]
fn expanding_a_directory_removed_since_opening_marks_the_entry() {
    let (_dir, mut session, base) = tree_project("tree-gone");
    fs::remove_dir_all(base.join("sub")).unwrap();
    call(
        &mut session,
        "dir.expand",
        json!({"path": base.join("sub")}),
    );
    assert_eq!(children_of(&top_blocks(&mut session)[1]), 0);
    let names = names(&mut session);
    assert!(names[1].starts_with("sub/ [error: "), "{names:?}");
    assert_eq!(names.len(), 5);
}

#[test]
fn without_a_path_the_entry_under_the_cursor_is_used() {
    let (_dir, mut session, _) = tree_project("tree-cursor");
    cursor_on(&mut session, "sub/");
    call(&mut session, "dir.expand", json!({}));
    assert_eq!(children_of(&top_blocks(&mut session)[1]), 3);
    assert_eq!(
        cursor_line(&mut session),
        2,
        "the cursor stays on the entry"
    );
    call(&mut session, "dir.collapse", json!({}));
    assert_eq!(children_of(&top_blocks(&mut session)[1]), 0);
    assert_eq!(cursor_line(&mut session), 2);
}

#[test]
fn a_cursor_inside_a_collapsed_entry_moves_to_the_entry() {
    let (_dir, mut session, base) = tree_project("tree-inside");
    call(
        &mut session,
        "dir.expand",
        json!({"path": base.join("sub")}),
    );
    cursor_on(&mut session, "  a.txt");
    call(
        &mut session,
        "dir.collapse",
        json!({"path": base.join("sub")}),
    );
    assert_eq!(cursor_line(&mut session), 2);
}

#[test]
fn the_cursor_stays_on_its_entry_when_another_expands_above_it() {
    let (_dir, mut session, base) = tree_project("tree-above");
    cursor_on(&mut session, "big.txt");
    call(
        &mut session,
        "dir.expand",
        json!({"path": base.join("sub")}),
    );
    assert_eq!(
        names(&mut session)[cursor_line(&mut session) as usize - 1],
        "big.txt"
    );
}

#[test]
fn nested_directories_expand_and_expansion_survives_sort_and_hidden() {
    let (_dir, mut session, base) = tree_project("tree-nested");
    fs::write(base.join("sub").join("inner").join("deep.txt"), "d").unwrap();
    call(
        &mut session,
        "dir.expand",
        json!({"path": base.join("sub")}),
    );
    call(
        &mut session,
        "dir.expand",
        json!({"path": base.join("sub").join("inner")}),
    );
    assert!(names(&mut session).contains(&"    deep.txt".to_owned()));
    call(&mut session, "dir.sort", json!({"by": "size"}));
    call(&mut session, "dir.toggle_hidden", json!({}));
    assert!(names(&mut session).contains(&"    deep.txt".to_owned()));
    call(
        &mut session,
        "dir.collapse",
        json!({"path": base.join("sub")}),
    );
    call(
        &mut session,
        "dir.expand",
        json!({"path": base.join("sub")}),
    );
    assert!(names(&mut session).contains(&"    deep.txt".to_owned()));
}

#[test]
fn enter_works_on_an_expanded_directory_below_the_top_level() {
    let (_dir, mut session, base) = tree_project("tree-enter");
    call(
        &mut session,
        "dir.expand",
        json!({"path": base.join("sub")}),
    );
    cursor_on(&mut session, "  inner/");
    call(&mut session, "dir.enter", json!({}));
    assert_eq!(
        current_path(&mut session),
        base.join("sub").join("inner").to_string_lossy()
    );
}

#[test]
fn expand_and_collapse_need_a_directory_entry() {
    let (_dir, mut session, base) = tree_project("tree-errors");
    for method in ["dir.expand", "dir.collapse"] {
        for params in [
            json!({"path": base.join("big.txt")}),
            json!({"path": base.join("nope")}),
        ] {
            assert_eq!(session.dispatch(method, params).unwrap_err().code(), 1001);
        }
    }
    call(&mut session, "doc.close", json!({}));
    assert_eq!(
        session
            .dispatch("dir.expand", json!({}))
            .unwrap_err()
            .code(),
        1001
    );
}

mod props {
    use proptest::prelude::*;

    use super::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(24))]

        /// Enter then up, down a chain of directories and back, returns
        /// the cursor to the entry it was on before each entering.
        #[test]
        fn enter_then_up_restores_the_cursor_at_any_depth(
            picks in proptest::collection::vec((1usize..5, 0usize..5), 1..5),
        ) {
            let (_dir, base) = project(&format!("prop-{}", rand_tag(&picks)));
            let mut session = Session::new();
            call(&mut session, "dir.open", json!({"path": base}));
            let mut path = base.clone();
            let mut visited = Vec::new();
            for (depth, (dirs, extra)) in picks.iter().enumerate() {
                for i in 0..*dirs {
                    fs::create_dir_all(path.join(format!("d{i}"))).unwrap();
                }
                for i in 0..*extra {
                    fs::write(path.join(format!("f{i}")), "x").unwrap();
                }
                call(&mut session, "dir.open", json!({"path": path}));
                let choice = depth % dirs;
                let line = names(&mut session)
                    .iter()
                    .position(|n| *n == format!("d{choice}/"))
                    .unwrap() + 1;
                call(&mut session, "nav.update", json!({"line": line}));
                call(&mut session, "dir.enter", json!({}));
                visited.push(line as u64);
                path = path.join(format!("d{choice}"));
            }
            for line in visited.into_iter().rev() {
                call(&mut session, "dir.up", json!({}));
                prop_assert_eq!(cursor_line(&mut session), line);
            }
        }
    }

    fn rand_tag(picks: &[(usize, usize)]) -> String {
        picks.iter().map(|(a, b)| format!("{a}{b}")).collect()
    }
}

/// `README` (no extension), `arch.md`, `architecture.md`, `notes.txt`,
/// `readme.md` and `docs/` holding `march.md` and `x.rs`.
fn mixed(name: &str) -> (tempfile::TempDir, Session, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-find-{name}-"))
        .tempdir()
        .unwrap();
    let base = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir_all(base.join("docs")).unwrap();
    for f in [
        "README",
        "arch.md",
        "architecture.md",
        "notes.txt",
        "readme.md",
    ] {
        fs::write(base.join(f), "x").unwrap();
    }
    fs::write(base.join("docs/march.md"), "x").unwrap();
    fs::write(base.join("docs/x.rs"), "x").unwrap();
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": base}));
    (temp, session, base)
}

fn at(session: &mut Session, line: u64) {
    call(session, "nav.update", json!({"line": line}));
}

#[test]
fn filter_leaves_only_matching_entries_in_the_document() {
    let (_dir, mut session, _) = mixed("filter");
    call(&mut session, "dir.filter", json!({"text": ".MD"}));
    assert_eq!(
        names(&mut session),
        ["arch.md", "architecture.md", "readme.md"]
    );
    let blocks = call(&mut session, "doc.blocks", json!({}));
    assert_eq!(blocks["blocks"].as_array().unwrap().len(), 3);
    call(&mut session, "dir.filter", json!({"text": "arch"}));
    assert_eq!(names(&mut session), ["arch.md", "architecture.md"]);
}

#[test]
fn clearing_the_filter_restores_entries_and_the_cursor_before_filtering() {
    let (_dir, mut session, _) = mixed("clear");
    let all = names(&mut session);
    let line = all.iter().position(|n| n == "notes.txt").unwrap() as u64 + 1;
    at(&mut session, line);
    call(&mut session, "dir.filter", json!({"text": "arch"}));
    call(&mut session, "dir.filter", json!({"text": "readme"}));
    assert_eq!(cursor_line(&mut session), 2);
    call(&mut session, "dir.filter", json!({"text": ""}));
    assert_eq!(names(&mut session), all);
    assert_eq!(cursor_line(&mut session), line);
    call(&mut session, "dir.filter", json!({"text": "md"}));
    call(&mut session, "dir.filter", json!({}));
    assert_eq!(names(&mut session), all);
}

#[test]
fn the_cursor_stays_on_its_entry_while_it_is_visible() {
    let (_dir, mut session, _) = mixed("keep");
    let line = names(&mut session)
        .iter()
        .position(|n| n == "readme.md")
        .unwrap() as u64
        + 1;
    at(&mut session, line);
    call(&mut session, "dir.filter", json!({"text": ".md"}));
    assert_eq!(cursor_line(&mut session), 3);
}

#[test]
fn filter_needs_a_directory() {
    let (_dir, mut session, base) = mixed("needs");
    call(
        &mut session,
        "doc.open",
        json!({"path": base.join("notes.txt")}),
    );
    for (method, params) in [
        ("dir.filter", json!({"text": "a"})),
        ("dir.filter", json!({"text": "a", "mode": "fuzzy"})),
        ("dir.find", json!({"text": "a", "direction": "next"})),
    ] {
        let e = session.dispatch(method, params).unwrap_err();
        assert_eq!(e.code(), 1001, "{method}");
    }
}

#[test]
fn fuzzy_filter_keeps_the_names_holding_the_letters_in_order_in_listing_order() {
    let (_dir, mut session, _) = mixed("fuzzy");
    let all = names(&mut session);
    call(
        &mut session,
        "dir.filter",
        json!({"text": "ac", "mode": "fuzzy"}),
    );
    assert_eq!(names(&mut session), ["arch.md", "architecture.md"]);
    let blocks = call(&mut session, "doc.blocks", json!({}));
    assert_eq!(blocks["blocks"].as_array().unwrap().len(), 2);
    call(
        &mut session,
        "dir.filter",
        json!({"text": "ac", "mode": "substring"}),
    );
    assert!(names(&mut session).is_empty());
    call(&mut session, "dir.filter", json!({"text": ""}));
    assert_eq!(names(&mut session), all);
}

#[test]
fn fuzzy_filter_is_smart_case_and_leaves_the_order_to_the_listing() {
    let (_dir, mut session, _) = mixed("fuzzy-case");
    call(
        &mut session,
        "dir.filter",
        json!({"text": "rdm", "mode": "fuzzy"}),
    );
    assert_eq!(names(&mut session), ["README", "readme.md"]);
    call(
        &mut session,
        "dir.filter",
        json!({"text": "RD", "mode": "fuzzy"}),
    );
    assert_eq!(names(&mut session), ["README"]);
    call(
        &mut session,
        "dir.filter",
        json!({"text": "arm", "mode": "fuzzy"}),
    );
    assert_eq!(names(&mut session), ["arch.md", "architecture.md"]);
}

#[test]
fn fuzzy_filter_keeps_the_parents_of_a_match_in_an_expanded_directory() {
    let (_dir, mut session, _) = mixed("fuzzy-tree");
    call(&mut session, "dir.expand", json!({"path": "docs"}));
    call(
        &mut session,
        "dir.filter",
        json!({"text": "mrc", "mode": "fuzzy"}),
    );
    assert_eq!(names(&mut session), ["docs/", "  march.md"]);
    call(
        &mut session,
        "dir.filter",
        json!({"text": "xr", "mode": "fuzzy"}),
    );
    assert_eq!(names(&mut session), ["docs/", "  x.rs"]);
}

#[test]
fn omitting_the_mode_is_substring() {
    let (_dir, mut session, _) = mixed("mode-default");
    call(&mut session, "dir.filter", json!({"text": "ac"}));
    assert!(names(&mut session).is_empty());
}

#[test]
fn clearing_a_fuzzy_filter_restores_the_cursor_across_mode_changes() {
    let (_dir, mut session, _) = mixed("fuzzy-clear");
    let all = names(&mut session);
    let line = all.iter().position(|n| n == "notes.txt").unwrap() as u64 + 1;
    at(&mut session, line);
    call(
        &mut session,
        "dir.filter",
        json!({"text": "ac", "mode": "fuzzy"}),
    );
    call(&mut session, "dir.filter", json!({"text": "readme"}));
    call(
        &mut session,
        "dir.filter",
        json!({"text": "rm", "mode": "fuzzy"}),
    );
    call(&mut session, "dir.filter", json!({"text": ""}));
    assert_eq!(names(&mut session), all);
    assert_eq!(cursor_line(&mut session), line);
}

#[test]
fn find_moves_the_cursor_to_the_next_match_and_leaves_the_list() {
    let (_dir, mut session, _) = mixed("find");
    let all = names(&mut session);
    let generation = call(&mut session, "session.info", json!({}))["generation"]
        .as_u64()
        .unwrap();
    let r = call(
        &mut session,
        "dir.find",
        json!({"text": "arch", "direction": "next"}),
    );
    let line = all.iter().position(|n| n == "arch.md").unwrap() as u64 + 1;
    assert_eq!(r["location"]["pos"]["line"], line);
    assert_eq!(cursor_line(&mut session), line);
    assert_eq!(names(&mut session), all);
    let info = call(&mut session, "session.info", json!({}));
    assert!(info["generation"].as_u64().unwrap() > generation);
    assert_eq!(
        call(&mut session, "nav.history", json!({}))["entries"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn find_wraps_around_in_both_directions() {
    let (_dir, mut session, _) = mixed("wrap");
    let all = names(&mut session);
    let line_of = |n: &str| all.iter().position(|x| x == n).unwrap() as u64 + 1;
    let find = |s: &mut Session, d: &str| {
        call(s, "dir.find", json!({"text": "arch", "direction": d}));
        cursor_line(s)
    };
    assert_eq!(find(&mut session, "next"), line_of("arch.md"));
    assert_eq!(find(&mut session, "next"), line_of("architecture.md"));
    assert_eq!(find(&mut session, "next"), line_of("arch.md"));
    assert_eq!(find(&mut session, "prev"), line_of("architecture.md"));
    at(&mut session, line_of("arch.md"));
    assert_eq!(find(&mut session, "prev"), line_of("architecture.md"));
}

#[test]
fn find_after_filter_only_considers_visible_entries() {
    let (_dir, mut session, _) = mixed("both");
    let all = names(&mut session);
    call(&mut session, "dir.filter", json!({"text": ".md"}));
    let r = call(
        &mut session,
        "dir.find",
        json!({"text": "readme", "direction": "next"}),
    );
    assert_eq!(r["location"]["pos"]["line"], 3);
    assert_eq!(names(&mut session)[2], "readme.md");
    assert!(all.contains(&"README".to_owned()));
    let e = session
        .dispatch("dir.find", json!({"text": "notes", "direction": "next"}))
        .unwrap_err();
    assert_eq!(e.code(), 1002);
    assert_eq!(e.kind(), "dir.no_match");
}

#[test]
fn find_needs_text() {
    let (_dir, mut session, _) = mixed("empty");
    let e = session
        .dispatch("dir.find", json!({"text": "", "direction": "next"}))
        .unwrap_err();
    assert_eq!(e.code(), -32602);
}

#[test]
fn filter_over_an_expanded_tree_keeps_parents_of_matches_and_survives_relists() {
    let (_dir, mut session, _) = mixed("tree");
    call(&mut session, "dir.expand", json!({"path": "docs"}));
    call(&mut session, "dir.filter", json!({"text": "march"}));
    assert_eq!(names(&mut session), ["docs/", "  march.md"]);
    call(
        &mut session,
        "dir.find",
        json!({"text": "march", "direction": "next"}),
    );
    assert_eq!(cursor_line(&mut session), 2);
    call(&mut session, "dir.toggle_hidden", json!({}));
    assert_eq!(names(&mut session), ["docs/", "  march.md"]);
    call(&mut session, "dir.collapse", json!({"path": "docs"}));
    assert!(names(&mut session).is_empty());
    call(&mut session, "dir.filter", json!({"text": ""}));
    assert_eq!(names(&mut session).len(), 6);
}

#[test]
fn entering_a_directory_lists_it_unfiltered() {
    let (_dir, mut session, _) = mixed("enter");
    call(&mut session, "dir.filter", json!({"text": "doc"}));
    call(&mut session, "dir.enter", json!({}));
    assert_eq!(names(&mut session), ["march.md", "x.rs"]);
    call(&mut session, "dir.up", json!({}));
    assert_eq!(names(&mut session).len(), 6);
}

#[test]
fn doc_open_on_a_directory_opens_the_directory_document_dir_open_makes() {
    let (_dir, base) = project("docopen");
    let mut session = Session::new();
    let info = call(&mut session, "doc.open", json!({"path": base}));
    assert_eq!(info["kind"], "directory");
    let via_doc_open = names(&mut session);
    call(&mut session, "dir.open", json!({"path": base}));
    assert_eq!(via_doc_open, names(&mut session));
    assert!(via_doc_open.contains(&"sub/".to_string()));
}

#[test]
fn doc_open_on_a_directory_takes_a_trailing_slash() {
    let (_dir, base) = project("docopen-slash");
    let mut session = Session::new();
    let slash = format!("{}/", base.display());
    let info = call(&mut session, "doc.open", json!({"path": slash}));
    assert_eq!(info["kind"], "directory");
    assert_eq!(info["path"], base.to_str().unwrap());
}

#[test]
fn doc_open_on_a_missing_directory_is_not_found() {
    let (_dir, base) = project("docopen-missing");
    let mut session = Session::new();
    let error = session
        .dispatch("doc.open", json!({"path": base.join("nope/")}))
        .unwrap_err();
    assert_eq!(error.code(), 1001);
}
