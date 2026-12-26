//! An entry of a list is its whole row, also when the line it shows is
//! empty: the first text column of such a row is the entry's link, to
//! follow, to step to, to click, to take a hint and to copy.

mod empty_entry_common;
mod mouse_common;
mod mouse_select_common;

use empty_entry_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

/// Three empty lines: a list with no text in any entry.
const ALL_EMPTY: &str = "\n\n\n";

/// Empty entries (1, 3 and 5) before, between and after two entries of
/// three rows each at [`WIDTH`].
fn long_and_empty(wrap: bool) -> (EventLoop, tempfile::TempDir) {
    let long = "a".repeat(90);
    let text = format!("\n{long}\n\n{long}\n\n");
    let (mut view, dir) = filtered(&text, FILTER, WIDTH, HEIGHT);
    ok(
        &mut view,
        "config.set",
        json!({ "name": "view.wrap", "value": wrap }),
    );
    view.draw().unwrap();
    (view, dir)
}

// ----- enter, tab, shift-tab and copying the target

#[test]
fn enter_on_an_empty_row_opens_the_file_at_that_line() {
    for entry in EMPTY {
        let (mut view, _dir) = list();
        go(&mut view, entry);
        key(&mut view, "enter");
        assert_eq!(at(&mut view), in_file(LINES[entry - 1]), "entry {entry}");
    }
}

#[test]
fn tab_and_shift_tab_stop_at_every_entry_in_order() {
    let (mut view, _dir) = list();
    for (entry, line) in (1..).zip(LINES) {
        key(&mut view, "tab");
        assert_eq!(cursor(&mut view), entry);
        assert_eq!(yanked_line(&mut view), Some(line), "entry {entry}");
    }
    let back: Vec<_> = (1..).zip(LINES).take(5).collect();
    for (entry, line) in back.into_iter().rev() {
        key(&mut view, "shift-tab");
        assert_eq!(cursor(&mut view), entry);
        assert_eq!(yanked_line(&mut view), Some(line), "entry {entry}");
    }
}

#[test]
fn shift_tab_without_a_focus_goes_to_an_empty_last_entry() {
    let (mut view, _dir) = list();
    key(&mut view, "shift-tab");
    assert_eq!(cursor(&mut view), 6);
    key(&mut view, "enter");
    assert_eq!(at(&mut view), in_file(8));
}

#[test]
fn a_list_of_only_empty_entries_is_stepped_through_and_followed() {
    for entry in 1..=3_u64 {
        let (mut view, _dir) = filtered(ALL_EMPTY, "^$", WIDTH, HEIGHT);
        for _ in 0..entry {
            step(&mut view, "next");
        }
        assert_eq!(cursor(&mut view), entry);
        let followed = dispatch(&mut view, "view.follow", json!({}));
        assert!(followed.is_ok(), "entry {entry}: {followed:?}");
        assert_eq!(at(&mut view), in_file(entry), "entry {entry}");
    }
}

#[test]
fn the_target_of_a_focused_empty_entry_is_the_file_and_the_line() {
    let (mut view, dir) = list();
    let file = std::fs::canonicalize(dir.path().join("lines.txt")).unwrap();
    for _ in 0..3 {
        step(&mut view, "next");
    }
    ok(&mut view, "sel.yank", json!({ "target": "link" }));
    assert_eq!(copied(), [format!("{}:4", file.display())]);
}

/// Entry 3, between two long ones, wrapped or not, and with the
/// unwrapped list scrolled sideways.
#[test]
fn an_empty_entry_among_long_ones_is_stepped_to_and_followed() {
    for (wrap, sideways) in [(true, 0), (false, 0), (false, 20)] {
        let (mut view, _dir) = long_and_empty(wrap);
        if sideways > 0 {
            ok(&mut view, "view.hscroll", json!({ "offset": sideways }));
        }
        for entry in 1..=5 {
            step(&mut view, "next");
            assert_eq!(cursor(&mut view), entry, "wrap {wrap}, {sideways} sideways");
        }
        step(&mut view, "prev");
        step(&mut view, "prev");
        ok(&mut view, "view.follow", json!({}));
        assert_eq!(at(&mut view), in_file(3), "wrap {wrap}, {sideways}");
    }
}

// ----- a click

#[test]
fn a_click_on_the_first_column_of_an_empty_row_follows_it() {
    for entry in EMPTY {
        let (mut view, _dir) = list();
        click(&mut view, 1, row_of(entry));
        assert_eq!(at(&mut view), in_file(LINES[entry - 1]), "entry {entry}");
    }
}

#[test]
fn with_line_numbers_the_cell_to_click_is_the_first_of_the_text() {
    for entry in EMPTY {
        let (mut view, _dir) = list();
        ok(
            &mut view,
            "config.set",
            json!({ "name": "view.line_numbers", "value": true }),
        );
        let (col, _) = cell_of(&mut view, "alpha", 0);
        click(&mut view, col, row_of(entry));
        assert_eq!(at(&mut view), in_file(LINES[entry - 1]), "entry {entry}");
    }
}

#[test]
fn a_click_on_an_empty_row_under_a_wrapped_entry_follows_it() {
    let (mut view, _dir) = long_and_empty(true);
    // Row 2 is the first entry; the second takes three rows.
    click(&mut view, 1, 6);
    assert_eq!(at(&mut view), in_file(3));
}

// ----- hints

/// The labels `hints.show` gave, in order, and the line each leads to.
fn hinted(view: &mut EventLoop) -> Vec<(String, u64)> {
    let shown = dispatch(view, "hints.show", json!({}));
    assert!(shown.is_ok(), "{shown:?}");
    shown.unwrap()["labels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|label| {
            let target = label["target"].as_str().unwrap();
            (
                label["label"].as_str().unwrap().to_owned(),
                target.rsplit_once(':').unwrap().1.parse().unwrap(),
            )
        })
        .collect()
}

#[test]
fn every_empty_entry_on_the_screen_gets_a_hint_drawn_on_its_row() {
    let (mut view, _dir) = list();
    let hints = hinted(&mut view);
    let lines: Vec<u64> = hints.iter().map(|hint| hint.1).collect();
    assert_eq!(lines, LINES);
    let rows = screen(&mut view);
    for entry in EMPTY {
        let row = &rows[usize::from(row_of(entry)) - 1];
        assert_eq!(row.trim_end(), hints[entry - 1].0, "entry {entry}");
    }
}

#[test]
fn typing_the_hint_of_an_empty_entry_opens_its_line() {
    for entry in EMPTY {
        let (mut view, _dir) = list();
        let label = hinted(&mut view)[entry - 1].0.clone();
        key(&mut view, &label);
        assert_eq!(at(&mut view), in_file(LINES[entry - 1]), "entry {entry}");
    }
}

#[test]
fn a_list_of_only_empty_entries_is_given_hints() {
    let (mut view, _dir) = filtered(ALL_EMPTY, "^$", WIDTH, HEIGHT);
    key(&mut view, "f");
    assert_eq!(screen(&mut view)[1..5], ["a", "s", "d", ""]);
    key(&mut view, "s");
    assert_eq!(at(&mut view), in_file(2));
}

/// Twelve rows of thirty empty entries are on the screen; labels for
/// twelve are of two keys, wider than the entry's one cell.
#[test]
fn only_the_empty_entries_on_the_screen_get_hints_whole_labels_too() {
    let (mut view, _dir) = filtered(&"\n".repeat(30), "^$", WIDTH, HEIGHT);
    let hints = hinted(&mut view);
    let lines: Vec<u64> = hints.iter().map(|hint| hint.1).collect();
    assert_eq!(lines, (1..=12).collect::<Vec<_>>());
    let labels: Vec<&str> = hints.iter().map(|hint| hint.0.as_str()).collect();
    assert!(labels.iter().all(|label| label.len() == 2), "{labels:?}");
    assert_eq!(screen(&mut view)[1..13], labels[..]);
}

// ----- the focused link is seen

/// An entry with text, with the focus, is drawn as the empty entry after
/// it is when the focus moves there: the one cell like the text's first.
#[test]
fn the_one_cell_of_a_focused_empty_entry_looks_as_another_focused_link_does() {
    let (mut view, _dir) = list();
    step(&mut view, "next");
    step(&mut view, "next");
    let text = style(&mut view, 1, row_of(2));
    assert!(reversed(text), "{text:?}");

    step(&mut view, "next");

    assert_eq!(style(&mut view, 1, row_of(3)), text);
    assert_eq!(reversed_on(&mut view, row_of(3), WIDTH), [1]);
}

#[test]
fn the_focus_is_seen_on_each_empty_entry_and_leaves_it_when_it_moves_on() {
    let (mut view, _dir) = list();
    // The cursor on an entry with text while the empty rows are read.
    go(&mut view, 2);
    let rows: Vec<u16> = EMPTY.iter().map(|&entry| row_of(entry)).collect();
    let plain: Vec<_> = rows.iter().map(|&row| style(&mut view, 1, row)).collect();
    for entry in 1..=6 {
        step(&mut view, "next");
        for (&empty, (&row, &before)) in EMPTY.iter().zip(rows.iter().zip(&plain)) {
            if empty == entry {
                let cells = reversed_on(&mut view, row, WIDTH);
                assert_eq!(cells, [1], "focus on entry {entry}");
            } else {
                assert_eq!(
                    style(&mut view, 1, row),
                    before,
                    "entry {empty}, focus on {entry}"
                );
            }
        }
    }
}

#[test]
fn with_line_numbers_the_focused_cell_is_the_first_of_the_text() {
    let (mut view, _dir) = list();
    ok(
        &mut view,
        "config.set",
        json!({ "name": "view.line_numbers", "value": true }),
    );
    let (col, _) = cell_of(&mut view, "alpha", 0);
    step(&mut view, "next");
    let cells = reversed_on(&mut view, row_of(1), WIDTH);
    assert_eq!(cells, [col]);
}

#[test]
fn the_focus_is_seen_on_an_empty_entry_between_long_ones() {
    for (wrap, row) in [(true, 6), (false, 4)] {
        let (mut view, _dir) = long_and_empty(wrap);
        for _ in 0..3 {
            step(&mut view, "next");
        }
        assert_eq!(reversed_on(&mut view, row, WIDTH), [1], "wrap {wrap}");
    }
}
