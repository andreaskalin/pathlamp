//! The row of the current entry in the history pane, and what
//! `nav.history` gives for that entry, say the line the cursor is on. The
//! other rows, and where back and forward go, are those of the entries as
//! they were left.
//!
//! The viewer is 80 columns by 15 rows; an open history pane takes the
//! first 32. `f1.txt` .. `f3.txt` hold `row 1` to `row 60`; the session
//! has jumped to line 20 of the second and then to line 30 of the third,
//! which is then the top row.

use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_core::runtime::{Mouse, MouseButton};
use pathlamp_layout::Glyphs;
use pathlamp_term::{Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

struct Viewer {
    view: EventLoop,
    _tmp: tempfile::TempDir,
}

fn viewing() -> Viewer {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-history-line-")
        .tempdir()
        .unwrap();
    let text: String = (1..=60).map(|n| format!("row {n}\n")).collect();
    let paths = [1, 2, 3].map(|n| tmp.path().join(format!("f{n}.txt")));
    for path in &paths {
        std::fs::write(path, &text).unwrap();
    }
    let caps = detect(
        &|_| None,
        &Overrides {
            mouse: Some(true),
            ..Overrides::default()
        },
    )
    .caps;
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 80,
        height: 15,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
    view.open(paths[0].to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.draw().unwrap();
    let mut viewer = Viewer { view, _tmp: tmp };
    viewer.ok("nav.goto", json!({"path": paths[1], "line": 20}));
    viewer.ok("nav.goto", json!({"path": paths[2], "line": 30}));
    viewer
}

/// The last component of a path, as a row of the pane names it.
fn name(path: &Value) -> String {
    path.as_str()
        .unwrap()
        .rsplit('/')
        .next()
        .unwrap()
        .to_owned()
}

impl Viewer {
    fn ok(&mut self, method: &str, params: Value) -> Value {
        let (reply, answer) = mpsc::channel();
        self.view
            .sender()
            .send(Event::Command {
                method: method.into(),
                params,
                reply: Some(reply),
            })
            .unwrap();
        loop {
            self.view.turn().unwrap();
            if let Ok(result) = answer.try_recv() {
                return result.unwrap_or_else(|e| panic!("{method}: {}", e.message()));
            }
        }
    }

    /// The file and line the session is at.
    fn here(&mut self) -> (String, u64) {
        let info = self.ok("session.info", json!({}));
        let location = &info["location"];
        (
            name(&location["path"]),
            location["pos"]["line"].as_u64().unwrap(),
        )
    }

    /// Opens the history pane and leaves the document the focus.
    fn open_pane(&mut self) {
        self.ok("pane.toggle", json!({"name": "history"}));
        self.ok("pane.focus", json!({"name": "document"}));
    }

    /// The rows the pane draws, in its first 31 columns, below the title.
    fn rows(&mut self) -> Vec<String> {
        let screen = self.ok("view.render", json!({}));
        screen["lines"]
            .as_array()
            .unwrap()
            .iter()
            .skip(2)
            .take(12)
            .map(|row| {
                let row: String = row.as_str().unwrap().chars().take(31).collect();
                row.trim_end().to_owned()
            })
            .filter(|row| !row.is_empty())
            .collect()
    }

    /// The entries of `nav.history` as the pane would list them.
    fn entries(&mut self) -> Vec<String> {
        let history = self.ok("nav.history", json!({}));
        let current = history["index"].as_u64().unwrap();
        history["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| {
                let location = &entry["location"];
                let marker = if entry["index"] == current { '*' } else { ' ' };
                format!(
                    "{marker}{}:{}",
                    name(&location["path"]),
                    location["pos"]["line"]
                )
            })
            .collect()
    }

    fn keys(&mut self, keys: &str) {
        self.ok("keys.feed", json!({ "keys": keys }));
    }

    /// A left click right of the text, on the row `row` of the screen
    /// (from 1; the second is the first of the document).
    fn click(&mut self, row: u16) {
        let button = MouseButton::Left;
        self.view
            .sender()
            .send(Event::Mouse(Mouse::Click {
                button,
                col: 70,
                row,
            }))
            .unwrap();
        self.view.turn().unwrap();
    }

    fn search(&mut self, pattern: &str) {
        self.ok(
            "search.start",
            json!({"pattern": pattern, "mode": "plain", "case": "smart", "word": false}),
        );
        self.ok("search.accept", json!({}));
    }

    /// Makes the list of the lines of the current file with `row 1` in
    /// them, which becomes current: rows 1 and 10 to 19.
    fn list(&mut self) {
        self.ok(
            "search.filter_lines",
            json!({"pattern": "row 1", "mode": "plain", "case": "smart", "word": false}),
        );
    }
}

/// Where `method` takes the reader.
fn went(viewer: &mut Viewer, method: &str) -> (String, u64) {
    viewer.ok(method, json!({}));
    viewer.here()
}

fn at(file: &str, line: u64) -> (String, u64) {
    (file.to_owned(), line)
}

#[test]
fn after_motions_the_other_rows_stay_and_back_and_forward_go_where_they_went() {
    let mut viewer = viewing();
    viewer.open_pane();
    // The first `j` also takes the cursor clear of the top rows.
    viewer.keys("j j");
    assert_eq!(viewer.here(), at("f3.txt", 33));
    assert_eq!(viewer.rows()[..2], [" f1.txt:1", " f2.txt:20"]);
    assert_eq!(viewer.entries()[..2], [" f1.txt:1", " f2.txt:20"]);

    assert_eq!(went(&mut viewer, "nav.back"), at("f2.txt", 20));
    assert_eq!(viewer.rows(), [" f1.txt:1", "*f2.txt:20", " f3.txt:33"]);
    assert_eq!(viewer.entries(), [" f1.txt:1", "*f2.txt:20", " f3.txt:33"]);
    assert_eq!(went(&mut viewer, "nav.back"), at("f1.txt", 1));
    assert_eq!(went(&mut viewer, "nav.forward"), at("f2.txt", 20));
    assert_eq!(went(&mut viewer, "nav.forward"), at("f3.txt", 33));
}

#[test]
fn after_a_search_back_and_forward_go_where_they_went() {
    let mut viewer = viewing();
    viewer.open_pane();
    viewer.search("row 4");
    assert_eq!(viewer.here(), at("f3.txt", 40));
    viewer.ok("search.next", json!({}));
    assert_eq!(viewer.here(), at("f3.txt", 41));

    assert_eq!(went(&mut viewer, "nav.back"), at("f3.txt", 30));
    assert_eq!(
        viewer.rows(),
        [" f1.txt:1", " f2.txt:20", "*f3.txt:30", " f3.txt:41"]
    );
    assert_eq!(went(&mut viewer, "nav.back"), at("f2.txt", 20));
    assert_eq!(went(&mut viewer, "nav.forward"), at("f3.txt", 30));
    assert_eq!(went(&mut viewer, "nav.forward"), at("f3.txt", 41));
}

#[test]
fn after_a_click_back_and_forward_go_where_they_went() {
    let mut viewer = viewing();
    viewer.open_pane();
    viewer.click(6);
    assert_eq!(viewer.here(), at("f3.txt", 34));

    assert_eq!(went(&mut viewer, "nav.back"), at("f2.txt", 20));
    assert_eq!(viewer.rows(), [" f1.txt:1", "*f2.txt:20", " f3.txt:34"]);
    assert_eq!(went(&mut viewer, "nav.forward"), at("f3.txt", 34));
}

#[test]
fn from_a_list_back_and_forward_go_where_they_went() {
    let mut viewer = viewing();
    viewer.list();
    viewer.keys("j j");
    assert_eq!(viewer.here().1, 3);

    assert_eq!(went(&mut viewer, "nav.back"), at("f3.txt", 30));
    assert_eq!(went(&mut viewer, "nav.forward").1, 3);
}

#[test]
fn a_motion_leaves_the_cursor_of_the_pane_on_its_row() {
    let mut viewer = viewing();
    viewer.open_pane();
    viewer.ok("pane.move", json!({"name": "history", "index": 0}));
    viewer.keys("j j");
    let stays = json!({"name": "history", "direction": "next", "count": 0});
    assert_eq!(viewer.ok("pane.move", stays)["index"], 0);
}

/// Whether the history pane is open while the reader moves, or is opened
/// once they have.
#[derive(Debug, Clone, Copy)]
enum Opened {
    Before,
    After,
}

/// In a fresh viewer, `moved` leaves the reader on a line: the current row
/// of the pane and the current entry of `nav.history` say it. `entries`
/// are all of them, as they are then.
fn says_the_line(moved: fn(&mut Viewer), line: u64, entries: &[&str]) {
    for opened in [Opened::Before, Opened::After] {
        let mut viewer = viewing();
        if let Opened::Before = opened {
            viewer.open_pane();
        }
        moved(&mut viewer);
        assert_eq!(viewer.here().1, line, "{opened:?}");
        if let Opened::After = opened {
            assert_eq!(viewer.entries(), entries, "nav.history, {opened:?}");
            viewer.open_pane();
        }
        assert_eq!(viewer.rows(), entries, "the pane, {opened:?}");
        assert_eq!(viewer.entries(), entries, "nav.history, {opened:?}");
    }
}

#[test]
fn after_motions_in_a_file() {
    says_the_line(
        |viewer| viewer.keys("j j"),
        33,
        &[" f1.txt:1", " f2.txt:20", "*f3.txt:33"],
    );
}

/// The accepted search is an entry of its own, and the next match none.
#[test]
fn after_a_search_in_a_file() {
    says_the_line(
        |viewer| {
            viewer.search("row 4");
            viewer.ok("search.next", json!({}));
        },
        41,
        &[" f1.txt:1", " f2.txt:20", " f3.txt:30", "*f3.txt:41"],
    );
}

#[test]
fn after_a_click_in_a_file() {
    says_the_line(
        |viewer| viewer.click(6),
        34,
        &[" f1.txt:1", " f2.txt:20", "*f3.txt:34"],
    );
}

#[test]
fn after_motions_in_a_list() {
    says_the_line(
        |viewer| {
            viewer.list();
            viewer.keys("j j");
        },
        3,
        &[" f1.txt:1", " f2.txt:20", " f3.txt:30", "*f3.txt:3"],
    );
}

#[test]
fn after_a_search_in_a_list() {
    says_the_line(
        |viewer| {
            viewer.list();
            viewer.search("row 1");
            viewer.ok("search.next", json!({}));
        },
        2,
        &[" f1.txt:1", " f2.txt:20", " f3.txt:30", "*f3.txt:2"],
    );
}

#[test]
fn after_a_click_in_a_list() {
    says_the_line(
        |viewer| {
            viewer.list();
            viewer.click(6);
        },
        5,
        &[" f1.txt:1", " f2.txt:20", " f3.txt:30", "*f3.txt:5"],
    );
}

#[test]
fn after_motions_in_an_entry_that_is_not_the_last() {
    says_the_line(
        |viewer| {
            viewer.ok("nav.back", json!({}));
            viewer.keys("j");
        },
        22,
        &[" f1.txt:1", "*f2.txt:22", " f3.txt:30"],
    );
}
