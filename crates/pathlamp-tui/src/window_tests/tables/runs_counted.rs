//! How much a motion of the column cursor lays out to cross a run of records
//! without text (release 5, large-tables-open): a number of pieces that goes
//! by the screen, the same for a run of [`RUN`] records and one of [`TIMES`]
//! times as many. Where it lands is said too, by the words of the file.
//!
//! The pieces are counted, not the rows as in `counted`: the pieces of a run
//! all start at one offset, so their source says nothing
//! (`DocView::probe`).

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tempfile::TempDir;

use super::runs::motion;
use super::{PIECE_CELLS, Size, Viewer};
use crate::front_end::Viewing;

/// The records of the shorter run: 16 whole pieces of four columns, so that the
/// table is cut at the same places after a run of either length.
const RUN: usize = 16 * PIECE_CELLS / 4;

/// How many times the records the longer one has.
const TIMES: usize = 8;

const SIZE: Size = Size {
    width: 80,
    height: 12,
};

/// The most pieces that a motion and the drawing after it may lay out for each
/// run it crosses. The six screens a window has are in two pieces, or three
/// with the end of the run: so many for the window it leaves, the one it lands
/// in and the one put around the screen at last, and one more.
const PIECES: usize = 10;

/// The kinds of motion that go from place to place.
const TARGETS: [&str; 3] = ["char", "word", "word_end"];

/// A file as a test makes it for a length of its runs.
struct File {
    csv: bool,
    text: String,
}

impl File {
    /// With the header `ha hb hc hd`; in markdown the rule is under it.
    fn new(csv: bool) -> File {
        let mut file = File {
            csv,
            text: String::new(),
        };
        if !csv {
            file.text.push_str("Above the table.\n\n");
        }
        file.record(["ha", "hb", "hc", "hd"]);
        if !csv {
            file.text.push_str("|---|---|---|---|\n");
        }
        file
    }

    fn record(&mut self, cells: [&str; 4]) {
        let line = match self.csv {
            true => cells.join(",") + "\n",
            false => format!("| {} |\n", cells.join(" | ")),
        };
        self.text.push_str(&line);
    }

    /// Records with a word in each cell: `a7x`, `b7x`, `c7x` and `d7x` in that
    /// with number 7.
    fn words(mut self, numbers: std::ops::RangeInclusive<usize>) -> File {
        for number in numbers {
            let cells = ["a", "b", "c", "d"].map(|c| format!("{c}{number}x"));
            self.record(cells.each_ref().map(String::as_str));
        }
        self
    }

    fn run(mut self, records: usize) -> File {
        (0..records).for_each(|_| self.record([""; 4]));
        self
    }

    /// The line and the column (from 1) of `at`.
    fn place(&self, at: At) -> (usize, usize) {
        let of = |word: &str| {
            let mut lines = self.text.lines().enumerate();
            let found = lines.find_map(|(i, line)| Some((i + 1, line.find(word)? + 1)));
            found.unwrap_or_else(|| panic!("no {word}"))
        };
        match at {
            At::Start(word) => of(word),
            At::End(word) => (of(word).0, of(word).1 + word.len() - 1),
            At::Below(word, lines) => (of(word).0 + lines, 1),
        }
    }
}

/// A place in a file; each word is in it once.
#[derive(Debug, Clone, Copy)]
enum At {
    /// The first character of the word.
    Start(&'static str),
    /// Its last.
    End(&'static str),
    /// So many lines below the word, on a record without text.
    Below(&'static str, usize),
}

/// A motion, `count` times or back, from one place to another.
#[derive(Debug, Clone, Copy)]
struct Move {
    from: At,
    target: &'static str,
    count: i64,
    to: At,
}

fn go(from: At, target: &'static str, count: i64, to: At) -> Move {
    Move {
        from,
        target,
        count,
        to,
    }
}

/// From the word `above` a run to the word `below` it, and back, by each kind
/// of motion, and from a record in the run, `inside` lines below `above`.
fn over(above: &'static str, below: &'static str, inside: usize) -> Vec<Move> {
    let within = At::Below(above, inside);
    vec![
        go(At::End(above), "char", 1, At::Start(below)),
        go(At::Start(above), "word", 1, At::Start(below)),
        go(At::End(above), "word_end", 1, At::End(below)),
        go(within, "char", 1, At::Start(below)),
        go(within, "word", 1, At::Start(below)),
        go(within, "word_end", 1, At::End(below)),
        go(At::Start(below), "char", -1, At::End(above)),
        go(At::Start(below), "word", -1, At::Start(above)),
        go(At::End(below), "word_end", -1, At::End(above)),
        go(within, "char", -1, At::End(above)),
        go(within, "word", -1, At::Start(above)),
        go(within, "word_end", -1, At::End(above)),
    ]
}

/// A viewer with a window on a file, with the column cursor on, and the pieces
/// it lays out.
struct Counted {
    viewer: Viewer,
    pieces: Arc<Mutex<usize>>,
    _dir: TempDir,
}

impl Counted {
    fn new(file: &File) -> Counted {
        let name = if file.csv { "runs.csv" } else { "runs.md" };
        let (dir, path) = super::super::temp_file(name, &file.text);
        let pieces = Arc::new(Mutex::new(0));
        let (told, whole) = (Arc::clone(&pieces), Arc::clone(&pieces));
        let (length, lines) = (file.text.len(), file.text.lines().count());
        let viewer = Viewer::with(&path, SIZE, |area| {
            area.probe = Some(Arc::new(move |run| *told.lock().unwrap() += run.len()));
            // The whole document laid out is told as its blocks, which are few:
            // it counts as a piece a line.
            area.source_probe = Some(Arc::new(move |bytes| {
                if bytes == (0..length) {
                    *whole.lock().unwrap() += lines;
                }
            }));
        });
        let mut counted = Counted {
            viewer,
            pieces,
            _dir: dir,
        };
        counted.ok("view.column", json!({"enabled": true}));
        counted
    }

    fn ok(&mut self, method: &str, params: Value) -> Value {
        self.viewer.ok(method, params)
    }

    fn cursor(&mut self) -> (usize, usize) {
        let at = self.ok("view.cursor", json!({}));
        let field = |name: &str| usize::try_from(at[name].as_u64().unwrap()).unwrap();
        (field("line"), field("col"))
    }

    fn put(&mut self, (line, col): (usize, usize)) {
        self.ok("view.cursor", json!({"line": line, "col": col}));
        assert_eq!(self.cursor(), (line, col), "the cursor put there");
        self.viewer.view.draw().unwrap();
    }

    /// Moves and draws; the pieces laid out for it.
    fn costs(&mut self, target: &str, count: i64) -> usize {
        *self.pieces.lock().unwrap() = 0;
        let done = self.viewer.act(&motion(target, count));
        assert!(done["error"].is_null(), "{target} {count}: {done}");
        self.viewer.view.draw().unwrap();
        assert!(self.viewer.view.view_mut().area().windowed);
        std::mem::take(&mut *self.pieces.lock().unwrap())
    }
}

/// Checks each of `moves` in the file made for runs of [`RUN`] records and in
/// that for [`TIMES`] times as many: that it lands where it says, and that it
/// lays out at most `allowed` pieces, and not half of that more in the longer
/// (a window beside much source is put anew at times, `REACH` in `window.rs`,
/// which is some pieces more, however long the run).
#[track_caller]
fn assert_bounded(
    allowed: usize,
    file: impl Fn(usize) -> File,
    moves: impl Fn(usize) -> Vec<Move>,
) {
    let laid = [RUN, TIMES * RUN].map(|records| {
        let file = file(records);
        let mut counted = Counted::new(&file);
        let laid = moves(records).into_iter().map(|step| {
            counted.put(file.place(step.from));
            let pieces = counted.costs(step.target, step.count);
            let landed = counted.cursor();
            let csv = file.csv;
            assert_eq!(
                landed,
                file.place(step.to),
                "{records}, csv {csv}: {step:?}"
            );
            pieces
        });
        laid.collect::<Vec<_>>()
    });
    let moves = moves(RUN);
    let costs = moves.iter().zip(laid[0].iter().zip(&laid[1]));
    let mut over = Vec::new();
    for (step, (&few, &many)) in costs {
        let costs = format!("{few} and {many} pieces: {step:?}");
        println!("{costs}, at most {allowed}");
        if few.max(many) > allowed || few.abs_diff(many) > allowed / 2 {
            over.push(costs);
        }
    }
    assert!(
        over.is_empty(),
        "runs of {RUN} records and {TIMES} times as many lay out, at most {allowed} allowed: \
         {over:#?}"
    );
}

/// Checks that each kind of motion in the direction of `way` leaves the
/// cursor, the top and the screen as they are, three times over, from the
/// place `from` of the file, and lays out no more than [`PIECES`] each time.
#[track_caller]
fn assert_stays(file: impl Fn(usize) -> File, from: impl Fn(usize) -> At, way: i64) {
    let mut over = Vec::new();
    for records in [RUN, TIMES * RUN] {
        let file = file(records);
        let mut counted = Counted::new(&file);
        let at = file.place(from(records));
        counted.put(at);
        let info = counted.ok("view.info", json!({}));
        let screen = counted.viewer.rows();
        for target in TARGETS {
            let laid = [1, 2, 3].map(|press| {
                let pieces = counted.costs(target, way);
                let what = format!("{records}, {target} {way}, press {press}");
                assert_eq!(counted.cursor(), at, "{what}");
                assert_eq!(counted.ok("view.info", json!({})), info, "{what}");
                assert_eq!(counted.viewer.rows(), screen, "{what}");
                pieces
            });
            let costs = format!("{records} records, {target} {way}: {laid:?} pieces");
            println!("{costs}, at most {PIECES}");
            if laid.iter().any(|&pieces| pieces > PIECES) {
                over.push(costs);
            }
        }
    }
    assert!(over.is_empty(), "at most {PIECES} a press: {over:#?}");
}

/// 100 records with text, a run, and 100 more.
fn between(csv: bool, records: usize) -> File {
    File::new(csv).words(1..=100).run(records).words(101..=200)
}

#[test]
fn a_motion_over_a_run_without_text_in_a_csv_file_lays_out_the_pieces_near_the_screen() {
    let moves = |records| over("d100x", "a101x", records / 2);
    assert_bounded(PIECES, |records| between(true, records), moves);
}

#[test]
fn a_motion_over_a_run_without_text_in_markdown_lays_out_the_pieces_near_the_screen() {
    let moves = |records| over("d100x", "a101x", records / 2);
    assert_bounded(PIECES, |records| between(false, records), moves);
}

/// Pressed again and again, each looks for a next place.
#[test]
fn a_motion_down_with_no_text_below_stays_and_lays_out_the_pieces_near_the_screen() {
    for csv in [true, false] {
        let file = |records| File::new(csv).words(1..=100).run(records);
        assert_stays(file, |_| At::End("d100x"), 1);
        assert_stays(file, |records| At::Below("d100x", records / 2), 1);
    }
}

/// The header is without text as well.
#[test]
fn a_motion_up_with_no_text_above_stays_and_lays_out_the_pieces_near_the_screen() {
    let file = |records| {
        let text = ",,,\n".to_owned();
        File { csv: true, text }.run(records).words(1..=100)
    };
    assert_stays(file, |_| At::Start("a1x"), -1);
}

/// Nothing but the run is below the header.
#[test]
fn a_motion_up_from_a_run_under_the_header_lands_in_it_and_lays_out_the_pieces_near_the_screen() {
    for csv in [true, false] {
        let moves = |records| {
            // In markdown the rule is a line of the file.
            let within = At::Below("hd", records / 2);
            vec![
                go(within, "char", -1, At::End("hd")),
                go(within, "word", -1, At::Start("hd")),
                go(within, "word_end", -1, At::End("hd")),
            ]
        };
        assert_bounded(PIECES, |records| File::new(csv).run(records), moves);
    }
}

#[test]
fn a_motion_between_the_header_and_the_text_under_a_run_lays_out_the_pieces_near_the_screen() {
    for csv in [true, false] {
        let file = |records| File::new(csv).run(records).words(1..=100);
        assert_bounded(PIECES, file, |records| over("hd", "a1x", records / 2));
    }
}

#[test]
fn a_motion_between_a_table_that_ends_in_a_run_and_the_text_below_lays_out_the_pieces_near_the_screen()
 {
    let file = |records| {
        let mut file = File::new(false).words(1..=100).run(records);
        file.text.push_str("\nBelow the table.\n");
        file
    };
    assert_bounded(PIECES, file, |records| over("d100x", "Below", records / 2));
}

/// Three records with text, twelve words, between two runs.
#[test]
fn a_motion_with_a_count_over_two_runs_lays_out_the_pieces_near_the_screen() {
    for csv in [true, false] {
        let file = |records| {
            let file = File::new(csv).words(1..=100).run(records);
            file.words(101..=103).run(records).words(104..=200)
        };
        let moves = |_| {
            let (above, below) = ("d100x", "a104x");
            vec![
                go(At::Start(above), "word", 13, At::Start(below)),
                go(At::End(above), "word_end", 13, At::End(below)),
                // The words between have five characters each.
                go(At::End(above), "char", 61, At::Start(below)),
                go(At::Start(below), "word", -13, At::Start(above)),
                go(At::End(below), "word_end", -13, At::End(above)),
                go(At::Start(below), "char", -61, At::End(above)),
            ]
        };
        assert_bounded(2 * PIECES, file, moves);
    }
}

/// To find the far edge of a word the place after it is looked at, which is
/// past the next run, and the motion comes back.
#[test]
fn a_motion_to_a_lone_word_between_two_runs_lays_out_the_pieces_near_the_screen() {
    for csv in [true, false] {
        let file = |records| {
            let mut file = File::new(csv).words(1..=100).run(records);
            file.record(["", "", "lone", ""]);
            file.run(records).words(101..=200)
        };
        let moves = |_| {
            let (above, below) = ("d100x", "a101x");
            vec![
                go(At::End(above), "word_end", 1, At::End("lone")),
                go(At::Start("lone"), "word_end", 1, At::End("lone")),
                go(At::Start(below), "word", -1, At::Start("lone")),
                go(At::End("lone"), "word", -1, At::Start("lone")),
            ]
        };
        assert_bounded(2 * PIECES, file, moves);
    }
}
