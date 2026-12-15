//! `nav.back` lands on the row that holds the place: a location in the
//! second source line of a paragraph that is drawn as one joined row
//! puts the cursor on that row (the row of the paragraph's first source
//! line), not on the row after it, and reports the line the place is on.

mod mouse_common;

use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use mouse_common::{caps, file, ok};
use pathlamp_core::Session;
use pathlamp_core::command::Event as Published;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use proptest::prelude::*;
use serde_json::{Value, json};

/// Lines 3 and 4 are one paragraph, drawn as one row at 60 columns.
const JOINED: &str = "# Title\n\nalpha beta gamma\ndelta epsilon zeta\n\nlast paragraph\n\nmore\n";

/// The byte range of source lines 3 and 4 of [`JOINED`].
fn paragraph() -> std::ops::Range<usize> {
    let start = JOINED.find("alpha").unwrap();
    start..JOINED.find("\n\nlast").unwrap()
}

fn viewing(text: &str, width: u16, height: u16) -> (EventLoop, PathBuf, tempfile::TempDir) {
    let (tmp, path) = file("doc.md", text);
    // pathlamp reports canonical paths (`/private/var`, not `/var`, on macOS).
    let path = path.canonicalize().unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let mut view = EventLoop::new(
        session,
        Client::new_virtual(caps(false)),
        Size { width, height },
    );
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    (view, path, tmp)
}

fn cursor(view: &mut EventLoop) -> Value {
    ok(view, "view.cursor", json!({}))
}

fn line_of(value: &Value) -> u64 {
    value["line"]
        .as_u64()
        .unwrap_or_else(|| panic!("line in {value}"))
}

#[test]
fn back_after_goto_shows_the_row_and_line_of_the_place_in_a_joined_paragraph() {
    let (mut view, path, _tmp) = viewing(JOINED, 60, 12);
    let (_tmp, other) = file("other.md", "# Other\n\nbody of other\n");
    // Column cursor on `e` of `epsilon`, a character of source line 4.
    ok(&mut view, "view.column", json!({"enabled": true}));
    let placed = ok(&mut view, "view.cursor", json!({"line": 4, "col": 7}));
    let recorded = placed["offset"].as_u64().unwrap() as usize;
    assert!(paragraph().contains(&recorded), "{placed}");
    ok(
        &mut view,
        "nav.goto",
        json!({"path": other.to_str().unwrap()}),
    );
    ok(&mut view, "nav.back", json!({}));
    let back = cursor(&mut view);
    assert_eq!(
        back["index"], placed["index"],
        "the row that holds offset {recorded}: {back}"
    );
    assert_eq!(line_of(&back), 4, "the line the offset is on: {back}");
    let row = JOINED.find("alpha").unwrap()..JOINED.find("zeta").unwrap() + "zeta".len();
    assert!(row.contains(&recorded), "the row's source range");
    assert_eq!(
        path.to_str().unwrap(),
        ok(&mut view, "doc.info", json!({}))["path"]
    );
}

#[test]
fn h_after_goto_shows_the_row_and_line_of_the_place_in_a_joined_paragraph() {
    let (mut view, _, _tmp) = viewing(JOINED, 60, 12);
    let (_tmp, other) = file("other.md", "# Other\n\nbody of other\n");
    ok(&mut view, "view.column", json!({"enabled": true}));
    let placed = ok(&mut view, "view.cursor", json!({"line": 4, "col": 7}));
    ok(
        &mut view,
        "nav.goto",
        json!({"path": other.to_str().unwrap()}),
    );
    send(&mut view, &["H"]);
    let back = cursor(&mut view);
    assert_eq!(back["index"], placed["index"], "{back}");
    assert_eq!(line_of(&back), 4, "{back}");
}

fn send(view: &mut EventLoop, keys: &[&str]) {
    for key in keys {
        view.sender()
            .send(Event::Key(pathlamp_keymap::parse(key).unwrap()))
            .unwrap();
        ok(view, "job.list", json!({}));
    }
}

fn wait_idle(view: &mut EventLoop) {
    loop {
        let jobs = ok(view, "job.list", json!({}));
        if jobs["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .all(|job| job["state"] != "running")
        {
            return;
        }
        std::thread::yield_now();
    }
}

/// A project with `notes.md` (source lines 3 and 4 are one row) and
/// `lib.rs` defining `frobnicate` once, indexed.
fn indexed_project() -> (EventLoop, tempfile::TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-back-row-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(
        dir.join("notes.md"),
        "# Notes\n\nintro words here\nsee frobnicate now\n\nlast paragraph\n\nmore\n",
    )
    .unwrap();
    std::fs::write(dir.join("lib.rs"), "pub fn frobnicate() {}\n").unwrap();
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    let finished: Receiver<Published> = session
        .registry()
        .bus()
        .subscribe_in_process("sym.finished");
    let size = Size {
        width: 80,
        height: 12,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps(false)), size);
    view.open(dir.join("notes.md").to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.draw().unwrap();
    ok(
        &mut view,
        "sym.index",
        json!({"path": dir.to_str().unwrap()}),
    );
    while finished.try_recv().is_err() {
        ok(&mut view, "job.list", json!({}));
    }
    wait_idle(&mut view);
    (view, tmp)
}

#[test]
fn back_from_a_definition_shows_the_row_and_line_of_the_place_in_a_joined_paragraph() {
    let (mut view, _tmp) = indexed_project();
    // `f` of `frobnicate`, a character of source line 4.
    ok(&mut view, "view.column", json!({"enabled": true}));
    let placed = ok(&mut view, "view.cursor", json!({"line": 4, "col": 5}));
    assert_eq!(line_of(&placed), 4, "{placed}");
    send(&mut view, &["g", "d"]);
    wait_idle(&mut view);
    let there = ok(&mut view, "doc.info", json!({}));
    assert!(
        there["path"].as_str().unwrap().ends_with("lib.rs"),
        "{there}"
    );
    send(&mut view, &["H"]);
    wait_idle(&mut view);
    let here = ok(&mut view, "doc.info", json!({}));
    assert!(
        here["path"].as_str().unwrap().ends_with("notes.md"),
        "{here}"
    );
    let back = cursor(&mut view);
    assert_eq!(back["index"], placed["index"], "{back}");
    assert_eq!(line_of(&back), 4, "{back}");
}

/// A document of paragraphs: plain ones of one line, joined ones of two
/// lines that are one row at every width from 20 (each line is at most
/// nine characters). Returns the text and, per paragraph, its first
/// source line (1-based) and its byte range.
fn build(paragraphs: &[(bool, Vec<String>)]) -> (String, Vec<(usize, std::ops::Range<usize>)>) {
    let mut text = String::new();
    let mut spans = Vec::new();
    let mut line = 1;
    for (joined, words) in paragraphs {
        let start = text.len();
        let lines: Vec<&String> = if *joined {
            words.iter().take(2).collect()
        } else {
            words.iter().take(1).collect()
        };
        let first = line;
        for (n, word) in lines.iter().enumerate() {
            if n > 0 {
                text.push('\n');
            }
            text.push_str(word);
            line += 1;
        }
        spans.push((first, start..text.len()));
        text.push_str("\n\n");
        line += 1;
    }
    (text, spans)
}

fn paragraphs() -> impl Strategy<Value = Vec<(bool, Vec<String>)>> {
    prop::collection::vec(
        (any::<bool>(), prop::collection::vec("[a-z]{1,9}", 2..=2)),
        1..8,
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Following a location puts the cursor on the row whose source
    /// range contains the offset, and reports the offset's line.
    #[test]
    fn following_a_location_lands_on_the_row_that_holds_it(
        paras in paragraphs(),
        width in 20u16..=200,
        pick in any::<prop::sample::Index>(),
        within in any::<prop::sample::Index>(),
    ) {
        let (text, spans) = build(&paras);
        let (first, range) = &spans[pick.index(spans.len())];
        let letters: Vec<usize> = range.clone().filter(|&at| text.as_bytes()[at] != b'\n').collect();
        let offset = letters[within.index(letters.len())];
        let (mut view, _, _tmp) = viewing(&text, width, 12);
        // The column cursor on the character at the offset, as the line and
        // column of its source line.
        let line = text[..offset].matches('\n').count() + 1;
        let col = offset - text[..offset].rfind('\n').map_or(0, |n| n + 1) + 1;
        ok(&mut view, "view.column", json!({"enabled": true}));
        let placed = ok(&mut view, "view.cursor", json!({"line": line, "col": col}));
        prop_assert_eq!(placed["offset"].as_u64().unwrap() as usize, offset);
        let (_tmp, other) = file("other.md", "# Other\n\nbody of other\n");
        ok(&mut view, "nav.goto", json!({"path": other.to_str().unwrap()}));
        ok(&mut view, "nav.back", json!({}));
        let got = cursor(&mut view);
        prop_assert_eq!(got["index"].clone(), placed["index"].clone(), "offset {} in {:?}: {}", offset, text, got);
        prop_assert_eq!(line_of(&got) as usize, line, "offset {} in {:?}: {}", offset, text, got);
        prop_assert!(line >= *first);
    }
}
