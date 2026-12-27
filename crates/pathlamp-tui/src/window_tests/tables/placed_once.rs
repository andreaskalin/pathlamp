//! Which window a motion of the cursor places where a screen of rows is longer
//! than the bytes that the window holds beside it (release 5,
//! plain-cell-costs-little, criterion 3): what looks for the row that the
//! cursor goes to places the window for the screen that shows it, so that the
//! window is placed once, not once for the row and again for the screen.
//!
//! `many_columns` has the motions that scroll or go to a line.

use std::ops::Range;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tempfile::TempDir;

use super::{Action, Size, Viewer};

const SIZE: Size = Size {
    width: 100,
    height: 40,
};

/// The rows of the document that the screen shows.
const SHOWN: usize = 38;

type Step = (&'static str, Value);

struct Placed {
    viewer: Viewer,
    runs: Arc<Mutex<Vec<Range<usize>>>>,
    _dir: TempDir,
}

impl Placed {
    /// A viewer on `text` saved as `name`, that notes what it lays out.
    fn new(name: &str, text: &str) -> Placed {
        let (dir, path) = super::super::temp_file(name, text);
        let runs = Arc::new(Mutex::new(Vec::new()));
        let noted = Arc::clone(&runs);
        let viewer = Viewer::with(&path, SIZE, |area| {
            area.probe = Some(Arc::new(move |run| noted.lock().unwrap().push(run)));
        });
        Placed {
            viewer,
            runs,
            _dir: dir,
        }
    }

    /// Does `step` and draws; the runs of pieces it laid out.
    fn runs(&mut self, step: &Step) -> Vec<Range<usize>> {
        self.runs.lock().unwrap().clear();
        let (method, params) = step.clone();
        let done = self.viewer.act(&Action::Run(method, params));
        assert!(done["error"].is_null(), "{step:?}: {done}");
        self.viewer.view.draw().unwrap();
        std::mem::take(&mut *self.runs.lock().unwrap())
    }
}

/// A CSV file of 500 records of 250 columns, 2.5 KB each.
fn long_rows() -> String {
    let cells = |row: usize| (0..250).map(move |c| format!("r{row:04}c{c:03}"));
    let rows = (0..=500).map(|row| cells(row).collect::<Vec<_>>().join(",") + "\n");
    rows.collect()
}

fn goto(target: &str, direction: &str, count: usize) -> Step {
    let params = json!({"target": target, "direction": direction, "count": count});
    ("view.goto", params)
}

fn line(value: usize) -> Step {
    ("view.goto", json!({"target": "line", "value": value}))
}

/// The line that the steps begin on, and the piece that has it, of two rows:
/// a selection's anchor and the sticky column look at it alone, wherever the
/// window is.
const FROM: usize = 250;
const ANCHOR: Range<usize> = 124..125;

/// Checks that each of `steps`, from line [`FROM`] with the column cursor on, lays
/// out one run of pieces at most, with the table as wide as it is and scrolled
/// sideways.
#[track_caller]
fn assert_placed_once(steps: &[Step]) {
    assert_placed_once_at(&[0, 80], steps);
}

/// [`assert_placed_once`] at each of the sideways scrolls `offsets`.
#[track_caller]
fn assert_placed_once_at(offsets: &[usize], steps: &[Step]) {
    let mut placed = Placed::new("long.csv", &long_rows());
    let mut more = Vec::new();
    for sideways in offsets {
        placed.runs(&line(FROM));
        placed.runs(&("view.column", json!({"enabled": true})));
        placed.runs(&("view.hscroll", json!({ "offset": sideways })));
        for step in steps {
            let mut runs = placed.runs(step);
            runs.retain(|run| *run != ANCHOR);
            if runs.len() > 1 {
                more.push(format!("{step:?}, scrolled {sideways}: {runs:?}"));
            }
        }
    }
    let first = &more[..more.len().min(4)];
    assert!(more.is_empty(), "{} times, first {first:#?}", more.len());
}

/// Off the bottom of the screen and back up off its top.
#[test]
fn the_column_cursor_walking_off_the_screen_places_the_window_once() {
    let walks = [("next", 4 * SHOWN), ("prev", 5 * SHOWN)];
    let steps: Vec<Step> = walks
        .into_iter()
        .flat_map(|(way, rows)| vec![goto("row", way, 1); rows])
        .collect();
    assert_placed_once(&steps);
}

#[test]
fn a_step_of_the_record_view_places_the_window_once() {
    let step = |count: i64| ("view.record_step", json!({ "count": count }));
    let on = ("view.record", json!({"enabled": true}));
    let off = ("view.record", json!({"enabled": false}));
    assert_placed_once(&[on, step(100), step(-150), step(1), off]);
}

#[test]
fn a_selection_extended_far_away_places_the_window_once() {
    let to = |line: usize| ("sel.extend", json!({"to": {"line": line, "col": 1}}));
    let start = ("sel.start", json!({"mode": "line"}));
    assert_placed_once(&[start, to(400), to(100), ("sel.clear", json!({}))]);
}

/// To lines beyond the window, which the view is scrolled to just as far as
/// shows them.
#[test]
fn the_cursor_put_on_a_line_off_the_screen_places_the_window_once() {
    let to = |line: usize| ("view.cursor", json!({ "line": line }));
    let at = |line: usize| ("view.cursor", json!({"line": line, "col": 1}));
    assert_placed_once(&[to(330), to(180), at(330), at(180)]);
}

/// Back at a place whose cursor was at the bottom of the screen. Not scrolled
/// sideways: a jump ends that, for which the place left is laid out anew.
#[test]
fn a_way_back_places_the_window_once() {
    let mark = ("mark.set", json!({"name": "a"}));
    let jump = ("mark.jump", json!({"name": "a"}));
    let back = ("nav.back", json!({}));
    let low = ("view.cursor", json!({"line": FROM + SHOWN - 2}));
    assert_placed_once_at(&[0], &[low, mark, line(450), jump, line(50), back]);
}

/// A window that holds a block of 300 KB is not placed without it as soon as
/// the block beside it is passed, to lay it out again a line later.
#[test]
fn a_long_block_is_laid_out_once_while_the_reader_goes_to_and_fro_beside_it() {
    const SHORT: usize = 200;
    let short: String = (0..SHORT).map(|n| format!("paragraph {n}\n\n")).collect();
    let long = "words of a long paragraph ".repeat(12_000);
    let mut placed = Placed::new("long.md", &format!("{short}{long}\n\n{short}"));
    let mut laid = 0;
    let mut go = |step: Step| {
        let runs = placed.runs(&step);
        println!("{step:?}: {runs:?}");
        laid += runs.iter().filter(|run| run.contains(&SHORT)).count();
    };
    // To the block after the long one, and some on and back.
    go(line(2 * SHORT + 3));
    for (way, steps) in [("next", 5), ("prev", 4), ("next", 6), ("prev", 5)] {
        (0..steps).for_each(|_| go(goto("block", way, 1)));
    }
    assert_eq!(laid, 1);
}
