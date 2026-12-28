//! Where the labels of link hints are drawn in a row whose text does not
//! begin at the left edge of the screen or stands beside a frozen column,
//! and once a letter is typed. The rule itself is tested in
//! `hint_labels_whole.rs`.
//!
//! The viewer is 24 rows high; eight links below the line under test, and
//! one above, make the labels two letters long.

use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

struct Viewer {
    view: EventLoop,
    _tmp: tempfile::TempDir,
}

/// A viewer `width` columns wide on a document whose third row is `line`.
fn viewing(line: &str, width: u16) -> Viewer {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-hint-placed-")
        .tempdir()
        .unwrap();
    let more: String = (1..=8).map(|n| format!("[m](m{n}.md)\n\n")).collect();
    let path = tmp.path().join("doc.md");
    std::fs::write(&path, format!("[f](f.md)\n\n{line}\n\n{more}")).unwrap();
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size { width, height: 24 };
    let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    Viewer { view, _tmp: tmp }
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

    /// The row under test, the bar above the document being the first.
    fn row(&mut self) -> String {
        let screen = self.ok("view.render", json!({}));
        screen["lines"][3].as_str().unwrap().to_owned()
    }
}

#[test]
fn beside_an_open_pane_the_labels_move_within_the_text() {
    let line = "[c](t1.md)[d](t2.md)";
    let mut viewer = viewing(line, 80);
    viewer.ok("pane.toggle", json!({"name": "history"}));
    viewer.ok("pane.focus", json!({"name": "document"}));
    let before = viewer.row();
    viewer.ok("hints.show", json!({}));
    let after = viewer.row();
    assert_eq!(after, before.replace("cd", "asad"));
}

#[test]
fn once_a_letter_is_typed_each_label_left_is_placed_anew() {
    let mut viewer = viewing("ab[c](t1.md)[d](t2.md)efghij", 20);
    viewer.ok("hints.show", json!({}));
    assert_eq!(viewer.row(), "abasadghij");
    viewer.ok("hints.type", json!({"key": "a"}));
    assert_eq!(viewer.row(), "absdefghij");
}

/// Twenty links of one cell, of which ten labels of two letters fit.
#[test]
fn a_letter_typed_shows_the_labels_that_a_full_row_had_no_room_for() {
    let line: String = (0..20).map(|n| format!("[x](l{n}.md)")).collect();
    let mut viewer = viewing(&line, 20);
    viewer.ok("hints.show", json!({}));
    assert_eq!(viewer.row(), "asadafagahajakalsass");
    viewer.ok("hints.type", json!({"key": "d"}));
    assert_eq!(viewer.row(), "xxxxxxxxxxxxxxxxxasd");
}

/// Of the link beside the frozen column only the last cell is seen.
#[test]
fn labels_in_a_frozen_column_and_at_the_left_of_what_is_scrolled_are_whole() {
    let tail = "ghijklmnopqrstuvwxyz0123456789";
    let table = format!("| [c](t1.md) | [de](t2.md){tail} |\n|---|---|");
    let mut viewer = viewing(&table, 20);
    viewer.ok("view.wrap", json!({"enabled": false}));
    viewer.ok("view.hscroll", json!({"offset": 2}));
    assert_eq!(viewer.row(), " c │eghijklmnopqrstu");
    viewer.ok("hints.show", json!({}));
    assert_eq!(viewer.row(), " as│adhijklmnopqrstu");
}
