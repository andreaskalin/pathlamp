//! Going through the history to a place in a directory that now shows
//! less than it did, filtered or with a folder collapsed: the location
//! reached is in the listing, and the entry is kept, so that the place is
//! there again when the listing shows it.
//!
//! `nav.history` may list the place as it was, so only the location
//! reached is compared with the listing.

mod places_support;

use pathlamp_core::Session;
use places_support::{call, current, outside};
use serde_json::{Value, json};

struct Tree {
    _dir: tempfile::TempDir,
    root: String,
}

impl Tree {
    /// A directory of the empty files `files`, folders made as needed.
    fn new(files: impl IntoIterator<Item = String>) -> Tree {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-filtered-directory-")
            .tempdir()
            .unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        for file in files {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        let root = root.to_string_lossy().into_owned();
        Tree { _dir: dir, root }
    }

    fn file(&self, name: &str) -> String {
        format!("{}/{name}", self.root)
    }
}

/// `nav.update` to `line` and column `col` of the current document.
fn cursor(session: &mut Session, line: usize, col: usize, top_line: usize) {
    let at = json!({"line": line, "col": col, "top_line": top_line});
    call(session, "nav.update", at);
}

/// The location `method` reaches, which is the current one and a place in
/// the listing.
fn reach(session: &mut Session, method: &str, params: Value) -> Value {
    let reached = call(session, method, params);
    assert_eq!(current(session), reached, "{method}");
    assert_eq!(outside(session, &reached), None, "{method} reached");
    reached
}

/// Thirty files, the listing left at line 25 (view from line 20) for one
/// of them, then opened again and filtered to the one entry `f12`. The
/// history is that place, the file, and the listing now.
fn filtered(mark: bool) -> (Tree, Session) {
    let tree = Tree::new((1..=30).map(|n| format!("f{n:02}")));
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": tree.root}));
    cursor(&mut session, 25, 1, 20);
    if mark {
        call(&mut session, "mark.set", json!({"name": "a"}));
    }
    call(&mut session, "doc.open", json!({"path": tree.file("f01")}));
    call(&mut session, "dir.open", json!({"path": tree.root}));
    call(&mut session, "dir.filter", json!({"text": "f12"}));
    (tree, session)
}

#[test]
fn back_to_an_entry_of_a_filtered_directory_goes_to_a_place_in_the_listing() {
    let (tree, mut session) = filtered(false);

    let reached = reach(&mut session, "nav.back", json!({"count": 2}));

    assert_eq!(reached["path"], tree.root.as_str(), "{reached}");
    assert_eq!(reached["pos"]["line"], 1, "of one line: {reached}");
}

#[test]
fn the_entry_left_again_while_filtered_gives_its_line_once_the_filter_is_cleared() {
    let (_tree, mut session) = filtered(false);
    reach(&mut session, "nav.back", json!({"count": 2}));
    reach(&mut session, "nav.forward", json!({"count": 2}));
    call(&mut session, "dir.filter", json!({"text": ""}));

    let reached = reach(&mut session, "nav.back", json!({"count": 2}));

    assert_eq!(reached["pos"]["line"], 25, "{reached}");
}

/// The line `nav.history` gives for the entry `index`.
fn listed(session: &mut Session, index: usize) -> Value {
    let history = call(session, "nav.history", json!({}));
    history["entries"][index]["location"]["pos"]["line"].clone()
}

#[test]
fn the_entry_reached_while_filtered_is_listed_as_recorded() {
    let (_tree, mut session) = filtered(false);
    reach(&mut session, "nav.back", json!({"count": 2}));

    assert_eq!(listed(&mut session, 0), 25);
}

#[test]
fn an_entry_whose_file_was_closed_is_listed_as_recorded() {
    let (tree, mut session) = filtered(false);
    call(&mut session, "nav.back", json!({}));
    call(&mut session, "doc.close", json!({"path": tree.file("f01")}));
    assert_eq!(current(&mut session)["path"], tree.root.as_str());

    let history = call(&mut session, "nav.history", json!({}));
    let entry = &history["entries"][1]["location"];
    assert_eq!(history["index"], 1);
    assert_eq!(entry["path"], tree.file("f01").as_str());
}

#[test]
fn jumping_to_an_entry_of_a_filtered_directory_goes_to_a_place_and_keeps_it() {
    let (_tree, mut session) = filtered(false);

    let reached = reach(&mut session, "nav.jump", json!({"index": 0}));
    assert_eq!(reached["pos"]["line"], 1, "of one line: {reached}");
    reach(&mut session, "nav.jump", json!({"index": 2}));
    call(&mut session, "dir.filter", json!({"text": ""}));

    let reached = reach(&mut session, "nav.jump", json!({"index": 0}));
    assert_eq!(reached["pos"]["line"], 25, "{reached}");
}

#[test]
fn a_mark_in_a_filtered_directory_goes_to_a_place_in_the_listing_and_is_kept() {
    let (_tree, mut session) = filtered(true);

    let reached = reach(&mut session, "mark.jump", json!({"name": "a"}));
    assert_eq!(reached["pos"]["line"], 1, "of one line: {reached}");
    call(&mut session, "dir.filter", json!({"text": ""}));

    let reached = reach(&mut session, "mark.jump", json!({"name": "a"}));
    assert_eq!(reached["pos"]["line"], 25, "{reached}");
}

/// The folder `a/` of thirty files and two files beside it. The listing,
/// `a/` expanded, is left at line 25 by a jump to its own first line, and
/// `a/` then collapsed: three lines.
fn collapsed() -> (Tree, Session) {
    let inner = (1..=30).map(|n| format!("a/x{n:02}"));
    let tree = Tree::new(inner.chain(["y1".to_owned(), "y2".to_owned()]));
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": tree.root}));
    call(&mut session, "dir.expand", json!({"path": "a"}));
    cursor(&mut session, 25, 1, 20);
    call(
        &mut session,
        "nav.goto",
        json!({"path": tree.root, "line": 1}),
    );
    call(&mut session, "dir.collapse", json!({"path": "a"}));
    (tree, session)
}

#[test]
fn back_to_an_entry_in_a_collapsed_folder_goes_to_a_place_in_the_listing() {
    let (tree, mut session) = collapsed();

    let reached = reach(&mut session, "nav.back", json!({}));

    assert_eq!(reached["path"], tree.root.as_str(), "{reached}");
}

#[test]
fn the_entry_left_again_while_collapsed_gives_its_line_once_the_folder_is_expanded() {
    let (_tree, mut session) = collapsed();
    reach(&mut session, "nav.back", json!({}));
    reach(&mut session, "nav.forward", json!({}));
    call(&mut session, "dir.expand", json!({"path": "a"}));

    let reached = reach(&mut session, "nav.back", json!({}));

    assert_eq!(reached["pos"]["line"], 25, "{reached}");
}

/// The entry is at line 5, column 3, below the folder `a/`, which is then
/// expanded above it.
#[test]
fn after_a_folder_is_expanded_above_it_the_place_back_reaches_is_one_place() {
    let files = [
        "a/x1", "a/x2", "bbbbbbbb", "cccccccc", "dddddddd", "eeeeeeee",
    ];
    let tree = Tree::new(files.map(str::to_owned));
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": tree.root}));
    cursor(&mut session, 5, 3, 1);
    call(
        &mut session,
        "nav.goto",
        json!({"path": tree.root, "line": 1}),
    );
    call(&mut session, "dir.expand", json!({"path": "a"}));

    // `reach` compares offset, line and column with the listing.
    reach(&mut session, "nav.back", json!({}));
}
