//! Property: for any document of 1 to 2 000 `line` blocks, some of them
//! lines of several pieces (`pathlamp_layout::PIECE_BYTES`), any screen
//! and any sequence of motions and jumps, the windowed view lands where
//! the view of today lands, which laid out the whole document, and its
//! window holds the cursor.
//!
//! The oracle is today's view kept whole in [`super::oracle`], a frozen
//! copy of this crate's source: the same steps are dispatched to a
//! client of it and to a client of the crate, and after each step the
//! two must agree on whether the command succeeded (and its error code
//! when it did not), on the cursor's source line and on the top line's
//! source line. The windowed view's window, a range of pieces, must hold
//! the cursor's piece, be no larger than the bound, and be what its
//! layout holds: the layout's lines are those of the window's pieces,
//! from its first piece to its last; wrapped, it holds the pieces of a
//! long line near the screen, not the whole line. The frozen view does
//! not chop a document's lines, so wrapping off is compared with this
//! crate's own view laid out whole (long-line-layout-cost).

use proptest::prelude::*;
use proptest::sample::Index;
use serde_json::{Value, json};

use super::oracle;
use super::{EventLoop, Size, caps, dispatch, temp_file, viewing, window_bound};
use crate::front_end::Viewing;

/// One motion or jump, as a command and its parameters.
#[derive(Debug, Clone)]
enum Step {
    /// `view.scroll` by `count` of a unit.
    Scroll(&'static str, i64),
    /// `view.goto target=line`, to the line an index picks, or to the
    /// last line without one.
    Line(Option<Index>),
    /// `view.goto target=line`, to the line of several pieces an index
    /// picks (any line when there is none).
    LongLine(Index),
    /// `view.goto target=percent`.
    Percent(u8),
    /// `view.goto target=block`, next or previous.
    Block(bool),
    /// `view.cursor line=`, to the line an index picks.
    Cursor(Index),
    /// `search.start` for the token of the line an index picks, forward
    /// or backward.
    Search(Index, bool),
    /// `search.abort`: back to where the search began, or error 1002.
    SearchAbort,
    /// `mark.set name=a` where the reader is.
    MarkSet,
    /// `mark.jump name=a`.
    MarkJump,
    /// `nav.back`.
    Back,
    /// `nav.forward`.
    Forward,
    /// `view.column enabled=`: the column cursor on or off. Only
    /// [`whole_numbers_agree_with_the_whole_document_view`] and
    /// [`cursor_and_selection_steps_land_where_the_whole_document_view_lands`]
    /// take it, and the steps below only the latter.
    Column(bool),
    /// `view.cursor line= col=`: the column cursor placed on the line an
    /// index picks, at a column from 1.
    CursorCol(Index, u16),
    /// `view.cursor line= col=` on the line of several pieces an index
    /// picks (any line when there is none).
    CursorLong(Index, u16),
    /// A key, as typed (`keys.feed`): in the cursor mode a motion of the
    /// column cursor, and with a selection started one that extends it.
    Key(&'static str),
    /// `sel.start mode=char`, or `mode=line` when false.
    SelStart(bool),
    /// `sel.yank target=selection`.
    Yank,
    /// `sel.clear`.
    SelClear,
    /// `view.wrap enabled=` with the cursor outside a table or code
    /// block: the document's lines wrapped or chopped. Only
    /// [`a_window_answers_as_the_whole_view_wrapped_and_not`] takes it.
    Wrap(bool),
    /// `view.hscroll count=`, which chops the lines while the offset is
    /// above 0.
    Hscroll(i64),
}

/// The lines of a document a step picks from.
struct Lines {
    /// How many there are.
    count: usize,
    /// The lines of several pieces, from 1.
    long: Vec<usize>,
}

impl Lines {
    fn of(text: &str) -> Lines {
        let lines: Vec<&str> = text.split('\n').collect();
        let long = lines
            .iter()
            .enumerate()
            .filter(|(_, line)| line.len() > pathlamp_layout::PIECE_BYTES)
            .map(|(i, _)| i + 1)
            .collect();
        Lines {
            count: lines.len(),
            long,
        }
    }
}

impl Step {
    /// The command for a document of `lines`. A picked line runs to two
    /// past the last, so that lines outside the document are asked for
    /// too.
    fn command(&self, lines: &Lines) -> (&'static str, Value) {
        let pick = |index: &Index| index.index(lines.count + 2) + 1;
        let long = |index: &Index| match lines.long.len() {
            0 => pick(index),
            n => lines.long[index.index(n)],
        };
        match self {
            Step::Scroll(unit, count) => ("view.scroll", json!({"unit": unit, "count": count})),
            Step::Line(None) => ("view.goto", json!({"target": "line"})),
            Step::Line(Some(index)) => {
                ("view.goto", json!({"target": "line", "value": pick(index)}))
            }
            Step::LongLine(index) => ("view.goto", json!({"target": "line", "value": long(index)})),
            Step::Percent(percent) => ("view.goto", json!({"target": "percent", "value": percent})),
            Step::Block(next) => (
                "view.goto",
                json!({"target": "block", "direction": if *next { "next" } else { "prev" }}),
            ),
            Step::Cursor(index) => ("view.cursor", json!({"line": pick(index)})),
            Step::Search(index, forward) => (
                "search.start",
                json!({
                    "pattern": format!("L{}x", pick(index)),
                    "direction": if *forward { "forward" } else { "backward" },
                }),
            ),
            Step::SearchAbort => ("search.abort", json!({})),
            Step::MarkSet => ("mark.set", json!({"name": "a"})),
            Step::MarkJump => ("mark.jump", json!({"name": "a"})),
            Step::Back => ("nav.back", json!({})),
            Step::Forward => ("nav.forward", json!({})),
            Step::Column(enabled) => ("view.column", json!({"enabled": enabled})),
            Step::CursorCol(index, col) => {
                ("view.cursor", json!({"line": pick(index), "col": col}))
            }
            Step::CursorLong(index, col) => {
                ("view.cursor", json!({"line": long(index), "col": col}))
            }
            Step::Key(key) => ("keys.feed", json!({"keys": key})),
            Step::SelStart(chars) => (
                "sel.start",
                json!({"mode": if *chars { "char" } else { "line" }}),
            ),
            Step::Yank => ("sel.yank", json!({"target": "selection"})),
            Step::SelClear => ("sel.clear", json!({})),
            Step::Wrap(enabled) => ("view.wrap", json!({"enabled": enabled})),
            Step::Hscroll(count) => ("view.hscroll", json!({"count": count})),
        }
    }
}

fn step() -> impl Strategy<Value = Step> {
    let unit = prop_oneof![Just("line"), Just("half_page"), Just("page")];
    let count = prop_oneof![1i64..=40, -40i64..=-1];
    prop_oneof![
        6 => (unit, count).prop_map(|(unit, count)| Step::Scroll(unit, count)),
        3 => proptest::option::of(any::<Index>()).prop_map(Step::Line),
        1 => any::<Index>().prop_map(Step::LongLine),
        2 => (0u8..=100).prop_map(Step::Percent),
        1 => any::<bool>().prop_map(Step::Block),
        2 => any::<Index>().prop_map(Step::Cursor),
        2 => (any::<Index>(), any::<bool>()).prop_map(|(index, forward)| Step::Search(index, forward)),
        2 => Just(Step::SearchAbort),
        1 => Just(Step::MarkSet),
        1 => Just(Step::MarkJump),
        2 => Just(Step::Back),
        1 => Just(Step::Forward),
    ]
}

/// A document of 1 to 2 000 lines: each empty, or `L<line>x` and up to
/// 100 more characters of words, so that lines wrap at narrow widths;
/// and, in most documents, up to three lines longer than
/// `pathlamp_layout::PIECE_BYTES` ([`long_line`]), alone or between
/// short lines, which the layout cuts into pieces.
fn document() -> impl Strategy<Value = String> {
    let line = proptest::option::weighted(0.85, 0usize..=100);
    let long = (any::<Index>(), long_line());
    (
        proptest::collection::vec(line, 1..=2000),
        proptest::collection::vec(long, 0..=3),
    )
        .prop_map(|(lines, long)| {
            let words = "lorem ipsum dolor sit amet ".repeat(4);
            let mut lines: Vec<Option<String>> = lines
                .iter()
                .map(|extra| extra.map(|extra| words[..extra].to_owned()))
                .collect();
            for (index, text) in long {
                let at = index.index(lines.len());
                lines[at] = Some(text);
            }
            lines
                .iter()
                .enumerate()
                .map(|(i, text)| match text {
                    None => String::new(),
                    Some(text) => format!("L{}x {text}", i + 1),
                })
                .collect::<Vec<_>>()
                .join("\n")
        })
}

/// The patterns a long line repeats: words of ASCII, text with wide
/// characters and combining marks, and text with tabs and a control
/// character.
const PATTERNS: [&str; 3] = [
    "lorem ipsum dolor sit amet, consectetur adipiscing elit ",
    "na\u{ef}ve caf\u{e9} \u{6f22}\u{5b57}\u{304b}\u{306a} e\u{301}a\u{308} dolor ",
    "key\tvalue\tmore\u{7}text and words\t",
];

/// The text of a line of 1 to [`LONG_PIECES`] pieces and a little over:
/// a pattern of [`PATTERNS`] repeated, from an offset into it so that
/// the cuts fall in different places.
fn long_line() -> impl Strategy<Value = String> {
    (
        0..PATTERNS.len(),
        1..=LONG_PIECES,
        0usize..4_000,
        0usize..40,
    )
        .prop_map(|(pattern, pieces, extra, skip)| {
            let pattern = PATTERNS[pattern];
            let bytes = pieces * pathlamp_layout::PIECE_BYTES + extra;
            let mut text = String::with_capacity(bytes + pattern.len());
            let skip = (0..=skip.min(pattern.len()))
                .rev()
                .find(|&at| pattern.is_char_boundary(at))
                .unwrap_or(0);
            text.push_str(&pattern[skip..]);
            while text.len() < bytes {
                text.push_str(pattern);
            }
            text
        })
}

/// The most pieces a long line of [`document`] has, about.
const LONG_PIECES: usize = 12;

/// The bytes of a short line of [`document`], at most.
const SHORT_LINE: usize = 110;

/// The most pieces of a long line a wrapped window holds: those near the
/// screen, not the line. Six screens of rows and the pieces on either
/// side of them, with room to spare.
const WINDOW_PIECES: usize = 8;

/// The source a chopped window holds beyond the screen on either side,
/// as the window's `REACH` (`crate::window`) says, 64 KiB.
const REACH: usize = 64 * 1024;

/// The pieces a chopped window may hold beyond twice `REACH` on either
/// side: the rest of the piece the screen starts or ends in, the one
/// piece it always holds beyond the screen, and the pieces a jump holds
/// around the row it lands on. (A window is placed with `REACH` beyond
/// the lines it is placed for, and kept while the screen moves until it
/// holds more than twice that.)
const CHOPPED_PIECES: usize = 4;

/// A client of the oracle, today's view, of `size` showing the file at
/// `path`; the first frame is drawn. Its `clip.copy` is the stand-in
/// [`super::clip_copy`], as the windowed view's is.
pub(super) fn oracle_viewing(path: &std::path::Path, size: Size) -> oracle::EventLoop {
    use oracle::Viewing as _;
    let session = pathlamp_core::Session::with_extensions(&[oracle::register, super::clip_copy]);
    let size = oracle::Size {
        width: size.width,
        height: size.height,
    };
    let mut event_loop = oracle::EventLoop::new(session, oracle::Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), pathlamp_layout::Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    event_loop
}

/// [`dispatch`] to the oracle's client.
pub(super) fn oracle_dispatch(
    event_loop: &mut oracle::EventLoop,
    method: &str,
    params: Value,
) -> Result<Value, Value> {
    let (reply, answer) = std::sync::mpsc::channel();
    event_loop
        .sender()
        .send(oracle::Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

/// Where a view is: the cursor's source line, the top line's, and the rows
/// told with them.
#[derive(Debug, PartialEq, Eq)]
struct Place {
    cursor: Option<usize>,
    top: Option<usize>,
    rows: Option<(usize, Option<usize>)>,
}

fn place(event_loop: &mut EventLoop) -> Place {
    let position = event_loop.view_mut().area().position();
    Place {
        cursor: position.map(|p| p.line),
        top: position.map(|p| p.rows.top_line),
        rows: position.map(|p| (p.rows.top_row, p.rows.cursor_row)),
    }
}

fn oracle_place(event_loop: &mut oracle::EventLoop) -> Place {
    use oracle::Viewing as _;
    let position = event_loop.view_mut().active().position();
    Place {
        cursor: position.map(|p| p.line),
        top: position.map(|p| p.top_line),
        rows: position.map(|p| (p.top_row, p.cursor_row)),
    }
}

/// Whether a command succeeded, and its error code when it did not.
fn outcome(result: &Result<Value, Value>) -> Result<(), Value> {
    result
        .as_ref()
        .map(|_| ())
        .map_err(|error| error["code"].clone())
}

/// Checks the windowed view's window after `step`: it holds the cursor's
/// piece, is no larger than the bound, and is what the layout holds. A
/// wrapped window holds the pieces near the screen, not every piece of
/// a long line: no more source than the bound's short lines and
/// [`WINDOW_PIECES`] pieces.
fn check_window(event_loop: &mut EventLoop, height: u16, step: &str) -> Result<(), TestCaseError> {
    let view = event_loop.view_mut().area();
    let window = view.window();
    let lines: Vec<usize> = view
        .layout
        .lines
        .iter()
        .map(|line| line.source.start.line)
        .collect();
    prop_assert!(
        window.len() <= window_bound(height),
        "{}: the window {:?} holds at most {} pieces",
        step,
        window,
        window_bound(height)
    );
    if let Some(row) = view.layout.lines.get(view.cursor) {
        let piece = view.block_of_offset(row.source.start.offset);
        prop_assert!(
            window.contains(&piece),
            "{}: the window {:?} holds the cursor's piece {}",
            step,
            window,
            piece
        );
    }
    let line_of = |piece: usize| {
        let document = view.shown.as_deref()?;
        Some(view.pieces.piece(document, piece)?.start.line)
    };
    prop_assert_eq!(
        lines.first().copied(),
        (!window.is_empty())
            .then(|| line_of(window.start))
            .flatten()
    );
    prop_assert_eq!(
        lines.last().copied(),
        (!window.is_empty())
            .then(|| line_of(window.end - 1))
            .flatten()
    );
    prop_assert!(
        lines
            .windows(2)
            .all(|pair| pair[0] <= pair[1] && pair[1] <= pair[0] + 1),
        "{}: the layout's lines are the window's pieces in order, none left out",
        step
    );
    if window.is_empty() {
        return Ok(());
    }
    let offsets = view.window_offsets();
    let end = offsets
        .end
        .min(view.text.as_ref().map_or(0, |t| t.text().len()));
    if !view.chops() {
        let bytes = end.saturating_sub(offsets.start);
        let bound =
            window_bound(height) * SHORT_LINE + WINDOW_PIECES * pathlamp_layout::PIECE_BYTES;
        prop_assert!(
            bytes <= bound,
            "{}: the window {:?} holds {} bytes of source, more than {}",
            step,
            window,
            bytes,
            bound
        );
    } else if let Some(first) = view.layout.lines.get(view.top) {
        // Chopped, a piece is a row: the window holds the screen and no
        // more than twice `REACH` bytes and a few pieces beyond it on
        // either side.
        let rows = view.rows.unwrap_or(1).max(1);
        let last = &view.layout.lines[(view.top + rows).min(view.layout.lines.len()) - 1];
        let above = first.source.start.offset.saturating_sub(offsets.start);
        let below = end.saturating_sub(last.source.end.offset);
        let bound = 2 * REACH + CHOPPED_PIECES * pathlamp_layout::PIECE_BYTES;
        prop_assert!(
            above <= bound && below <= bound,
            "{}: the chopped window {:?} holds {} bytes above the screen and {} below, \
             more than {} on a side",
            step,
            window,
            above,
            below,
            bound
        );
    }
    Ok(())
}

/// The case count: 32 unless `PROPTEST_CASES` says otherwise.
fn config() -> ProptestConfig {
    let mut config = ProptestConfig::default();
    if std::env::var_os("PROPTEST_CASES").is_none() {
        config.cases = 32;
    }
    config
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn motions_and_jumps_land_where_the_whole_document_view_lands(
        text in document(),
        width in 20u16..=80,
        height in 8u16..=30,
        steps in proptest::collection::vec(step(), 1..=20),
    ) {
        let lines = Lines::of(&text);
        let (_tmp, path) = temp_file("property.txt", &text);
        let size = Size { width, height };
        let (mut windowed, _) = viewing(&path, size, false);
        let mut whole = oracle_viewing(&path, size);
        prop_assert_eq!(place(&mut windowed), oracle_place(&mut whole), "the first frame");
        check_window(&mut windowed, height, "the first frame")?;
        for (i, step) in steps.iter().enumerate() {
            let (method, params) = step.command(&lines);
            let what = format!("step {i}: {method} {params}");
            let got = dispatch(&mut windowed, method, params.clone());
            let want = oracle_dispatch(&mut whole, method, params);
            prop_assert_eq!(outcome(&got), outcome(&want), "{}", what);
            prop_assert_eq!(place(&mut windowed), oracle_place(&mut whole), "{}", what);
            check_window(&mut windowed, height, &what)?;
        }
        let _ = std::fs::remove_file(&path);
    }
}

// ---------------------------------------------------------------------
// Criterion 7: the whole document's numbers.
// ---------------------------------------------------------------------

/// The steps of the property above, and the column cursor turned on or
/// off: the window stays within the bound either way.
fn indexed_step() -> impl Strategy<Value = Step> {
    prop_oneof![
        9 => step(),
        1 => any::<bool>().prop_map(Step::Column),
    ]
}

/// A command's result with an error reduced to its code, so that two
/// views' results can be compared.
fn comparable(result: Result<Value, Value>) -> Result<Value, Value> {
    result.map_err(|error| error["code"].clone())
}

/// Checks the area's window after `step`: no larger than the bound,
/// whatever the view is doing. There is no wide-window rule: the column
/// cursor, a selection, the record view, hints and a focused link keep a
/// window too.
fn check_rule(windowed: &mut EventLoop, height: u16, step: &str) -> Result<(), TestCaseError> {
    let window = windowed.view_mut().area().window();
    prop_assert!(
        window.len() <= window_bound(height),
        "{}: the window {:?} holds at most {} blocks",
        step,
        window,
        window_bound(height)
    );
    Ok(())
}

proptest! {
    #![proptest_config(config())]

    /// `view.info` (its `top`, `percent` and the rest), the result of
    /// every step (`view.scroll`'s and `view.goto`'s `top`, `view.cursor`'s
    /// `index`, and every other command's) and `view.cursor`'s report
    /// after every step are the whole document's numbers: what the
    /// oracle, which lays out the whole document, answers.
    #[test]
    fn whole_numbers_agree_with_the_whole_document_view(
        text in document(),
        width in 20u16..=80,
        height in 8u16..=30,
        steps in proptest::collection::vec(indexed_step(), 1..=20),
    ) {
        let lines = Lines::of(&text);
        let (_tmp, path) = temp_file("numbers.txt", &text);
        let size = Size { width, height };
        let (mut windowed, _) = viewing(&path, size, false);
        let mut whole = oracle_viewing(&path, size);
        let info = json!({});
        prop_assert_eq!(
            comparable(dispatch(&mut windowed, "view.info", info.clone())),
            comparable(oracle_dispatch(&mut whole, "view.info", info.clone())),
            "view.info of the first frame"
        );
        check_rule(&mut windowed, height, "the first frame")?;
        for (i, step) in steps.iter().enumerate() {
            let (method, params) = step.command(&lines);
            let what = format!("step {i}: {method} {params}");
            prop_assert_eq!(
                comparable(dispatch(&mut windowed, method, params.clone())),
                comparable(oracle_dispatch(&mut whole, method, params)),
                "{}: the result",
                what
            );
            prop_assert_eq!(
                comparable(dispatch(&mut windowed, "view.info", info.clone())),
                comparable(oracle_dispatch(&mut whole, "view.info", info.clone())),
                "{}: view.info",
                what
            );
            prop_assert_eq!(
                comparable(dispatch(&mut windowed, "view.cursor", info.clone())),
                comparable(oracle_dispatch(&mut whole, "view.cursor", info.clone())),
                "{}: view.cursor",
                what
            );
            check_rule(&mut windowed, height, &what)?;
        }
        let _ = std::fs::remove_file(&path);
    }
}

// ---------------------------------------------------------------------
// viewport-layout-cursor: the column cursor and the selection.
// ---------------------------------------------------------------------

/// The keys of the cursor mode's motions (`docs/decisions.md`, P45 and
/// P48): outside the mode they are the pager's keys, as typed.
const KEYS: [&str; 9] = ["j", "k", "w", "b", "e", "h", "l", "0", "$"];

/// The steps of the first property, and the column cursor's and the
/// selection's: `view.column`, `view.cursor col=`, the column motions by
/// key, `sel.start`, the motions that extend it, `sel.yank` and
/// `sel.clear`.
fn cursor_step() -> impl Strategy<Value = Step> {
    prop_oneof![
        4 => step(),
        2 => any::<bool>().prop_map(Step::Column),
        2 => (any::<Index>(), 1u16..=120).prop_map(|(index, col)| Step::CursorCol(index, col)),
        2 => (any::<Index>(), column()).prop_map(|(index, col)| Step::CursorLong(index, col)),
        8 => proptest::sample::select(KEYS.to_vec()).prop_map(Step::Key),
        2 => any::<bool>().prop_map(Step::SelStart),
        1 => Just(Step::Yank),
        1 => Just(Step::SelClear),
    ]
}

/// A column to place the column cursor on a long line: near its start,
/// or pieces away from it.
fn column() -> impl Strategy<Value = u16> {
    prop_oneof![1u16..=120, 1u16..=u16::MAX]
}

proptest! {
    #![proptest_config(config())]

    /// With the column cursor and the selection in play, every step
    /// lands where the oracle, which lays out the whole document, lands:
    /// the step's result (a key's commands and theirs), the cursor's and
    /// the top line's source line, `view.cursor` (its `col` and `offset`
    /// with the column cursor on), the selection (`sel.get`'s range and
    /// text) and the text a yank copies agree after every step; and the
    /// window holds the cursor, is what the layout holds and is within
    /// the bound in every state.
    #[test]
    fn cursor_and_selection_steps_land_where_the_whole_document_view_lands(
        text in document(),
        width in 20u16..=80,
        height in 8u16..=30,
        steps in proptest::collection::vec(cursor_step(), 1..=30),
    ) {
        let lines = Lines::of(&text);
        let (_tmp, path) = temp_file("cursor.txt", &text);
        let size = Size { width, height };
        let (mut windowed, _) = viewing(&path, size, false);
        let mut whole = oracle_viewing(&path, size);
        let _ = super::copied();
        let none = json!({});
        check_window(&mut windowed, height, "the first frame")?;
        for (i, step) in steps.iter().enumerate() {
            let (method, params) = step.command(&lines);
            let what = format!("step {i}: {method} {params}");
            let got = comparable(dispatch(&mut windowed, method, params.clone()));
            let got_copied = super::copied();
            let want = comparable(oracle_dispatch(&mut whole, method, params));
            let want_copied = super::copied();
            prop_assert_eq!(got, want, "{}: the result", what);
            prop_assert!(
                got_copied == want_copied,
                "{}: the text copied, {:?} bytes against {:?}",
                what,
                got_copied.iter().map(String::len).collect::<Vec<_>>(),
                want_copied.iter().map(String::len).collect::<Vec<_>>()
            );
            prop_assert_eq!(place(&mut windowed), oracle_place(&mut whole), "{}", what);
            prop_assert_eq!(
                comparable(dispatch(&mut windowed, "view.cursor", none.clone())),
                comparable(oracle_dispatch(&mut whole, "view.cursor", none.clone())),
                "{}: view.cursor",
                what
            );
            prop_assert_eq!(
                comparable(dispatch(&mut windowed, "sel.get", none.clone())),
                comparable(oracle_dispatch(&mut whole, "sel.get", none.clone())),
                "{}: sel.get",
                what
            );
            check_window(&mut windowed, height, &what)?;
        }
        let _ = std::fs::remove_file(&path);
    }
}

// ---------------------------------------------------------------------
// long-line-layout-cost: wrapped and not, against the whole view.
// ---------------------------------------------------------------------

/// A client of this crate's view of `size` showing the file at `path`,
/// with line numbers when `numbered`, that lays out the whole document:
/// its area has no rows, so it lays out no window (`DocView::wants_wide`).
/// The oracle of the property below, which the frozen view cannot be: it
/// does not chop a document's lines.
fn whole_viewing(path: &std::path::Path, size: Size, numbered: bool) -> EventLoop {
    let (mut event_loop, _) = viewing(path, size, numbered);
    let area = event_loop.view_mut().area_mut();
    let width = u16::try_from(area.width).unwrap();
    area.rows = None;
    area.lay_out(Some(width));
    event_loop.draw().unwrap();
    event_loop
}

/// The steps of the cursor property, and wrapping turned off and on and
/// the view scrolled sideways.
fn wrap_step() -> impl Strategy<Value = Step> {
    prop_oneof![
        8 => cursor_step(),
        2 => any::<bool>().prop_map(Step::Wrap),
        1 => prop_oneof![1i64..=30, -30i64..=-1].prop_map(Step::Hscroll),
    ]
}

proptest! {
    #![proptest_config(config())]

    /// On documents with lines of several pieces, wrapped and not, with
    /// line numbers or without, every step answers as a view of the
    /// whole document does: the step's result, `view.info`,
    /// `view.cursor`, `sel.get`, the text a yank copies and the screen
    /// drawn (`view.render`, the gutter's numbers with it); and the
    /// window holds the cursor, is what the layout holds and is bounded
    /// by the screen in every state.
    #[test]
    fn a_window_answers_as_the_whole_view_wrapped_and_not(
        text in document(),
        width in 20u16..=80,
        height in 8u16..=30,
        numbered in any::<bool>(),
        steps in proptest::collection::vec(wrap_step(), 1..=30),
    ) {
        let lines = Lines::of(&text);
        let (_tmp, path) = temp_file("wrap.txt", &text);
        let size = Size { width, height };
        let (mut windowed, _) = viewing(&path, size, numbered);
        let mut whole = whole_viewing(&path, size, numbered);
        let _ = super::copied();
        let none = json!({});
        check_window(&mut windowed, height, "the first frame")?;
        for (i, step) in steps.iter().enumerate() {
            let (method, params) = step.command(&lines);
            let what = format!("step {i}: {method} {params}");
            let got = comparable(dispatch(&mut windowed, method, params.clone()));
            let got_copied = super::copied();
            let want = comparable(dispatch(&mut whole, method, params));
            let want_copied = super::copied();
            prop_assert_eq!(got, want, "{}: the result", what);
            prop_assert!(
                got_copied == want_copied,
                "{}: the text copied, {:?} bytes against {:?}",
                what,
                got_copied.iter().map(String::len).collect::<Vec<_>>(),
                want_copied.iter().map(String::len).collect::<Vec<_>>()
            );
            for asked in ["view.info", "view.cursor", "sel.get", "view.render"] {
                prop_assert_eq!(
                    comparable(dispatch(&mut windowed, asked, none.clone())),
                    comparable(dispatch(&mut whole, asked, none.clone())),
                    "{}: {}",
                    what,
                    asked
                );
            }
            check_window(&mut windowed, height, &what)?;
        }
        let _ = std::fs::remove_file(&path);
    }
}

/// What is done on a place come back to, before the cursor mode is turned on
/// there: random steps seldom end on the row they began on.
#[test]
fn the_mode_begins_after_back_where_the_whole_document_view_begins_it() {
    let text: String = (1..=60)
        .map(|n| format!("L{n}x {}\n", "lorem ipsum dolor ".repeat(n % 7)))
        .collect();
    let size = Size {
        width: 30,
        height: 12,
    };
    let mode = |on: bool| ("view.column", json!({ "enabled": on }));
    let search = |pattern| ("search.start", json!({ "pattern": pattern }));
    let abort = || ("search.abort", json!({}));
    let keys = |keys| ("keys.feed", json!({ "keys": keys }));
    let line = json!({"line": 5});
    let between = [
        vec![],
        vec![mode(true), mode(false)],
        vec![("view.cursor", line.clone())],
        vec![("view.goto", json!({"target": "line", "value": 5}))],
        vec![keys("j"), keys("k")],
        vec![keys("jk")],
        vec![search("L30x"), abort()],
        vec![search("nowhere"), abort()],
        vec![mode(true), search("L30x"), mode(false), abort()],
        vec![("nav.forward", json!({})), ("nav.back", json!({}))],
    ];
    for between in between {
        for typed in ["l", "w", "$"] {
            let (_tmp, path) = temp_file("begins.txt", &text);
            let (mut windowed, _) = viewing(&path, size, false);
            let mut whole = oracle_viewing(&path, size);
            let mark = json!({"name": "a"});
            let mut steps = vec![
                ("mark.set", mark.clone()),
                ("view.cursor", line.clone()),
                mode(true),
                keys(typed),
                ("mark.jump", mark),
                ("nav.back", json!({})),
            ];
            steps.extend(between.iter().cloned());
            steps.push(mode(true));
            for (method, params) in steps {
                assert_eq!(
                    comparable(dispatch(&mut windowed, method, params.clone())),
                    comparable(oracle_dispatch(&mut whole, method, params.clone())),
                    "{typed}, {between:?}: {method} {params}"
                );
                assert_eq!(place(&mut windowed), oracle_place(&mut whole));
            }
            let _ = std::fs::remove_file(&path);
        }
    }
}
