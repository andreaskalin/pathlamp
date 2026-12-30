//! How many rows of a table the view lays out (release 5, large-tables-open,
//! criterion 2): a number that goes by the screen, the same for a table of
//! [`ROWS`] rows and one of [`TIMES`] times as many, for the first drawing
//! and for whatever takes the reader far away or lays the document out again.
//!
//! The rows are counted by the source of what is laid out
//! (`DocView::source_probe`): each is one line of the file.

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::{Action, PIECE_CELLS, Size, Viewer, dispatch, read_whole};
use crate::front_end::Viewing;

/// The rows of the shorter table, several windows long.
const ROWS: usize = 1_500;

/// How many times the rows the longer one has.
const TIMES: usize = 8;

const SIZE: Size = Size {
    width: 80,
    height: 12,
};

/// How a table comes out in [`SIZE`].
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    Natural,
    /// Shrunk, two lines or more to a row.
    Shrunk,
    /// Wider than the screen.
    Scrolled,
}

const SHAPES: [Shape; 3] = [Shape::Natural, Shape::Shrunk, Shape::Scrolled];

impl Shape {
    fn cells(self, row: usize) -> Vec<String> {
        let mut cells = vec![format!("r{row}x")];
        match self {
            Shape::Natural => cells.extend(["alpha", "beta", "12.50"].map(str::to_owned)),
            Shape::Shrunk => {
                cells.extend(["alpha", "beta"].map(str::to_owned));
                cells.push("some words that wrap ".repeat(5).trim().to_owned());
            }
            Shape::Scrolled => cells.extend((1..12).map(|c| format!("the cell {c}"))),
        }
        cells
    }

    /// The rows of a piece, all of one length.
    fn piece(self) -> usize {
        PIECE_CELLS / self.cells(0).len()
    }

    fn text(self, csv: bool, rows: usize) -> String {
        let line = |cells: Vec<String>| match csv {
            true => cells.join(",") + "\n",
            false => format!("| {} |\n", cells.join(" | ")),
        };
        let header: Vec<String> = (0..self.cells(0).len()).map(|c| format!("h{c}")).collect();
        let mut text = line(header.clone());
        if !csv {
            text.push_str(&format!("|{}\n", "---|".repeat(header.len())));
        }
        (1..=rows).for_each(|row| text.push_str(&line(self.cells(row))));
        text
    }

    /// The most rows that one thing done may lay out: ten a row of the screen,
    /// as [`super::super::WINDOW_PER_ROW`] has it for blocks, and some pieces
    /// that hold the rows asked for and the ends of the windows.
    fn bound(self) -> usize {
        10 * usize::from(SIZE.height) + 8 * self.piece()
    }
}

/// A viewer that has drawn its first frame, and the rows it lays out.
struct Counted {
    viewer: Viewer,
    rows: Arc<Mutex<usize>>,
    _dir: tempfile::TempDir,
}

impl Counted {
    fn new(shape: Shape, csv: bool, rows: usize) -> Counted {
        let name = if csv { "rows.csv" } else { "rows.md" };
        let text = shape.text(csv, rows);
        let (dir, path) = super::super::temp_file(name, &text);
        let count = Arc::new(Mutex::new(0));
        let told = Arc::clone(&count);
        let viewer = Viewer::with(&path, SIZE, |area| {
            area.source_probe = Some(Arc::new(move |bytes| {
                *told.lock().unwrap() += text[bytes].lines().count();
            }));
        });
        Counted {
            viewer,
            rows: count,
            _dir: dir,
        }
    }

    /// The rows laid out since the last look.
    fn take(&self) -> usize {
        std::mem::take(&mut *self.rows.lock().unwrap())
    }

    /// Does `step` and draws; the rows laid out for it.
    fn costs(&mut self, step: &(&'static str, Value)) -> usize {
        self.take();
        let (method, params) = step.clone();
        let done = self.viewer.act(&Action::Run(method, params));
        assert!(done["error"].is_null(), "{step:?}: {done}");
        // A reload is parsed by a job, too.
        read_whole(&mut self.viewer.view);
        self.viewer.view.draw().unwrap();
        self.take()
    }
}

/// Checks what is laid out in a table of each kind to draw it first and for
/// each of the steps after, which end in `what`, for one of [`ROWS`] rows and
/// the longer one: within the bound, and the same but for the pieces that the
/// places in the two begin in.
fn assert_bounded(
    what: &str,
    shapes: &[Shape],
    steps: impl Fn(usize) -> Vec<(&'static str, Value)>,
) {
    let mut over = Vec::new();
    for &shape in shapes {
        for csv in [true, false] {
            let laid = [ROWS, TIMES * ROWS].map(|rows| {
                let mut counted = Counted::new(shape, csv, rows);
                let mut laid = vec![counted.take()];
                laid.extend(steps(rows).iter().map(|step| counted.costs(step)));
                laid
            });
            let (bound, piece) = (shape.bound(), shape.piece());
            let costs = format!("{shape:?}, csv {csv}: {laid:?} rows, at most {bound}");
            println!("{what}, {costs}");
            let mut both = laid[0].iter().zip(&laid[1]);
            if both.any(|(&few, &many)| many > bound || few.abs_diff(many) > 2 * piece) {
                over.push(costs);
            }
        }
    }
    assert!(
        over.is_empty(),
        "to {what}, by step, tables of {ROWS} rows and {TIMES} times as many lay out {over:#?}"
    );
}

fn line(value: usize) -> (&'static str, Value) {
    ("view.goto", json!({"target": "line", "value": value}))
}

fn wrap(on: bool) -> (&'static str, Value) {
    ("view.wrap", json!({ "enabled": on }))
}

#[test]
fn the_first_drawing_lays_out_the_rows_near_the_screen() {
    assert_bounded("draw first", &SHAPES, |_| Vec::new());
}

#[test]
fn the_first_sideways_scroll_lays_out_the_rows_near_the_screen() {
    let right = || ("view.hscroll", json!({"count": 8}));
    assert_bounded("scroll sideways", &[Shape::Scrolled], |_| vec![right()]);
    assert_bounded(
        "scroll sideways in the middle",
        &[Shape::Scrolled],
        |rows| vec![line(rows / 2), right()],
    );
}

#[test]
fn the_bottom_lays_out_the_rows_near_the_screen() {
    let bottom = || ("view.goto", json!({"target": "bottom"}));
    assert_bounded("go to the bottom", &SHAPES, |_| vec![bottom()]);
}

#[test]
fn a_line_number_in_the_middle_lays_out_the_rows_near_the_screen() {
    assert_bounded("go to a line", &SHAPES, |rows| vec![line(rows / 2)]);
}

#[test]
fn a_search_hit_far_down_lays_out_the_rows_near_the_screen() {
    let find = |rows: usize| {
        (
            "search.start",
            json!({"pattern": format!("r{}x", rows - 40)}),
        )
    };
    assert_bounded("search", &SHAPES, |rows| vec![find(rows)]);
}

/// The table is wrapped, or not wrapped, from its middle.
#[test]
fn view_wrap_lays_out_the_rows_near_the_screen() {
    assert_bounded("wrap", &[Shape::Scrolled], |rows| {
        vec![line(rows / 2), wrap(true)]
    });
    assert_bounded("unwrap", &[Shape::Shrunk], |rows| {
        vec![line(rows / 2), wrap(false)]
    });
}

#[test]
fn a_resize_lays_out_the_rows_near_the_screen() {
    let size = || ("view.resize", json!({"width": 60, "height": 12}));
    assert_bounded("resize", &SHAPES, |rows| vec![line(rows / 2), size()]);
}

#[test]
fn a_reload_lays_out_the_rows_near_the_screen() {
    let reload = || ("doc.reload", json!({}));
    assert_bounded("reload", &SHAPES, |rows| vec![line(rows / 2), reload()]);
}

/// Some windows further down, in the record view.
#[test]
fn a_far_step_of_the_record_view_lays_out_the_rows_near_the_screen() {
    let steps = |_| {
        vec![
            line(5),
            ("view.record", json!({"enabled": true})),
            ("view.record_step", json!({"count": 1_000})),
        ]
    };
    assert_bounded("step in the record view", &SHAPES, steps);
}

/// However the reader moves, the layout holds the rows near the screen and no
/// others.
#[test]
fn the_window_holds_the_rows_near_the_screen_wherever_the_reader_goes() {
    for shape in SHAPES {
        let mut counted = Counted::new(shape, true, ROWS);
        let page = |count: i64| ("view.scroll", json!({"unit": "page", "count": count}));
        let steps = [
            page(3),
            page(30),
            page(-2),
            line(ROWS),
            ("view.column", json!({"enabled": true})),
            page(-20),
            ("sel.start", json!({"mode": "line"})),
            line(100),
            ("sel.clear", json!({})),
            ("view.goto", json!({"target": "percent", "value": 70})),
        ];
        for step in steps {
            let (method, params) = step.clone();
            dispatch(&mut counted.viewer.view, method, params).unwrap();
            let held = counted.viewer.rows_held();
            assert!(
                held <= shape.bound(),
                "{shape:?}, {step:?}: {held} of {ROWS} rows held, at most {}",
                shape.bound()
            );
        }
        assert!(counted.viewer.view.view_mut().area().windowed);
    }
}
