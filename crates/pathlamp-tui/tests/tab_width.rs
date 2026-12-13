//! Tab stops on the virtual client: a document is drawn at the tab
//! width its `.editorconfig` gave it, else at the option `tabs.width`,
//! read at start and on every change; and what follows from the layout
//! follows the tab stops too: the column cursor, the selection, the
//! search marks, the horizontal scroll and the line-number gutter.
//!
//! The files hold [`TEXT`] in a tree whose `.editorconfig` is the root
//! and gives `two.go` a width of 2 and `eight.go` one of 8; `plain.go`
//! has none. Cells are 1-based `(column, row)`; the document starts on
//! row 2.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::*;
use mouse_select_common::*;
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use proptest::prelude::*;
use serde_json::json;

const TEXT: &str = "\tab\tcd\nxy\tz\n\t\tdeep\n";

const W: u16 = 40;
const H: u16 = 8;

/// A fresh tree with the three files and the `.editorconfig`.
fn tree() -> tempfile::TempDir {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-tab-width-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    std::fs::write(
        dir.join(".editorconfig"),
        "root = true\n[two.go]\ntab_width = 2\n[eight.go]\ntab_width = 8\n",
    )
    .unwrap();
    for name in ["two.go", "eight.go", "plain.go"] {
        std::fs::write(dir.join(name), TEXT).unwrap();
    }
    tmp
}

fn viewing(name: &str) -> (EventLoop, tempfile::TempDir) {
    let tmp = tree();
    (selecting_path(&tmp.path().join(name), W, H), tmp)
}

/// The first three document rows.
fn rows(view: &mut EventLoop) -> Vec<String> {
    screen(view)[1..4].to_vec()
}

fn set_width(view: &mut EventLoop, width: u64) {
    ok(
        view,
        "config.set",
        json!({"name": "tabs.width", "value": width}),
    );
}

fn lit(view: &EventLoop) -> Vec<Cell> {
    highlight(view, W, H)
}

const AT_2: [&str; 3] = ["  ab  cd", "xy  z", "    deep"];
const AT_4: [&str; 3] = ["    ab  cd", "xy  z", "        deep"];
const AT_8: [&str; 3] = ["        ab      cd", "xy      z", "                deep"];

#[test]
fn a_document_is_drawn_at_the_tab_width_its_editorconfig_gives_it() {
    assert_eq!(rows(&mut viewing("two.go").0), AT_2);
    assert_eq!(rows(&mut viewing("eight.go").0), AT_8);
    assert_eq!(rows(&mut viewing("plain.go").0), AT_4);
}

#[test]
fn the_option_is_read_when_the_view_starts() {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session
        .dispatch("config.set", json!({"name": "tabs.width", "value": 8}))
        .unwrap();
    let size = Size {
        width: W,
        height: H,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps(false)), size);
    let tmp = tree();
    view.open(
        tmp.path().join("plain.go").to_str().unwrap(),
        Glyphs::Unicode,
    )
    .unwrap();
    view.draw().unwrap();
    assert_eq!(rows(&mut view), AT_8);
}

#[test]
fn config_set_lays_the_view_out_again_on_the_same_line() {
    let (mut view, _tmp) = viewing("plain.go");
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 3}),
    );
    set_width(&mut view, 8);
    assert_eq!(rows(&mut view), AT_8);
    assert_eq!(cursor(&mut view), 3, "the cursor stays on its source line");
    set_width(&mut view, 2);
    assert_eq!(rows(&mut view), AT_2);
    set_width(&mut view, 4);
    assert_eq!(rows(&mut view), AT_4);
}

#[test]
fn the_option_does_not_move_a_document_that_has_its_own_width() {
    let (mut view, _tmp) = viewing("two.go");
    set_width(&mut view, 8);
    assert_eq!(rows(&mut view), AT_2);
    let other_tree = tree();
    let other = other_tree.path().join("plain.go");
    ok(&mut view, "nav.goto", json!({"path": other}));
    assert_eq!(rows(&mut view), AT_8, "the next document has none");
    ok(&mut view, "nav.back", json!({}));
    assert_eq!(rows(&mut view), AT_2);
}

#[test]
fn a_config_file_is_read_at_start_and_again_by_config_reload() {
    use pathlamp_core::config_files::{ConfigSpec, load};
    let dir = tree();
    let file = dir.path().join("config.toml");
    std::fs::write(&file, "tabs.width = 8\n").unwrap();
    let config = load(ConfigSpec {
        file: Some(file.clone()),
        ..ConfigSpec::default()
    });
    let session = Session::with_config(&[pathlamp_tui::register], config);
    let size = Size {
        width: W,
        height: H,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps(false)), size);
    view.open(
        dir.path().join("plain.go").to_str().unwrap(),
        Glyphs::Unicode,
    )
    .unwrap();
    view.draw().unwrap();
    assert_eq!(rows(&mut view), AT_8);
    std::fs::write(&file, "tabs.width = 2\n").unwrap();
    ok(&mut view, "config.reload", json!({}));
    assert_eq!(rows(&mut view), AT_2);
}

#[test]
fn the_column_cursor_covers_a_tab_from_its_column_to_the_next_stop() {
    let (mut view, _tmp) = viewing("eight.go");
    assert_eq!(place(&mut view, 1, 4), (1, 4));
    assert_eq!(lit(&view), (11..=16).map(|x| (x, 2)).collect::<Vec<_>>());
    assert_eq!(next(&mut view, "char"), (1, 5));
    assert_eq!(lit(&view), [(17, 2)]);
    assert_eq!(place(&mut view, 1, 1), (1, 1));
    assert_eq!(lit(&view), (1..=8).map(|x| (x, 2)).collect::<Vec<_>>());
    assert_eq!(next(&mut view, "word"), (1, 2));
    assert_eq!(lit(&view), [(9, 2)]);

    let (mut view, _tmp) = viewing("two.go");
    assert_eq!(place(&mut view, 1, 4), (1, 4));
    assert_eq!(lit(&view), [(5, 2), (6, 2)]);
    assert_eq!(next(&mut view, "char"), (1, 5));
    assert_eq!(lit(&view), [(7, 2)]);
}

#[test]
fn the_column_cursor_keeps_its_character_when_the_width_changes() {
    let (mut view, _tmp) = viewing("plain.go");
    assert_eq!(place(&mut view, 1, 5), (1, 5));
    assert_eq!(lit(&view), [(9, 2)]);
    set_width(&mut view, 8);
    assert_eq!(here(&mut view), (1, 5));
    assert_eq!(lit(&view), [(17, 2)]);
    set_width(&mut view, 2);
    assert_eq!(lit(&view), [(7, 2)]);
}

#[test]
fn a_drag_across_a_tab_selects_the_source_under_the_cells() {
    for (name, b, c) in [("eight.go", 10, 17), ("two.go", 4, 7)] {
        let (mut view, _tmp) = viewing(name);
        assert_eq!(cell_of(&mut view, "b", 0), (b, 2), "{name}");
        assert_eq!(cell_of(&mut view, "cd", 0), (c, 2), "{name}");
        drag(&mut view, (b, 2), (c, 2));
        assert_eq!(selected(&mut view).as_deref(), Some("b\tc"), "{name}");
        assert_eq!(sel_range(&mut view), Some((2, 5)), "{name}");
        assert_eq!(
            lit(&view),
            (b..=c).map(|x| (x, 2)).collect::<Vec<_>>(),
            "{name}"
        );
    }
    let (mut view, _tmp) = viewing("eight.go");
    drag(&mut view, (12, 2), (15, 2));
    assert_eq!(selected(&mut view).as_deref(), Some("\t"));
    assert_eq!(sel_range(&mut view), Some((3, 4)));
}

#[test]
fn a_search_mark_is_on_the_cells_the_match_is_drawn_in() {
    let (mut view, _tmp) = viewing("eight.go");
    ok(&mut view, "search.start", json!({"pattern": "cd"}));
    assert_eq!(lit(&view), [(17, 2), (18, 2)]);
    let (mut view, _tmp) = viewing("two.go");
    ok(&mut view, "search.start", json!({"pattern": "deep"}));
    assert_eq!(lit(&view), (5..=8).map(|x| (x, 4)).collect::<Vec<_>>());
}

#[test]
fn the_view_scrolls_sideways_as_far_as_the_tabs_make_the_lines_wide() {
    let narrow = |name: &str| {
        let tmp = tree();
        (selecting_path(&tmp.path().join(name), 12, H), tmp)
    };
    let (mut view, _tmp) = narrow("eight.go");
    let moved = ok(&mut view, "view.hscroll", json!({"count": 100}));
    assert_eq!(moved["offset"], 8, "the widest row is 20 columns");
    // Only the rows wider than the view scroll: the second one fits.
    assert_eq!(rows(&mut view), ["ab      cd", "xy      z", "        deep"]);
    let (mut view, _tmp) = narrow("two.go");
    let moved = ok(&mut view, "view.hscroll", json!({"count": 100}));
    assert_eq!(moved["offset"], 0, "the widest row is 8 columns");
    assert_eq!(rows(&mut view), AT_2);
}

#[test]
fn the_tab_stops_are_counted_from_the_text_not_from_the_gutter() {
    let (mut view, _tmp) = viewing("eight.go");
    toggle(&mut view, "view.line_numbers");
    assert_eq!(
        rows(&mut view),
        [
            "1         ab      cd",
            "2 xy      z",
            "3                 deep"
        ]
    );
    let (mut view, _tmp) = viewing("two.go");
    toggle(&mut view, "view.line_numbers");
    assert_eq!(rows(&mut view), ["1   ab  cd", "2 xy  z", "3     deep"]);
}

#[test]
fn the_record_view_of_a_table_row_has_the_tab_stops_of_the_table() {
    let table = "| name | note |\n|---|---|\n| x | a\tb |\n";
    let (mut view, _tmp) = selecting(table, "t.md", W, H);
    set_width(&mut view, 8);
    assert_eq!(screen(&mut view)[3], " x    │ a       b");
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 3}),
    );
    let record = ok(&mut view, "view.record", json!({"enabled": true}));
    assert_eq!(record["row"], 1);
    assert_eq!(screen(&mut view)[1..3], ["name │ x", "note │ a       b"]);
}

/// `line` with its tabs expanded to stops every `width` columns.
fn expanded(line: &str, width: usize) -> String {
    let mut out = String::new();
    for c in line.chars() {
        if c == '\t' {
            let to = (out.len() / width + 1) * width;
            out.extend(std::iter::repeat_n(' ', to - out.len()));
        } else {
            out.push(c);
        }
    }
    out
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// At every width of the option, each row is its line with the tabs
    /// expanded, and a click on a drawn character puts the column
    /// cursor on that character of the source.
    #[test]
    fn every_width_draws_the_expanded_line_and_maps_its_cells_back(
        width in 1usize..=16,
        line in "[a-c\t]{0,6}[a-c]",
        at in any::<prop::sample::Index>(),
    ) {
        let text = format!("{line}\nend\n");
        let (mut view, _tmp) = selecting(&text, "prop.txt", 200, 6);
        set_width(&mut view, width as u64);
        let drawn = expanded(&line, width);
        prop_assert_eq!(&screen(&mut view)[1], &drawn);
        let letters: Vec<usize> = line.char_indices().filter(|(_, c)| *c != '\t').map(|(i, _)| i).collect();
        let index = letters[at.index(letters.len())];
        let cell = expanded(&line[..index], width).len() + 1;
        column_on(&mut view);
        click(&mut view, u16::try_from(cell).unwrap(), 2);
        prop_assert_eq!(here(&mut view), (1, index + 1));
    }
}
