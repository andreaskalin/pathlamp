//! A link hint's label of two letters is drawn whole, however little of its
//! link is on the screen and whatever follows it.
//!
//! The viewer is 20 columns wide. The document's first line is a link, so
//! that the links of the line under test, the third row of the screen, are
//! the second (`as`) and, if there are two, the third (`ad`); eight more
//! links below make the labels two letters long.

use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Overrides, detect};
use pathlamp_tui::view::{render, text_lines};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use ratatui::style::Modifier;
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 20,
    height: 24,
};

/// What follows a link in a cell that is scrolled: more than the screen
/// holds.
const TAIL: &str = "ghijklmnopqrstuvwxyz0123456789";

/// The row of the screen the line under test is on.
const ROW: u16 = 3;

struct Viewer {
    view: EventLoop,
    _tmp: tempfile::TempDir,
}

/// A viewer on a document whose third row is `line`, with links to
/// `t1.md` and `t2.md`.
fn viewing(line: &str) -> Viewer {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-hint-whole-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    for name in ["t1", "t2"] {
        std::fs::write(dir.join(format!("{name}.md")), "there\n").unwrap();
    }
    let more: String = (1..=8).map(|n| format!("[m](m{n}.md)\n\n")).collect();
    let path = dir.join("doc.md");
    std::fs::write(&path, format!("[f](f.md)\n\n{line}\n\n{more}")).unwrap();
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let mut view = EventLoop::new(session, Client::new_virtual(caps), SIZE);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    Viewer { view, _tmp: tmp }
}

/// A viewer on a table of one column whose header, the third row of the
/// screen, is `cell`, not wrapped and scrolled `offset` columns sideways:
/// the row then starts in the first column of the screen. The first column
/// of the table is a blank before the cell's text, so that from offset 1 on
/// the row starts at column `offset - 1` of the text.
fn scrolled(cell: &str, offset: usize) -> Viewer {
    let mut viewer = viewing(&format!("| {cell} |\n|---|"));
    viewer.ok("view.wrap", json!({"enabled": false}));
    viewer.ok("view.hscroll", json!({"offset": offset}));
    viewer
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

    /// Shows the hints; returns the text of the row under test and its
    /// cells drawn as a hint label, bold and reversed, as `(column,
    /// symbol)`.
    fn hinted(&mut self) -> (String, Vec<(u16, String)>) {
        self.ok("hints.show", json!({}));
        let buffer = render(self.view.view_mut(), SIZE);
        let cells = (0..SIZE.width)
            .filter(|&x| {
                let marks = Modifier::BOLD | Modifier::REVERSED;
                buffer[(x, ROW)].modifier.contains(marks)
            })
            .map(|x| (x, buffer[(x, ROW)].symbol().to_owned()))
            .collect();
        (text_lines(&buffer)[usize::from(ROW)].clone(), cells)
    }

    /// Types `label` and returns the name of the file followed to.
    fn followed(&mut self, label: &str) -> String {
        for key in label.chars() {
            self.ok("hints.type", json!({"key": key.to_string()}));
        }
        let info = self.ok("session.info", json!({}));
        let path = info["location"]["path"].as_str().unwrap();
        path.rsplit('/').next().unwrap().to_owned()
    }
}

/// The cells of a label drawn from column `x` on.
fn at(x: u16, label: &str) -> Vec<(u16, String)> {
    (x..)
        .zip(label.chars().map(|letter| letter.to_string()))
        .collect()
}

/// Checks that the row reads `row`, the label `as` from column `x` on.
#[track_caller]
fn shows(viewer: &mut Viewer, row: &str, x: u16) {
    assert_eq!(viewer.hinted(), (row.to_owned(), at(x, "as")));
}

#[test]
fn a_link_of_one_cell_at_the_end_of_a_short_line_has_its_label_whole() {
    let mut viewer = viewing("ab[c](t1.md)");
    shows(&mut viewer, "abas", 2);
    assert_eq!(viewer.followed("as"), "t1.md");
}

#[test]
fn a_wide_character_s_link_has_its_label_on_its_two_cells() {
    shows(&mut viewing("ab[漢](t1.md)cd"), "abascd", 2);
}

#[test]
fn a_wide_character_s_link_in_the_last_two_columns_has_its_label_whole() {
    let cell = format!("{}[漢](t1.md){TAIL}", "x".repeat(18));
    let row = format!("{}as", "x".repeat(18));
    shows(&mut scrolled(&cell, 1), &row, 18);
}

#[test]
fn a_wide_character_s_link_at_the_left_of_a_scrolled_row_has_its_label_whole() {
    let cell = format!("abcd[漢](t1.md){TAIL}");
    shows(&mut scrolled(&cell, 5), "asghijklmnopqrstuvwx", 0);
}

#[test]
fn each_of_two_links_of_one_cell_beside_each_other_is_followed_by_its_label() {
    for (label, file) in [("as", "t1.md"), ("ad", "t2.md")] {
        let mut viewer = viewing("ab[c](t1.md)[d](t2.md)efghij");
        viewer.hinted();
        assert_eq!(viewer.followed(label), file);
    }
}

#[test]
fn a_link_of_one_cell_with_text_after_it_has_its_label_whole() {
    shows(&mut viewing("ab[c](t1.md)de fgh"), "abase fgh", 2);
}

#[test]
fn a_link_of_one_cell_in_the_last_column_has_its_label_whole() {
    let line = format!("{}[c](t1.md) tail", "x".repeat(19));
    let row = format!("{}as", "x".repeat(18));
    shows(&mut viewing(&line), &row, 18);
}

#[test]
fn a_link_with_one_cell_left_of_the_right_edge_has_its_label_whole() {
    let cell = format!("{}[cde](t1.md){TAIL}", "x".repeat(19));
    let row = format!("{}as", "x".repeat(18));
    shows(&mut scrolled(&cell, 1), &row, 18);
}

#[test]
fn a_wide_character_s_link_cut_by_the_right_edge_has_its_label_whole() {
    let cell = format!("{}[漢](t1.md){TAIL}", "x".repeat(19));
    let row = format!("{}as", "x".repeat(18));
    shows(&mut scrolled(&cell, 1), &row, 18);
}

#[test]
fn a_link_of_one_cell_at_the_left_of_a_scrolled_row_has_its_label_whole() {
    let cell = format!("abcd[e](t1.md){TAIL}");
    shows(&mut scrolled(&cell, 5), "ashijklmnopqrstuvwxy", 0);
}

#[test]
fn a_link_with_its_last_cell_at_the_left_of_a_scrolled_row_has_its_label_whole() {
    let cell = format!("abcd[efg](t1.md){TAIL}");
    shows(&mut scrolled(&cell, 7), "ashijklmnopqrstuvwxy", 0);
}

#[test]
fn a_wide_character_s_link_cut_by_the_left_edge_has_its_label_whole() {
    let cell = format!("abcd[漢](t1.md){TAIL}");
    shows(&mut scrolled(&cell, 6), "ashijklmnopqrstuvwxy", 0);
}

/// Two labels of two letters do not fit on two cells. They are drawn in
/// the order of their links, the second after the first: it starts on the
/// cell after it, one right of its link, and each is read whole.
#[test]
fn two_links_of_one_cell_beside_each_other_have_their_labels_in_a_row() {
    let mut viewer = viewing("ab[c](t1.md)[d](t2.md)efghij");
    let mut cells = at(2, "as");
    cells.extend(at(4, "ad"));
    assert_eq!(viewer.hinted(), ("abasadghij".to_owned(), cells));
}

/// Two links of one cell in the last two columns of a row.
fn pair_at_the_end() -> String {
    format!("{}[c](t1.md)[d](t2.md)", "x".repeat(18))
}

/// Twenty links of one cell fill the row, the last to `t1.md`: more labels
/// of two letters than the row has room for.
fn full_of_links() -> String {
    let mut line: String = (0..19).map(|n| format!("[x](l{n}.md)")).collect();
    line.push_str("[x](t1.md)");
    line
}

#[test]
fn each_of_two_links_in_the_last_two_columns_is_followed_by_its_label() {
    for (label, file) in [("as", "t1.md"), ("ad", "t2.md")] {
        let mut viewer = viewing(&pair_at_the_end());
        viewer.hinted();
        assert_eq!(viewer.followed(label), file);
    }
}

#[test]
fn a_link_for_whose_label_a_full_row_has_no_room_is_followed_by_it() {
    let mut viewer = viewing(&full_of_links());
    viewer.hinted();
    assert_eq!(viewer.followed("dd"), "t1.md");
}

/// Checks that the row reads `row` and that its labels are `labels`, each
/// from its column on.
#[track_caller]
fn shows_labels(viewer: &mut Viewer, row: &str, labels: &[(u16, &str)]) {
    let cells: Vec<(u16, String)> = labels.iter().flat_map(|&(x, label)| at(x, label)).collect();
    assert_eq!(viewer.hinted(), (row.to_owned(), cells));
}

#[test]
fn the_labels_of_two_links_in_the_last_two_columns_move_left_in_their_order() {
    let row = format!("{}asad", "x".repeat(16));
    shows_labels(
        &mut viewing(&pair_at_the_end()),
        &row,
        &[(16, "as"), (18, "ad")],
    );
}

#[test]
fn a_label_further_left_stays_when_those_at_the_right_edge_move() {
    let line = "ab[c](f.txt)defghijklmnopqr[c](t1.md)[d](t2.md)";
    shows_labels(
        &mut viewing(line),
        "abasefghijklmnopadaf",
        &[(2, "as"), (16, "ad"), (18, "af")],
    );
}

/// The two that move end where the one before them starts to be touched.
#[test]
fn a_label_that_the_moved_ones_only_come_up_to_stays() {
    let line = "abcdefghijklmn[o](f.txt)pqr[c](t1.md)[d](t2.md)";
    shows_labels(
        &mut viewing(line),
        "abcdefghijklmnasadaf",
        &[(14, "as"), (16, "ad"), (18, "af")],
    );
}

/// The one before would be covered by the two that move: it moves too, the
/// one column that they need.
#[test]
fn a_label_that_the_moved_ones_reach_moves_with_them_as_far_as_needed() {
    let line = "abcdefghijklmno[p](f.txt)qr[c](t1.md)[d](t2.md)";
    shows_labels(
        &mut viewing(line),
        "abcdefghijklmnasadaf",
        &[(14, "as"), (16, "ad"), (18, "af")],
    );
}

#[test]
fn a_row_with_more_labels_than_room_shows_the_first_that_fit_whole() {
    let labels = ["as", "ad", "af", "ag", "ah", "aj", "ak", "al", "sa", "ss"];
    let placed: Vec<(u16, &str)> = (0..).step_by(2).zip(labels).collect();
    let mut viewer = viewing(&full_of_links());
    shows_labels(&mut viewer, &labels.concat(), &placed);
    assert_eq!(viewer.followed("dd"), "t1.md");
}
