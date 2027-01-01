//! The cursor's row of a directory listing is reversed (the
//! `cursor.entry` overlay), on a folder as on a file: a folder's name is
//! bold already, so the bold of `cursor.line` does not show there.
//!
//! The viewer is 40 columns by 12 rows: the breadcrumbs bar, ten rows of
//! the listing and the status line. The fixture is listed folders first:
//! `aa/`, `bb/`, `cc/`, `d.md`, `e.md`, and the dotfile `.dot`, hidden
//! until `dir.toggle_hidden`, before `aa/`.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_core::runtime::{Mouse, MouseButton};
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_theme::Theme;
use pathlamp_tui::view::render_screen;
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use ratatui::buffer::Cell;
use ratatui::style::Modifier;
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 40,
    height: 12,
};

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            mouse: Some(true),
            ..Overrides::default()
        },
    )
    .caps
}

fn tree() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-listing-row-")
        .tempdir()
        .unwrap();
    let root = tmp.path();
    for dir in ["aa", "bb", "cc"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
        std::fs::write(root.join(dir).join("in.md"), "x\n").unwrap();
    }
    for file in ["d.md", "e.md", ".dot"] {
        std::fs::write(root.join(file), "x\n").unwrap();
    }
    let root = std::fs::canonicalize(root).unwrap();
    (tmp, root)
}

fn dispatch(view: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(view, method, params).unwrap()
}

fn key(view: &mut EventLoop, notation: &str) {
    view.sender()
        .send(Event::Key(pathlamp_keymap::parse(notation).unwrap()))
        .unwrap();
    view.turn().unwrap();
}

fn client(size: Size, caps: Caps) -> EventLoop {
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    EventLoop::new(session, Client::new_virtual(caps), size)
}

fn listing_of(root: &Path) -> EventLoop {
    let mut view = client(SIZE, caps());
    ok(&mut view, "dir.open", json!({ "path": root }));
    view.draw().unwrap();
    view
}

fn listing() -> (EventLoop, tempfile::TempDir, PathBuf) {
    let (tmp, root) = tree();
    (listing_of(&root), tmp, root)
}

/// Puts the cursor on the row that shows `name`, in a listing that is not
/// scrolled: its first row of the screen is its first line.
fn stand_on(view: &mut EventLoop, name: &str) {
    let rows = rows(view);
    let y = rows.iter().skip(1).position(|row| text(row).contains(name));
    let line = y.unwrap_or_else(|| panic!("{name:?} is not drawn")) + 1;
    ok(view, "view.cursor", json!({ "line": line }));
}

/// A row of the screen, cell by cell.
type Row = Vec<Cell>;

fn rows(view: &mut EventLoop) -> Vec<Row> {
    view.draw().unwrap();
    let screen = render_screen(view.view_mut(), SIZE);
    (0..SIZE.height)
        .map(|y| {
            (0..SIZE.width)
                .map(|x| screen.buffer[(x, y)].clone())
                .collect()
        })
        .collect()
}

fn text(row: &Row) -> String {
    row.iter().map(Cell::symbol).collect()
}

/// The row that shows `name`, below the breadcrumbs bar.
fn row(view: &mut EventLoop, name: &str) -> Row {
    let rows = rows(view);
    let found = rows[1..].iter().find(|row| text(row).contains(name));
    found
        .unwrap_or_else(|| {
            panic!(
                "{name:?} is not drawn: {:#?}",
                rows.iter().map(text).collect::<Vec<_>>()
            )
        })
        .clone()
}

/// The cells of `name` on its row.
fn name_cells(view: &mut EventLoop, name: &str) -> Vec<Cell> {
    let row = row(view, name);
    let text = text(&row);
    let at = text[..text.find(name).unwrap()].chars().count();
    row[at..at + name.chars().count()].to_vec()
}

fn all(cells: &[Cell], modifier: Modifier) -> bool {
    cells.iter().all(|cell| cell.modifier.contains(modifier))
}

/// The text, trimmed, of each row between the breadcrumbs bar and the
/// status line that has a reversed cell.
fn reversed(view: &mut EventLoop) -> Vec<String> {
    let rows = rows(view);
    rows[1..rows.len() - 1]
        .iter()
        .filter(|row| {
            row.iter()
                .any(|cell| cell.modifier.contains(Modifier::REVERSED))
        })
        .map(|row| text(row).trim().to_owned())
        .collect()
}

/// `row` with every cell of `name` reversed and nothing else changed.
fn with_name_reversed(row: &Row, name: &str) -> Row {
    let text = text(row);
    let at = text[..text.find(name).unwrap()].chars().count();
    let mut row = row.clone();
    for cell in &mut row[at..at + name.chars().count()] {
        cell.modifier.insert(Modifier::REVERSED);
    }
    row
}

#[test]
fn arrow_down_from_a_folder_to_a_folder_moves_the_mark() {
    let (mut view, _tmp, _root) = listing();
    assert_eq!(reversed(&mut view), ["aa/"]);
    let unmarked = row(&mut view, "bb/");

    key(&mut view, "down");
    assert_eq!(reversed(&mut view), ["bb/"]);
    assert_eq!(row(&mut view, "bb/"), with_name_reversed(&unmarked, "bb/"));

    key(&mut view, "down");
    assert_eq!(reversed(&mut view), ["cc/"]);
    assert_eq!(row(&mut view, "bb/"), unmarked);
}

#[test]
fn the_mark_goes_from_a_folder_to_a_file_and_back() {
    let (mut view, _tmp, _root) = listing();
    ok(&mut view, "view.cursor", json!({"line": 3}));
    let file = row(&mut view, "d.md");

    key(&mut view, "down");
    assert_eq!(reversed(&mut view), ["d.md"]);
    assert_eq!(row(&mut view, "d.md"), with_name_reversed(&file, "d.md"));

    key(&mut view, "up");
    assert_eq!(reversed(&mut view), ["cc/"]);
    assert_eq!(row(&mut view, "d.md"), file);
}

#[test]
fn a_hidden_entry_and_an_unreadable_one_are_reversed_in_their_colour() {
    let (mut view, _tmp, root) = listing();
    ok(&mut view, "dir.toggle_hidden", json!({}));
    std::fs::remove_dir_all(root.join("bb")).unwrap();
    let _ = dispatch(&mut view, "dir.expand", json!({"path": root.join("bb")}));

    for name in [".dot", "bb/"] {
        stand_on(&mut view, "e.md");
        let unmarked = name_cells(&mut view, name);
        stand_on(&mut view, name);
        let marked = name_cells(&mut view, name);
        assert!(all(&marked, Modifier::REVERSED), "{name}: {marked:?}");
        assert_eq!(marked[0].fg, unmarked[0].fg, "{name}");
    }
}

#[test]
fn a_theme_sets_the_listing_row_with_cursor_entry() {
    let (mut view, _tmp, _root) = listing();
    let theme = Theme::from_toml("[classes.\"cursor.entry\"]\nunderline = \"single\"\n").unwrap();
    view.view_mut().set_theme(theme);
    let cells = name_cells(&mut view, "aa/");
    assert!(all(&cells, Modifier::UNDERLINED), "{cells:?}");
    assert!(reversed(&mut view).is_empty());
}

#[test]
fn a_theme_that_sets_only_cursor_line_keeps_the_reversed_row_of_its_base() {
    let (mut view, _tmp, _root) = listing();
    let theme = Theme::from_toml("[classes.\"cursor.line\"]\nitalic = true\n").unwrap();
    view.view_mut().set_theme(theme);
    let cells = name_cells(&mut view, "aa/");
    assert!(all(&cells, Modifier::REVERSED), "{cells:?}");
    assert!(!all(&cells, Modifier::ITALIC), "{cells:?}");
}

/// The path the viewer is at.
fn at(view: &mut EventLoop) -> String {
    let path = ok(view, "doc.info", json!({}))["path"].clone();
    path.as_str().unwrap().to_owned()
}

/// A listing longer than the screen, with the focus on `d.md`, chosen
/// with `tab`, and the wheel turned so that the cursor has been taken off
/// it: the one way to have them on two rows, as a motion ends the focus.
fn focus_left_behind() -> (EventLoop, tempfile::TempDir, PathBuf) {
    let (tmp, root) = tree();
    for n in 0..20 {
        std::fs::write(root.join(format!("f{n:02}.md")), "x\n").unwrap();
    }
    let mut view = listing_of(&root);
    for _ in 0..4 {
        key(&mut view, "tab");
    }
    assert_eq!(reversed(&mut view), ["d.md"]);
    view.sender()
        .send(Event::Mouse(Mouse::Wheel {
            down: true,
            col: 1,
            row: 3,
        }))
        .unwrap();
    view.turn().unwrap();
    assert_ne!(ok(&mut view, "view.cursor", json!({}))["line"], 4);
    (view, tmp, root)
}

#[test]
fn with_tab_on_another_entry_the_focus_is_the_one_reversed_row() {
    let (mut view, _tmp, root) = focus_left_behind();
    assert_eq!(reversed(&mut view), ["d.md"]);

    key(&mut view, "enter");
    assert_eq!(at(&mut view), root.join("d.md").to_str().unwrap());
}

#[test]
fn a_key_that_moves_the_cursor_ends_the_focus_and_takes_the_mark_along() {
    let (mut view, _tmp, _root) = listing();
    key(&mut view, "tab");
    assert_eq!(reversed(&mut view), ["aa/"]);
    key(&mut view, "down");
    assert_eq!(reversed(&mut view), ["bb/"]);
}

#[test]
fn in_the_cursor_mode_only_the_character_of_the_cursor_is_reversed() {
    let (mut view, _tmp, _root) = listing();
    key(&mut view, "down");
    key(&mut view, "v");
    assert_eq!(reversed(&mut view), ["bb/"]);
    let cells = name_cells(&mut view, "bb/");
    assert!(cells[0].modifier.contains(Modifier::REVERSED), "{cells:?}");
    assert!(!cells[1].modifier.contains(Modifier::REVERSED), "{cells:?}");
}

#[test]
fn with_a_selection_in_the_cursor_mode_only_the_selected_text_is_reversed() {
    let (mut view, _tmp, _root) = listing();
    key(&mut view, "v");
    key(&mut view, "v");
    key(&mut view, "j");
    assert_eq!(reversed(&mut view), ["aa/", "bb/"]);
    let cells = name_cells(&mut view, "bb/");
    assert!(!cells[2].modifier.contains(Modifier::REVERSED), "{cells:?}");
}

#[test]
fn with_a_pane_focused_the_listing_row_is_not_reversed() {
    let (mut view, _tmp, _root) = listing();
    ok(&mut view, "pane.toggle", json!({"name": "history"}));
    let focused = ok(&mut view, "pane.list", json!({}));
    assert_eq!(focused["focus"], "history", "{focused}");
    let cells = name_cells(&mut view, "aa/");
    assert!(!cells[0].modifier.contains(Modifier::REVERSED), "{cells:?}");
    assert!(all(&cells, Modifier::BOLD), "{cells:?}");
}

fn search(view: &mut EventLoop, pattern: &str) {
    key(view, "/");
    for c in pattern.chars() {
        key(view, &c.to_string());
    }
    key(view, "enter");
}

/// The columns of `name`'s cells that have `modifier`, counted from its
/// first.
fn marked(view: &mut EventLoop, name: &str, modifier: Modifier) -> Vec<usize> {
    let cells = name_cells(view, name);
    let cells = cells.iter().enumerate();
    cells
        .filter(|(_, cell)| cell.modifier.contains(modifier))
        .map(|(col, _)| col)
        .collect()
}

#[test]
fn a_match_on_the_cursor_row_is_underlined_and_the_others_are_as_before() {
    let (mut view, _tmp, _root) = listing();
    search(&mut view, "md");
    assert_eq!(marked(&mut view, "d.md", Modifier::REVERSED), [0, 1, 2, 3]);
    assert_eq!(marked(&mut view, "d.md", Modifier::UNDERLINED), [2, 3]);
    assert_eq!(marked(&mut view, "e.md", Modifier::REVERSED), [2, 3]);
    assert_eq!(marked(&mut view, "e.md", Modifier::UNDERLINED), [0usize; 0]);
}

#[test]
fn a_match_of_a_whole_name_on_the_cursor_row_is_seen() {
    let (mut view, _tmp, _root) = listing();
    search(&mut view, "cc/");
    assert_eq!(marked(&mut view, "cc/", Modifier::REVERSED), [0, 1, 2]);
    assert_eq!(marked(&mut view, "cc/", Modifier::UNDERLINED), [0, 1, 2]);
}

fn mouse(view: &mut EventLoop, event: Mouse) {
    view.sender().send(Event::Mouse(event)).unwrap();
    view.turn().unwrap();
}

/// Drags with the left button from the first character of the row that
/// shows `from` to the second of the row that shows `to`.
fn drag(view: &mut EventLoop, from: &str, to: &str) {
    let rows = rows(view);
    let cell = |name: &str, col: u16| {
        let y = rows.iter().skip(1).position(|row| text(row).contains(name));
        (col, u16::try_from(y.unwrap()).unwrap() + 2)
    };
    let (from, to) = (cell(from, 1), cell(to, 2));
    let button = MouseButton::Left;
    mouse(view, Mouse::Motion { button, from, to });
    mouse(view, Mouse::Drag { button, from, to });
}

fn selected(view: &mut EventLoop) -> String {
    let got = ok(view, "sel.get", json!({}));
    got["text"].as_str().unwrap().to_owned()
}

#[test]
fn a_selected_row_that_enter_opens_is_reversed_and_underlined() {
    let (mut view, _tmp, root) = listing();
    key(&mut view, "down");
    drag(&mut view, "bb/", "bb/");
    assert_eq!(selected(&mut view), "bb");
    assert_eq!(marked(&mut view, "bb/", Modifier::REVERSED), [0, 1]);
    assert_eq!(marked(&mut view, "bb/", Modifier::UNDERLINED), [0, 1, 2]);
    assert!(all(&name_cells(&mut view, "bb/"), Modifier::BOLD));
    assert_eq!(marked(&mut view, "aa/", Modifier::UNDERLINED), [0usize; 0]);

    key(&mut view, "enter");
    assert_eq!(at(&mut view), root.join("bb").to_str().unwrap());
}

/// A drag leaves the cursor, and so what `enter` opens, where it was.
#[test]
fn a_drag_over_another_row_leaves_the_underline_on_the_cursor_row() {
    let (mut view, _tmp, root) = listing();
    drag(&mut view, "bb/", "bb/");
    assert_eq!(reversed(&mut view), ["bb/"], "the selection");
    assert_eq!(marked(&mut view, "aa/", Modifier::UNDERLINED), [0, 1, 2]);
    assert_eq!(marked(&mut view, "bb/", Modifier::UNDERLINED), [0usize; 0]);

    key(&mut view, "enter");
    assert_eq!(at(&mut view), root.join("aa").to_str().unwrap());
}

fn wheel(view: &mut EventLoop) {
    mouse(
        view,
        Mouse::Wheel {
            down: true,
            col: 1,
            row: 3,
        },
    );
}

fn long_tree() -> (tempfile::TempDir, PathBuf) {
    let (tmp, root) = tree();
    for n in 0..20 {
        std::fs::write(root.join(format!("f{n:02}.md")), "x\n").unwrap();
    }
    (tmp, root)
}

/// The wheel leaves the selection behind and takes the view's cursor
/// along, but `enter` goes back to the selection's end first: the row the
/// cursor is drawn on is not the one it opens.
#[test]
fn after_the_wheel_with_a_selection_the_cursor_row_is_not_underlined() {
    let (_tmp, root) = long_tree();
    let mut view = listing_of(&root);
    drag(&mut view, "aa/", "bb/");
    wheel(&mut view);
    assert_eq!(selected(&mut view), "aa/\nbb");
    assert_eq!(ok(&mut view, "view.cursor", json!({}))["line"], 4);
    assert_eq!(reversed(&mut view), ["bb/"], "the selection");
    assert_eq!(marked(&mut view, "d.md", Modifier::UNDERLINED), [0usize; 0]);

    key(&mut view, "enter");
    assert_eq!(at(&mut view), root.join("bb").to_str().unwrap());
}

#[test]
fn with_a_selection_and_the_focus_on_another_row_no_row_is_underlined() {
    let (_tmp, root) = long_tree();
    let mut view = listing_of(&root);
    drag(&mut view, "aa/", "bb/");
    for _ in 0..3 {
        key(&mut view, "tab");
    }
    wheel(&mut view);
    let rows = rows(&mut view);
    let underlined = rows[1..rows.len() - 1]
        .iter()
        .flatten()
        .any(|cell| cell.modifier.contains(Modifier::UNDERLINED));
    assert!(
        !underlined,
        "{:#?}",
        rows.iter().map(text).collect::<Vec<_>>()
    );

    key(&mut view, "enter");
    assert_eq!(at(&mut view), root.join("cc").to_str().unwrap());
}

/// A viewer on `d.md` with the directory pane open and focused, the
/// cursor on `aa/`.
fn pane() -> (EventLoop, tempfile::TempDir, PathBuf) {
    let (tmp, root) = tree();
    let mut view = client(SIZE, caps());
    view.open(root.join("d.md").to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 1}),
    );
    (view, tmp, root)
}

/// The pane's part of the row that shows `name`: all but its divider.
fn pane_row(view: &mut EventLoop, name: &str) -> Row {
    let row = row(view, name);
    let divider = row.iter().position(|cell| cell.symbol() == "│");
    row[..divider.expect("the pane has a divider")].to_vec()
}

#[test]
fn the_row_of_the_directory_pane_is_reversed_whole() {
    let (mut view, _tmp, _root) = pane();
    assert!(all(&pane_row(&mut view, "aa/"), Modifier::REVERSED));
    let unmarked = pane_row(&mut view, "bb/");
    assert!(
        !unmarked
            .iter()
            .any(|c| c.modifier.contains(Modifier::REVERSED))
    );

    key(&mut view, "down");
    assert!(all(&pane_row(&mut view, "bb/"), Modifier::REVERSED));
    // The pane's title, reversed as it has the focus, and the row.
    assert_eq!(reversed(&mut view).len(), 2);
}

#[test]
fn the_directory_pane_without_the_focus_has_no_reversed_row() {
    let (mut view, _tmp, _root) = pane();
    ok(&mut view, "pane.focus", json!({"name": "document"}));
    assert_eq!(reversed(&mut view), [""; 0]);
    assert!(all(&name_cells(&mut view, "aa/"), Modifier::BOLD));
}

#[test]
fn a_theme_sets_the_row_of_the_directory_pane_with_cursor_entry() {
    let (mut view, _tmp, _root) = pane();
    let theme = Theme::from_toml("[classes.\"cursor.entry\"]\nunderline = \"single\"\n").unwrap();
    view.view_mut().set_theme(theme);
    assert!(all(&pane_row(&mut view, "aa/"), Modifier::UNDERLINED));
    // Of the pane only its title is reversed.
    assert_eq!(reversed(&mut view).len(), 1);
}

#[test]
fn without_colours_the_row_is_still_reversed() {
    let (_tmp, root) = tree();
    let no_colour = detect(
        &|name| (name == "NO_COLOR").then(|| "1".into()),
        &Overrides::default(),
    )
    .caps;
    let mut view = client(SIZE, no_colour);
    ok(&mut view, "dir.open", json!({ "path": root }));
    view.draw().unwrap();
    let front = view.front_end();
    let style = |y| front.style_at(0, y).unwrap();
    assert!(style(1).reverse && style(1).fg.is_none(), "{:?}", style(1));
    assert!(!style(2).reverse);
}

/// A name wider than the screen.
const LONG: &str = "a-name-that-is-a-good-deal-wider-than-the-screen-is.md";

#[test]
fn a_name_that_is_cut_or_wrapped_has_the_mark() {
    let (_tmp, root) = tree();
    std::fs::write(root.join(LONG), "x\n").unwrap();
    let mut view = listing_of(&root);
    ok(&mut view, "view.cursor", json!({"line": 4}));
    for _ in 0..2 {
        let marked = reversed(&mut view);
        assert_eq!(marked.len(), 1, "{marked:?}");
        assert!(marked[0].starts_with("a-name-that"), "{marked:?}");
        ok(&mut view, "view.wrap", json!({}));
    }
}

#[test]
fn an_empty_listing_has_nothing_reversed() {
    let tmp = tempfile::tempdir().unwrap();
    let mut view = listing_of(&std::fs::canonicalize(tmp.path()).unwrap());
    assert_eq!(reversed(&mut view), [""; 0]);
}

#[test]
fn an_ordinary_document_the_outline_and_the_history_are_not_reversed_on_the_cursor_row() {
    let (tmp, root) = tree();
    let file = root.join("doc.md");
    std::fs::write(&file, "# One\n\ntext\n\n# Two\n").unwrap();
    let mut view = client(SIZE, caps());
    view.open(file.to_str().unwrap(), Glyphs::Unicode).unwrap();
    assert_eq!(reversed(&mut view), [""; 0]);
    assert!(all(&name_cells(&mut view, "One"), Modifier::BOLD));

    for pane in ["toc", "history"] {
        ok(&mut view, "pane.toggle", json!({ "name": pane }));
        // Of the pane only its title is reversed.
        let marked = reversed(&mut view);
        assert_eq!(marked.len(), 1, "{pane}: {marked:?}");
        ok(&mut view, "pane.toggle", json!({ "name": pane }));
    }
    drop(tmp);
}

#[test]
fn a_listing_made_anew_after_the_wheel_has_a_reversed_row_again() {
    let (_tmp, root) = long_tree();
    let mut view = listing_of(&root);
    drag(&mut view, "aa/", "bb/");
    wheel(&mut view);
    ok(&mut view, "dir.toggle_hidden", json!({}));
    assert!(
        dispatch(&mut view, "sel.get", json!({})).is_err(),
        "the selection is gone"
    );
    let marked = reversed(&mut view);
    assert_eq!(marked.len(), 1, "{marked:?}");

    key(&mut view, "enter");
    let opened = at(&mut view);
    assert!(
        opened.ends_with(marked[0].trim_end_matches('/')),
        "{opened}"
    );
}

#[test]
fn with_link_hints_the_label_on_the_cursor_row_is_told_from_the_name() {
    let (mut view, _tmp, _root) = listing();
    ok(&mut view, "hints.show", json!({}));
    let reversed: Vec<usize> = rows(&mut view)[1]
        .iter()
        .enumerate()
        .filter(|(_, cell)| cell.modifier.contains(Modifier::REVERSED))
        .map(|(col, _)| col)
        .collect();
    assert_eq!(reversed, [0], "the label alone");
}

#[test]
fn a_file_underlined_for_a_selection_elsewhere_is_bold_too() {
    let (mut view, _tmp, _root) = listing();
    ok(&mut view, "view.cursor", json!({"line": 4}));
    drag(&mut view, "bb/", "bb/");
    assert!(all(&name_cells(&mut view, "d.md"), Modifier::UNDERLINED));
    assert!(all(&name_cells(&mut view, "d.md"), Modifier::BOLD));
}

#[test]
fn a_match_on_a_row_the_theme_does_not_reverse_is_drawn_as_on_other_rows() {
    let (mut view, _tmp, _root) = listing();
    let theme = Theme::from_toml("[classes.\"cursor.entry\"]\nfg = \"red\"\n").unwrap();
    view.view_mut().set_theme(theme);
    search(&mut view, "md");
    for name in ["d.md", "e.md"] {
        assert_eq!(marked(&mut view, name, Modifier::REVERSED), [2, 3]);
        assert_eq!(marked(&mut view, name, Modifier::UNDERLINED), [0usize; 0]);
    }
}

#[test]
fn with_tab_on_the_cursor_row_a_match_there_is_underlined() {
    let (mut view, _tmp, _root) = listing();
    search(&mut view, "md");
    for _ in 0..4 {
        key(&mut view, "tab");
    }
    assert_eq!(reversed(&mut view), ["d.md", "e.md"]);
    assert_eq!(marked(&mut view, "d.md", Modifier::REVERSED), [0, 1, 2, 3]);
    assert_eq!(marked(&mut view, "d.md", Modifier::UNDERLINED), [2, 3]);
}
