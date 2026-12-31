//! A record written over several source lines and the same with a space for
//! each line break behave alike: two viewers, one on each file, given the
//! same random steps, show the same rows with the cursor on the same row,
//! the same character and the same selection.
//!
//! Every character is at the same offset in both files. What differs by
//! nature is left out, and nothing else:
//!
//! * The numbers of the lines: the status line is not compared, and no step
//!   names a source line (`view.goto target=line` and `percent`, `sel.yank`
//!   of a line or a location).
//! * The session's place without the column cursor is a source line, or a
//!   character that a search or the column cursor left in it: a row that is
//!   moved to is at its line's start, which is another one in the two files.
//!   So what starts at that place (a search, the next match, a mark that is
//!   set, the column cursor that begins on the match the session is at) is a
//!   step only while both sessions are at the same offset, and a click, which
//!   goes to a source line then, only with the column cursor.
//! * A line break is no character of its line, so a click on the blank that is
//!   drawn for it is on the character before it, and one on a space is on the
//!   space: clicks and drags are on letters.
//! * A jump ends the cursor mode, but not one within the source line: the
//!   column cursor is turned off before a jump to the mark.
//! * A row that is selected as a whole goes on to the end of its source line
//!   where no row below shows more of that line, and that is another line in
//!   the two files. In a record of one long field it is the line break that
//!   ends the row, or the space there: a selection is compared without the
//!   blanks at its end. In a record of two long fields beside each other it
//!   is text, so there only characters are selected, not rows (what rows
//!   select there has a test of its own, `further_rows_selected.rs`).
//! * What is copied of rows is the lines of the file that they show a part of,
//!   whole, and a record is several of them in the one file: each copy is
//!   compared with the lines of its own file.
//!
//! The words have no doubled quotes: where a row ends with one is a matter of
//! the quotes and not of the breaks.

mod further_rows_common;
mod mouse_common;
mod mouse_select_common;

use further_rows_common::*;
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use proptest::prelude::*;
use serde_json::{Value, json};

#[derive(Debug, Clone)]
enum Step {
    /// A command that starts from what the view shows.
    Run(&'static str, Value),
    /// One that starts from the session's place.
    FromPlace(&'static str, Value),
    /// The column cursor's, which do nothing without it.
    Column(&'static str, i64),
    /// On a letter: the row of the screen, and which of its letters.
    Click(usize, usize),
    Drag((usize, usize), (usize, usize)),
    /// To the mark, with the column cursor off.
    Jump,
    Select(&'static str),
    Copy,
    Resize(u16),
}

fn words_of(rows: std::ops::Range<usize>) -> impl Strategy<Value = Vec<&'static str>> {
    let word = prop::sample::select(vec!["oak", "elm", "yew", "ashes", "rowanberry"]);
    prop::collection::vec(word, rows)
}

/// A quoted field: words, with a line break or a space between two.
fn field() -> impl Strategy<Value = String> {
    words_of(1..30).prop_flat_map(|words| {
        let breaks = prop::collection::vec(prop::bool::weighted(0.4), words.len());
        breaks.prop_map(move |breaks| {
            let mut field = String::from("\"");
            for (at, (word, broken)) in words.iter().zip(breaks).enumerate() {
                if at > 0 {
                    field.push(if broken { '\n' } else { ' ' });
                }
                field.push_str(word);
            }
            field + "\""
        })
    })
}

/// A file of records with a long field each, or two (`two`).
fn file(two: bool) -> impl Strategy<Value = String> {
    let key = prop::sample::select(vec!["a", "bb"]).prop_map(str::to_owned);
    let first = if two { field().boxed() } else { key.boxed() };
    let record = (first, field()).prop_map(|(a, b)| format!("{a},{b}\n"));
    let records = prop::collection::vec(record, 1..4);
    records.prop_map(|records| format!("k,wide\n{}z,last\n", records.concat()))
}

fn steps(two: bool) -> impl Strategy<Value = Vec<Step>> {
    let modes = if two {
        vec!["char"]
    } else {
        vec!["char", "line"]
    };
    prop::collection::vec(step(modes), 1..20)
}

fn step(modes: Vec<&'static str>) -> impl Strategy<Value = Step> {
    let either = prop::sample::select(vec![-1i64, 1]);
    let unit = prop::sample::select(vec!["half_page", "page"]);
    let motion = vec!["char", "word", "word_end", "row", "line_start", "line_end"];
    let word = prop::sample::select(vec!["oak", "yew", "ash", "berry"]);
    let letter = || (1usize..11, 0usize..40);
    let end = prop::sample::select(vec!["top", "bottom"]);
    prop_oneof![
        4 => (-4i64..5).prop_map(|count| Step::Run("view.scroll", json!({"unit": "line", "count": count}))),
        1 => (unit, either).prop_map(|(unit, count)| Step::Run("view.scroll", json!({"unit": unit, "count": count}))),
        1 => end.prop_map(|end| Step::Run("view.goto", json!({ "target": end }))),
        3 => any::<bool>().prop_map(|on| {
            let to = json!({ "enabled": on });
            if on { Step::FromPlace("view.column", to) } else { Step::Run("view.column", to) }
        }),
        1 => Just(Step::Jump),
        2 => word.prop_map(|word| Step::FromPlace("search.start", json!({ "pattern": word }))),
        2 => Just(Step::FromPlace("search.next", json!({}))),
        1 => Just(Step::FromPlace("search.prev", json!({}))),
        1 => Just(Step::FromPlace("mark.set", json!({"name": "a"}))),
        4 => (prop::sample::select(motion), -3i64..4).prop_map(|(to, count)| Step::Column(to, count)),
        3 => letter().prop_map(|(row, nth)| Step::Click(row, nth)),
        1 => (letter(), letter()).prop_map(|(from, to)| Step::Drag(from, to)),
        2 => prop::sample::select(modes).prop_map(Step::Select),
        1 => Just(Step::Copy),
        1 => (20u16..45).prop_map(Step::Resize),
    ]
}

/// The offset the session has its place at.
fn place(view: &mut EventLoop) -> usize {
    let info = ok(view, "session.info", json!({}));
    number(&info["location"]["pos"]["offset"])
}

/// The cell of letter `nth`, or the last, of row `row` of the screen.
fn letter(view: &mut EventLoop, row: usize, nth: usize) -> Option<(u16, u16)> {
    let rows = screen(view);
    let letters = rows[row].chars().enumerate();
    let letters = letters.filter(|(_, c)| c.is_ascii_alphabetic());
    let (col, _) = letters.take(nth + 1).last()?;
    let from_one = |at: usize| u16::try_from(at + 1).unwrap();
    Some((from_one(col), from_one(row)))
}

/// Text compared without what differs by nature.
fn plain(text: &str) -> String {
    text.replace('\n', " ").trim_end().to_owned()
}

/// Copies the selection; what was copied, if there is one.
fn copy(view: &mut EventLoop) -> Option<String> {
    dispatch(view, "sel.yank", json!({"target": "selection"})).ok()?;
    copied().last().cloned()
}

/// The lines of the file `text` that what is marked has a part of, whole,
/// where a copy takes them and not only what is marked.
fn lines_taken(view: &mut EventLoop, text: &str) -> Option<String> {
    let got = dispatch(view, "sel.get", json!({})).ok()?;
    got.get("taken").filter(|taken| !taken.is_null())?;
    let range = &got["range"];
    let (start, end) = (
        number(&range["start"]["offset"]),
        number(&range["end"]["offset"]),
    );
    let first = text[..start].rfind('\n').map_or(0, |at| at + 1);
    let last = text[end - 1..].find('\n').map_or(text.len(), |at| end + at);
    Some(text[first..last].to_owned())
}

/// Runs `step`; what a copy copied. `alike` says that both sessions are at
/// the same offset.
fn run(view: &mut EventLoop, step: &Step, alike: bool) -> Option<String> {
    let column = ok(view, "view.cursor", json!({}))["col"].is_number();
    match step {
        Step::Run(method, params) => drop(dispatch(view, method, params.clone())),
        Step::FromPlace(method, params) if alike => drop(dispatch(view, method, params.clone())),
        Step::Column(target, count) if column => {
            let direction = if *count < 0 { "prev" } else { "next" };
            let to = json!({"target": target, "direction": direction, "count": count.abs()});
            drop(dispatch(view, "view.goto", to));
        }
        // Away from the last one, or it may be the second of a double click.
        Step::Click(row, nth) if column => {
            let (col, row) = letter(view, *row, *nth)?;
            click(view, col, 1);
            click(view, col, row);
        }
        Step::Drag(from, to) => {
            let from = letter(view, from.0, from.1)?;
            let to = letter(view, to.0, to.1)?;
            if from != to {
                drag_jump(view, from, to);
            }
        }
        Step::Jump => {
            ok(view, "view.column", json!({"enabled": false}));
            drop(dispatch(view, "mark.jump", json!({"name": "a"})));
        }
        Step::Select(mode) => drop(dispatch(view, "sel.start", json!({ "mode": mode }))),
        Step::Copy => return copy(view).map(|text| plain(&text)),
        Step::Resize(width) => resize(view, *width),
        _ => {}
    }
    None
}

/// What both viewers show alike.
fn shown(view: &mut EventLoop) -> Value {
    let mut rows = screen(view);
    rows.pop();
    let selection = dispatch(view, "sel.get", json!({})).ok().map(|got| {
        let text = plain(got["text"].as_str().unwrap());
        (got["range"]["start"]["offset"].clone(), text)
    });
    json!({
        "rows": rows[1..],
        "cursor": index(view),
        "top": top_row(view),
        "character": ok(view, "view.cursor", json!({}))["offset"],
        "selection": selection,
    })
}

/// Runs `steps` on both files and compares after each.
fn assert_alike(text: &str, steps: &[Step]) -> Result<(), TestCaseError> {
    let one = one_line_each(text);
    let (mut several, _dir) = wrapped("t.csv", text);
    let (mut single, _other) = wrapped("t.csv", &one);
    prop_assert_eq!(shown(&mut several), shown(&mut single));
    for (at, step) in steps.iter().enumerate() {
        if matches!(step, Step::Copy) {
            let lines = (
                lines_taken(&mut several, text),
                lines_taken(&mut single, &one),
            );
            if lines.0.is_some() || lines.1.is_some() {
                for (view, lines) in [(&mut several, lines.0), (&mut single, lines.1)] {
                    let copied = copy(view);
                    prop_assert!(copied.is_some(), "step {}: nothing copied", at);
                    if lines.is_some() {
                        prop_assert_eq!(copied, lines, "step {}: {:?}", at, step);
                    }
                }
                let both = (shown(&mut several), shown(&mut single));
                prop_assert_eq!(both.0, both.1, "step {}: {:?}", at, step);
                continue;
            }
        }
        let alike = place(&mut several) == place(&mut single);
        let copies = (
            run(&mut several, step, alike),
            run(&mut single, step, alike),
        );
        prop_assert_eq!(copies.0, copies.1, "step {}: {:?}", at, step);
        let both = (shown(&mut several), shown(&mut single));
        prop_assert_eq!(both.0, both.1, "step {}: {:?}", at, step);
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]

    #[test]
    fn a_long_field_of_several_lines_behaves_as_one_of_a_single_line(
        text in file(false),
        steps in steps(false),
    ) {
        assert_alike(&text, &steps)?;
    }

    #[test]
    fn two_long_fields_of_several_lines_behave_as_two_of_a_single_line(
        text in file(true),
        steps in steps(true),
    ) {
        assert_alike(&text, &steps)?;
    }
}

/// `text` with a space for each line break inside quotes.
fn one_line_each(text: &str) -> String {
    let mut quoted = false;
    let flat = text.chars().map(|c| {
        quoted ^= c == '"';
        if quoted && c == '\n' { ' ' } else { c }
    });
    flat.collect()
}
