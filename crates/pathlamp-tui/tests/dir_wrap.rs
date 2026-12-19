//! Wrapping the directory pane (tui 12, dir-wrap): `view.wrap` (`W`)
//! with the pane focused wraps the directory document's long names
//! instead of cutting them in the middle, the wrapped rows hanging
//! under the name's first column (not under the marker or the fold
//! arrow); again cuts them. The cursor still moves by entry, `enter`
//! opens the entry under it, and a click on a wrapped row is a click on
//! its entry. A fresh directory document starts cut whatever the option
//! `view.wrap` says (`docs/command-signatures.md`, `view.wrap`).
//!
//! The viewer is 80 columns by 15 rows; the pane takes the first 32
//! columns, 31 of them for the listing, below its title row. The
//! fixture's root lists `alpha/` (holding a long name of its own),
//! `a.txt`, `b.txt`, the parser/printer pair (35 and 36 columns, wider
//! than the 28 a name at the top level has) and `z.txt`.

mod mouse_common;

use std::path::{Path, PathBuf};

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 80,
    height: 15,
};

/// The columns of the pane's listing.
const ROOM: usize = 31;

/// The column a name at the top level starts at: the marker and the two
/// of the fold glyph (or the blanks of a file) before it.
const TOP_LEVEL: usize = 3;

const PARSER: &str = "very-long-module-name-for-parser.rs";
const PRINTER: &str = "very-long-module-name-for-printer.rs";
const NESTED: &str = "another-quite-long-nested-file.txt";

/// The source line of each entry of the root listing, `alpha/` closed.
const A_TXT: u64 = 2;
const B_TXT: u64 = 3;
const PARSER_LINE: u64 = 4;
const PRINTER_LINE: u64 = 5;

/// A fresh copy of the fixture tree; its root, canonical.
fn tree() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-dir-wrap-")
        .tempdir()
        .unwrap();
    let root = tmp.path();
    std::fs::create_dir_all(root.join("alpha")).unwrap();
    std::fs::write(root.join("alpha").join(NESTED), "nested\n").unwrap();
    std::fs::write(root.join("a.txt"), "The file a.\n").unwrap();
    std::fs::write(root.join("b.txt"), "The file b.\n").unwrap();
    std::fs::write(root.join(PARSER), "the parser\n").unwrap();
    std::fs::write(root.join(PRINTER), "the printer\n").unwrap();
    std::fs::write(root.join("z.txt"), "The file z.\n").unwrap();
    let root = std::fs::canonicalize(root).unwrap();
    (tmp, root)
}

fn path_of(path: &Path) -> String {
    path.to_str().unwrap().to_owned()
}

/// The viewer on `a.txt` with the directory pane open and focused: the
/// cursor on `a.txt`. Mouse reporting on.
fn pane(root: &Path) -> EventLoop {
    let mut view = viewing_path(&root.join("a.txt"), SIZE, true);
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    assert_eq!(focus(&mut view), "dir");
    assert_eq!(cursor(&mut view), A_TXT);
    view
}

fn wrap(view: &mut EventLoop) -> Value {
    ok(view, "view.wrap", json!({}))
}

/// Feeds `keys` and returns the commands they ran.
fn feed(view: &mut EventLoop, keys: &str) -> Vec<String> {
    let result = ok(view, "keys.feed", json!({ "keys": keys }));
    result["dispatched"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["command"].as_str().unwrap().to_owned())
        .collect()
}

/// The pane's listing as drawn: the rows below the breadcrumbs bar and
/// the pane's title, each its first [`ROOM`] columns with the trailing
/// blanks trimmed.
fn rows(view: &mut EventLoop) -> Vec<String> {
    screen(view)
        .iter()
        .skip(2)
        .take(12)
        .map(|row| {
            let row: String = row.chars().take(ROOM).collect();
            row.trim_end().to_owned()
        })
        .collect()
}

/// What `row` shows from column `column` on.
fn from(row: &str, column: usize) -> String {
    row.chars().skip(column).collect()
}

/// Where `name` is drawn wrapped: the index of its first row in `rows`
/// and how many rows it takes (two or more). The first row has the name's
/// start at `column`; each following row is blank up to `column` (no
/// marker, no fold glyph) and goes on with the name exactly there; the
/// pieces joined are the whole name.
fn wrapped(rows: &[String], name: &str, column: usize) -> (usize, usize) {
    for (at, row) in rows.iter().enumerate() {
        let head = from(row, column);
        if head.is_empty() || head.starts_with(' ') || head == name || !name.starts_with(&head) {
            continue;
        }
        let mut joined = head;
        let mut next = at + 1;
        while joined.len() < name.len() && next < rows.len() {
            let lead: String = rows[next].chars().take(column).collect();
            let part = from(&rows[next], column);
            if !lead.trim().is_empty() || part.is_empty() || part.starts_with(' ') {
                break;
            }
            joined.push_str(&part);
            next += 1;
        }
        if joined == name {
            return (at, next - at);
        }
    }
    panic!("{name:?} is not wrapped with its rows hanging at column {column}: {rows:#?}");
}

/// The row that draws `name` cut in the middle: a single row with `…`.
fn cut(rows: &[String], name: &str) -> usize {
    let tail = name.rsplit('-').next().unwrap();
    let found: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.contains('…') && row.ends_with(tail))
        .map(|(at, _)| at)
        .collect();
    assert_eq!(found.len(), 1, "{name:?} cut on one row: {rows:#?}");
    found[0]
}

/// The rows that carry the cursor's marker.
fn marked(rows: &[String]) -> Vec<usize> {
    rows.iter()
        .enumerate()
        .filter(|(_, row)| row.starts_with('>'))
        .map(|(at, _)| at)
        .collect()
}

/// The parser and the printer each on one row, cut, one after the
/// other with no row to spare.
fn assert_cut(rows: &[String]) {
    let parser = cut(rows, PARSER);
    let printer = cut(rows, PRINTER);
    assert_eq!(printer, parser + 1, "one row an entry: {rows:#?}");
    assert!(
        rows[parser - 1].contains("b.txt"),
        "b.txt right above the parser: {rows:#?}"
    );
}

// ----- AC1: view.wrap wraps the pane, and again cuts it

#[test]
fn view_wrap_in_the_pane_wraps_the_whole_directory_document() {
    let (_tmp, root) = tree();
    let mut view = pane(&root);

    let result = wrap(&mut view);

    assert_eq!(result["kind"], "document", "{result}");
    assert_eq!(result["enabled"], true, "{result}");
    assert!(result.get("block").is_none(), "{result}");
}

#[test]
fn a_wrapped_pane_shows_a_long_name_on_two_rows_hanging_under_the_name() {
    let (_tmp, root) = tree();
    let mut view = pane(&root);
    assert_cut(&rows(&mut view));

    wrap(&mut view);

    let shown = rows(&mut view);
    let (parser, parser_rows) = wrapped(&shown, PARSER, TOP_LEVEL);
    let (printer, printer_rows) = wrapped(&shown, PRINTER, TOP_LEVEL);
    assert!(parser_rows >= 2 && printer_rows >= 2, "{shown:#?}");
    assert_eq!(
        printer,
        parser + parser_rows,
        "the printer right after the parser's rows: {shown:#?}"
    );
    assert!(
        shown[parser - 1].contains("b.txt"),
        "a short name is one row: {shown:#?}"
    );
    assert!(
        shown[printer + printer_rows].contains("z.txt"),
        "the next entry right after the printer's rows: {shown:#?}"
    );
    assert!(
        shown.iter().all(|row| !row.contains('…')),
        "nothing cut: {shown:#?}"
    );
}

#[test]
fn a_wrapped_name_a_level_down_hangs_under_its_own_first_column() {
    let (_tmp, root) = tree();
    let mut view = pane(&root);
    ok(
        &mut view,
        "dir.expand",
        json!({"path": path_of(&root.join("alpha"))}),
    );

    wrap(&mut view);

    let shown = rows(&mut view);
    let (at, taken) = wrapped(&shown, NESTED, TOP_LEVEL + 2);
    assert!(taken >= 2, "{shown:#?}");
    assert!(shown[at - 1].contains("alpha/"), "{shown:#?}");
}

#[test]
fn view_wrap_again_cuts_the_names_in_the_middle() {
    let (_tmp, root) = tree();
    let mut view = pane(&root);
    wrap(&mut view);
    wrapped(&rows(&mut view), PARSER, TOP_LEVEL);

    let result = wrap(&mut view);

    assert_eq!(result["kind"], "document", "{result}");
    assert_eq!(result["enabled"], false, "{result}");
    assert_cut(&rows(&mut view));
}

// ----- AC2: the cursor moves by entry; enter opens the entry under it

#[test]
fn in_a_wrapped_pane_j_and_k_move_by_entry_and_the_marker_is_on_the_first_row() {
    let (_tmp, root) = tree();
    let mut view = pane(&root);
    wrap(&mut view);
    let shown = rows(&mut view);
    let (parser, _) = wrapped(&shown, PARSER, TOP_LEVEL);
    let (printer, _) = wrapped(&shown, PRINTER, TOP_LEVEL);

    feed(&mut view, "j");
    assert_eq!(cursor(&mut view), B_TXT);
    feed(&mut view, "j");
    assert_eq!(cursor(&mut view), PARSER_LINE);
    assert_eq!(
        marked(&rows(&mut view)),
        [parser],
        "the marker on the parser's first row only"
    );

    feed(&mut view, "j");
    assert_eq!(
        cursor(&mut view),
        PRINTER_LINE,
        "one j from a wrapped entry is the next entry"
    );
    assert_eq!(marked(&rows(&mut view)), [printer]);

    feed(&mut view, "k");
    assert_eq!(cursor(&mut view), PARSER_LINE, "and one k back");
    assert_eq!(marked(&rows(&mut view)), [parser]);
}

#[test]
fn view_down_from_a_wrapped_entry_lands_on_the_next_entry() {
    let (_tmp, root) = tree();
    let mut view = pane(&root);
    wrap(&mut view);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": PARSER_LINE}),
    );

    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 1}),
    );

    assert_eq!(cursor(&mut view), PRINTER_LINE);
}

#[test]
fn enter_in_a_wrapped_pane_opens_the_entry_under_the_cursor() {
    let (_tmp, root) = tree();
    let mut view = pane(&root);
    wrap(&mut view);
    feed(&mut view, "j");
    feed(&mut view, "j");
    feed(&mut view, "j");
    assert_eq!(cursor(&mut view), PRINTER_LINE);

    feed(&mut view, "enter");

    assert_eq!(current(&mut view), PRINTER);
    assert_eq!(focus(&mut view), "document");
}

#[test]
fn a_click_on_a_wrapped_row_selects_its_entry() {
    let (_tmp, root) = tree();
    let mut view = pane(&root);
    wrap(&mut view);
    let shown = rows(&mut view);
    let (parser, taken) = wrapped(&shown, PARSER, TOP_LEVEL);
    // The last of the parser's rows, 1-based on the screen: the pane's
    // listing starts on the third row.
    let row = u16::try_from(parser + taken - 1 + 3).unwrap();
    let col = u16::try_from(TOP_LEVEL + 2).unwrap();

    click(&mut view, col, row);

    assert_eq!(
        (focus(&mut view), cursor(&mut view)),
        ("dir".into(), PARSER_LINE)
    );
    assert_eq!(marked(&rows(&mut view)), [parser]);
}

// ----- AC3: a fresh directory starts cut; two toggles cut it again

#[test]
fn a_fresh_directory_is_cut_with_view_wrap_true_and_cut_again_after_two_toggles() {
    let (_tmp, root) = tree();
    let mut view = viewing_path(&root.join("a.txt"), SIZE, true);
    ok(
        &mut view,
        "config.set",
        json!({"name": "view.wrap", "value": true}),
    );
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    assert_cut(&rows(&mut view));

    assert_eq!(feed(&mut view, "W"), ["view.wrap"]);
    assert_eq!(feed(&mut view, "W"), ["view.wrap"]);

    assert_cut(&rows(&mut view));
    assert_eq!(cursor(&mut view), A_TXT, "the cursor stays on its entry");
}

// ----- the bottom of a pane whose last entry wraps

/// The bottom puts the cursor on the last row of the last entry. It is
/// the entry that is current, so a step down goes nowhere: the screen
/// stays, also when the pane is too low to show every entry.
#[test]
fn a_step_down_at_the_bottom_of_a_wrapped_pane_leaves_the_screen() {
    let (_tmp, root) = tree();
    std::fs::remove_file(root.join("z.txt")).unwrap();
    std::fs::rename(
        root.join(PRINTER),
        root.join(format!("{}.rs", "very-long-name-".repeat(9))),
    )
    .unwrap();
    for keys in ["end", "G"] {
        let mut view = pane(&root);
        ok(&mut view, "view.resize", json!({"width": 80, "height": 9}));
        wrap(&mut view);
        feed(&mut view, keys);
        let before = (top(&mut view), cursor(&mut view), rows(&mut view));
        assert!(before.0 > 0, "{before:?}");
        assert_eq!(before.1, PRINTER_LINE, "{keys}: {before:?}");
        for step in 0..2 {
            feed(&mut view, "j");
            let after = (top(&mut view), cursor(&mut view), rows(&mut view));
            assert_eq!(after, before, "{keys}, step {step}");
        }
    }
}
