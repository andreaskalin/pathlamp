//! Going to the history entry of a closed directory lists it again
//! (P103, `docs/decisions.md`): the listing can be another one than the
//! entry was made in, and the location is a place in the new one.

use pathlamp_core::Session;
use serde_json::{Value, json};

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// A directory of `d/x.txt`, `a.txt`, `b.txt` and `c.txt`, and its path.
fn directory() -> (tempfile::TempDir, String) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-closed-directory-")
        .tempdir()
        .unwrap();
    let root = std::fs::canonicalize(tmp.path()).unwrap();
    std::fs::create_dir(root.join("d")).unwrap();
    for name in ["d/x.txt", "a.txt", "b.txt", "c.txt"] {
        std::fs::write(root.join(name), "one\ntwo\n").unwrap();
    }
    let root = root.to_str().unwrap().to_owned();
    (tmp, root)
}

/// The listing of `root` with the cursor on `line`, left for `a.txt`,
/// and closed.
fn left_at(session: &mut Session, root: &str, line: usize) {
    call(
        session,
        "nav.update",
        json!({"line": line, "top_line": 2, "hscroll": 1}),
    );
    call(
        session,
        "nav.goto",
        json!({"path": format!("{root}/a.txt")}),
    );
    call(session, "doc.close", json!({"path": root}));
}

/// Goes back to the listing; checks that the location is a place in its
/// text, and returns it.
fn back(session: &mut Session) -> Value {
    let location = call(session, "nav.back", json!({}));
    let document = session.current_document().unwrap();
    let pos = &location["pos"];
    let resolved = document
        .text
        .resolve(&pathlamp_text::PosSpec::at_line_col(
            pos["line"].as_u64().unwrap() as usize,
            pos["col"].as_u64().unwrap() as usize,
        ))
        .unwrap();
    assert_eq!(json!(resolved), *pos, "the offset is the line's");
    location
}

#[test]
fn an_unchanged_directory_is_shown_at_the_line_and_view_left() {
    let (_tmp, root) = directory();
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": root}));
    left_at(&mut session, &root, 3);
    let location = back(&mut session);
    assert_eq!(location["pos"]["line"], 3);
    assert_eq!(location["view"], json!({"top_line": 2, "hscroll": 1}));
}

#[test]
fn a_line_past_the_end_of_the_new_listing_is_its_last_line() {
    let (_tmp, root) = directory();
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": root}));
    left_at(&mut session, &root, 4);
    std::fs::remove_file(format!("{root}/b.txt")).unwrap();
    assert_eq!(back(&mut session)["pos"]["line"], 3);
}

#[test]
fn the_position_is_of_the_new_listing_when_names_above_it_changed() {
    let (_tmp, root) = directory();
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": root}));
    left_at(&mut session, &root, 4);
    std::fs::rename(format!("{root}/b.txt"), format!("{root}/b-longer.txt")).unwrap();
    assert_eq!(back(&mut session)["pos"]["line"], 4);
}

#[test]
fn a_directory_that_is_gone_is_an_error_and_nothing_moves() {
    let (_tmp, root) = directory();
    let sub = format!("{root}/d");
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": sub}));
    call(
        &mut session,
        "nav.goto",
        json!({"path": format!("{root}/a.txt")}),
    );
    call(&mut session, "doc.close", json!({"path": sub}));
    std::fs::remove_dir_all(&sub).unwrap();
    let before = call(&mut session, "nav.history", json!({}));
    assert!(session.dispatch("nav.back", json!({})).is_err());
    assert_eq!(call(&mut session, "nav.history", json!({})), before);
}
