//! How much source the view lays out of a table of very many columns
//! (release 5, plain-cell-costs-little, criterion 3): what one motion lays
//! out, and what the window holds, are bounded in bytes to each side of the
//! screen, not only in rows, as a row of 250 cells costs as much as a screen
//! of short ones. One motion places the window once. The screen is held whole,
//! also where its own rows are more than the bound.
//!
//! The bytes are those of the pieces laid out (`DocView::source_probe`), the
//! placings are the runs of pieces (`DocView::probe`): a window that is placed
//! once lays out one run beside what it has, or two around it.

use std::ops::Range;
use std::sync::{Arc, Mutex, OnceLock};

use pathlamp_layout::PIECE_BYTES;
use serde_json::{Value, json};
use tempfile::TempDir;

use super::{Action, Pair, Size, Viewer};
use crate::front_end::Viewing;

const SIZE: Size = Size {
    width: 100,
    height: 40,
};

/// The rows of the document that the screen shows.
const SHOWN: usize = 38;

/// The rows of a table: some windows of today.
const ROWS: usize = 900;

/// The most source beyond the screen that is laid out to one side of it for
/// one motion: that of the chopped lines (`REACH` in `window.rs`), with the
/// piece that it ends in.
const SIDE: usize = 64 * 1024 + PIECE_BYTES;

/// The most source beyond the screen that the window holds to one side of it:
/// it may have been placed for a screen some rows away.
const HELD: usize = 2 * 64 * 1024 + PIECE_BYTES;

/// The most rows beyond the screen to one side, for a table of short rows:
/// three screens, as for all else, and some pieces that they begin and end in.
const SIDE_ROWS: usize = 3 * SHOWN + 3 * 64;

/// The columns of a table, the characters of a cell, and whether it is a CSV
/// file or in markdown: rows of 2.5 KB, but for the narrow table, whose bound is
/// that in rows.
const TABLES: [(usize, usize, bool); 3] = [(8, 9, true), (100, 24, false), (250, 9, true)];

/// A table whose cells name their row and column: `r0007c012` in a column of
/// 9, and more after it in a wider one.
fn table(csv: bool, columns: usize, cell: usize, rows: usize) -> String {
    let line = |cells: Vec<String>| match csv {
        true => cells.join(",") + "\n",
        false => format!("| {} |\n", cells.join(" | ")),
    };
    let row = |row: usize| {
        let cells = (0..columns).map(|c| format!("{:x<cell$}", format!("r{row:04}c{c:03}")));
        line(cells.collect())
    };
    let mut text = row(0);
    if !csv {
        text.push_str(&format!("|{}\n", "---|".repeat(columns)));
    }
    text.extend((1..=rows).map(row));
    text
}

fn name(csv: bool) -> &'static str {
    if csv { "many.csv" } else { "many.md" }
}

/// What one step laid out: the bytes, and the runs of pieces.
#[derive(Debug, Clone, Default)]
struct Laid {
    bytes: Vec<Range<usize>>,
    runs: Vec<Range<usize>>,
}

impl Laid {
    fn source(&self) -> usize {
        self.bytes.iter().map(ExactSizeIterator::len).sum()
    }
}

struct Counted {
    viewer: Viewer,
    laid: Arc<Mutex<Laid>>,
    /// The bytes of a row.
    row: usize,
    _dir: TempDir,
}

impl Counted {
    fn new(csv: bool, columns: usize, cell: usize) -> Counted {
        let text = table(csv, columns, cell, ROWS);
        let row = text.lines().next().unwrap().len() + 1;
        let (dir, path) = super::super::temp_file(name(csv), &text);
        let laid = Arc::new(Mutex::new(Laid::default()));
        let (bytes, runs) = (Arc::clone(&laid), Arc::clone(&laid));
        let viewer = Viewer::with(&path, SIZE, |area| {
            area.source_probe = Some(Arc::new(move |run| bytes.lock().unwrap().bytes.push(run)));
            area.probe = Some(Arc::new(move |run| runs.lock().unwrap().runs.push(run)));
        });
        Counted {
            viewer,
            laid,
            row,
            _dir: dir,
        }
    }

    fn take(&self) -> Laid {
        std::mem::take(&mut *self.laid.lock().unwrap())
    }

    /// Does `step` and draws; what it laid out.
    fn costs(&mut self, step: &(&'static str, Value)) -> Laid {
        self.take();
        let (method, params) = step.clone();
        let done = self.viewer.act(&Action::Run(method, params));
        assert!(done["error"].is_null(), "{step:?}: {done}");
        self.viewer.view.draw().unwrap();
        self.take()
    }

    /// The most bytes for `step`: the screen and both its sides, or the one
    /// that there is at the top and the bottom. A line that is gone to is held
    /// with the piece before it, so there are two pieces more.
    fn most(&self, step: &(&'static str, Value)) -> usize {
        let side = SIDE.min(SIDE_ROWS * self.row);
        let ends = [goto("top"), goto("bottom")];
        let sides = if ends.contains(step) { 1 } else { 2 };
        SHOWN * self.row + sides * side + 2 * PIECE_BYTES
    }

    /// The bytes that the window holds above the first row shown and below the
    /// last; what is wrong when it does not hold them, or the cursor's row.
    fn beside(&mut self) -> Result<[usize; 2], String> {
        let area = self.viewer.view.view_mut().area();
        assert!(area.windowed);
        let lines = &area.layout.lines;
        let (top, last) = (area.top, area.top + SHOWN - 1);
        if last.max(area.cursor) >= lines.len() {
            return Err(format!(
                "{} lines are held, {top}..={last} shown, the cursor on {}",
                lines.len(),
                area.cursor
            ));
        }
        let start = |line: usize| lines[line].source.start.offset;
        let end = |line: usize| lines[line].source.end.offset;
        Ok([start(top) - start(0), end(lines.len() - 1) - end(last)])
    }
}

fn scroll(unit: &str, count: i64) -> (&'static str, Value) {
    ("view.scroll", json!({"unit": unit, "count": count}))
}

fn goto(target: &str) -> (&'static str, Value) {
    ("view.goto", json!({ "target": target }))
}

fn line(value: usize) -> (&'static str, Value) {
    ("view.goto", json!({"target": "line", "value": value}))
}

/// Motions from place to place, with the table as wide as it is and scrolled
/// sideways, from where a search goes to a hit further to the right (there is
/// none in the narrow table).
fn motions() -> Vec<(&'static str, Value)> {
    let jumps = [
        scroll("page", 1),
        scroll("page", 1),
        line(ROWS / 2),
        scroll("page", 1),
        scroll("page", -1),
        scroll("page", -2),
        scroll("half_page", 1),
        scroll("line", 1),
        scroll("line", -1),
        goto("bottom"),
        scroll("page", -1),
        line(ROWS / 3),
        ("view.goto", json!({"target": "line"})),
        ("view.goto", json!({"target": "percent", "value": 40})),
        goto("top"),
    ];
    let mut motions = jumps.to_vec();
    motions.push(("search.start", json!({"pattern": "r0700c005"})));
    motions.push(goto("top"));
    motions.push(("view.hscroll", json!({"count": 80})));
    motions.extend(jumps);
    motions.push(("search.start", json!({"pattern": "r0700c060"})));
    motions
}

/// What one of [`motions`] laid out in one of [`TABLES`], and what the window
/// held after it.
struct Moved {
    /// The table and the motion.
    what: String,
    laid: Laid,
    /// The most bytes it may lay out.
    most: usize,
    /// The bytes held beside the screen, or that it is not held whole.
    beside: Result<[usize; 2], String>,
    /// The most bytes it may hold on a side.
    most_beside: usize,
}

/// All of [`motions`] in all of [`TABLES`], done once for the tests that look
/// at them.
fn moved() -> &'static [Moved] {
    static MOVED: OnceLock<Vec<Moved>> = OnceLock::new();
    MOVED.get_or_init(|| {
        let mut moved = Vec::new();
        for (columns, cell, csv) in TABLES {
            let mut counted = Counted::new(csv, columns, cell);
            for (i, step) in motions().iter().enumerate() {
                let laid = counted.costs(step);
                moved.push(Moved {
                    what: format!("{columns} columns, {i}: {} {}", step.0, step.1),
                    laid,
                    most: counted.most(step),
                    beside: counted.beside(),
                    most_beside: HELD.min(2 * SIDE_ROWS * counted.row),
                });
            }
        }
        moved
    })
}

/// Checks every motion; `over` says what is wrong with one.
fn assert_motions(what: &str, over: impl Fn(&Moved) -> Option<String>) {
    let wrong = moved().iter();
    let wrong = wrong.filter_map(|moved| Some(format!("{}: {}", moved.what, over(moved)?)));
    let wrong: Vec<String> = wrong.collect();
    assert!(wrong.is_empty(), "{what}:\n{}", wrong.join("\n"));
}

#[test]
fn a_motion_lays_out_a_bounded_number_of_bytes_with_many_columns() {
    assert_motions("too much laid out", |moved| {
        let (source, most) = (moved.laid.source(), moved.most);
        println!("{}: {source} bytes, at most {most}", moved.what);
        (source > most).then(|| format!("{source} bytes, at most {most}"))
    });
}

#[test]
fn the_window_holds_a_bounded_number_of_bytes_to_each_side_of_the_screen() {
    assert_motions("too much held", |moved| {
        let (beside, most) = (moved.beside.clone().ok()?, moved.most_beside);
        println!("{}: {beside:?} bytes, at most {most}", moved.what);
        let over = beside.iter().any(|&side| side > most);
        over.then(|| format!("{beside:?} bytes above and below, at most {most}"))
    });
}

#[test]
fn the_window_holds_the_whole_screen_and_the_cursor_with_many_columns() {
    assert_motions("not held whole", |moved| moved.beside.clone().err());
}

#[test]
fn a_motion_places_the_window_once() {
    assert_motions("the window is placed more than once", |moved| {
        let runs = &moved.laid.runs;
        println!("{}: {runs:?}", moved.what);
        // One window that reaches over the old one lays out a run on each
        // side of it.
        let around = |runs: &[Range<usize>]| runs[0].end < runs[1].start;
        let once = runs.len() < 2 || runs.len() == 2 && around(runs);
        (!once).then(|| format!("{runs:?}"))
    });
}

/// Line by line over two screens: each row is laid out once, and most presses
/// show what the window has. One that is placed anew at every press copies all
/// that it keeps, which costs as much as the bound saves.
#[test]
fn lines_down_lay_each_row_out_once_and_seldom_place_the_window_with_many_columns() {
    const PRESSES: usize = 2 * SHOWN;
    const PLACED: usize = PRESSES / 8;
    let mut over = Vec::new();
    for (columns, cell, csv) in TABLES {
        let mut counted = Counted::new(csv, columns, cell);
        counted.costs(&line(ROWS / 2));
        let mut pieces: Vec<usize> = Vec::new();
        let (mut source, mut placed) = (0, 0);
        for _ in 0..PRESSES {
            let laid = counted.costs(&scroll("line", 1));
            placed += usize::from(!laid.runs.is_empty());
            source += laid.source();
            pieces.extend(laid.runs.into_iter().flatten());
        }
        let count = pieces.len();
        pieces.sort_unstable();
        pieces.dedup();
        assert_eq!(pieces.len(), count, "{columns} columns: laid out again");
        let most = PRESSES * counted.row + SIDE.min(SIDE_ROWS * counted.row);
        let said = format!(
            "{columns} columns: {source} bytes, at most {most}, by {placed} of {PRESSES} \
             presses, at most {PLACED}"
        );
        println!("{said}");
        if source > most || placed > PLACED {
            over.push(said);
        }
    }
    assert!(over.is_empty(), "{over:#?}");
}

/// A row alone is more than the bound: the screen is held whole, whatever it
/// takes, and shows what the whole document shows.
#[test]
fn a_screen_of_rows_longer_than_the_bound_is_held_whole() {
    let size = Size {
        width: 60,
        height: 8,
    };
    // 70 KB a row.
    let mut pair = Pair::new("long.csv", &table(true, 700, 99, 16), size);
    for (method, params) in [
        scroll("page", 1),
        line(9),
        scroll("line", 1),
        goto("bottom"),
        scroll("page", -1),
        ("view.hscroll", json!({"count": 500})),
        goto("top"),
    ] {
        pair.both(method, params);
        let rows = pair.windowed.rows();
        // The rule under the header is one of the six.
        let shown = rows.iter().filter(|row| row.contains("xxx")).count();
        assert!(shown >= 5, "{rows:#?}");
    }
}

/// A window and the whole document answer alike in a table of 250 columns,
/// whose window is bounded by its bytes.
#[test]
fn a_window_of_250_columns_answers_as_the_whole_document() {
    let mut pair = Pair::new("many.csv", &table(true, 250, 9, 260), SIZE);
    for (method, params) in [
        scroll("page", 1),
        scroll("line", 3),
        scroll("page", 2),
        scroll("half_page", -1),
        ("view.column", json!({"enabled": true})),
        ("sel.start", json!({"mode": "line"})),
        scroll("page", 2),
        scroll("page", -4),
        ("sel.clear", json!({})),
        line(200),
        ("view.hscroll", json!({"count": 400})),
        scroll("line", -2),
        goto("bottom"),
        goto("top"),
        ("search.start", json!({"pattern": "r0180c200"})),
        ("search.next", json!({})),
        ("view.goto", json!({"target": "percent", "value": 50})),
    ] {
        pair.both(method, params);
    }
}
