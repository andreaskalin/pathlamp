//! A search hit that is on the screen moves nothing sideways (release 5,
//! search-shows-a-far-hit, criterion 3), also from a view that is scrolled
//! sideways, and in what does not move with it: the frozen first column of a
//! table, a paragraph.

mod far_hit_common;
mod mouse_common;
mod mouse_select_common;

use far_hit_common::*;

type Step = fn(&mut Reader);

/// Checks that each way to `HIT2`, below the screen, and the steps between it
/// and `HIT1` leave the view that `open` makes at `sideways`.
#[track_caller]
fn assert_stays(mut open: impl FnMut() -> Reader, sideways: usize) {
    let steps: [(&str, Step); 3] = [
        ("search.start", |reader| reader.search("HIT2")),
        ("typed", |reader| reader.type_in("/", "HIT2")),
        ("entered", |reader| {
            reader.type_in("/", "HIT2");
            reader.key("enter");
        }),
    ];
    for (how, go) in steps {
        let mut reader = open();
        go(&mut reader);
        let name = reader.doc.name;
        assert_eq!(reader.sideways(), sideways, "{name}: {how}");
        reader.assert_shows("HIT2", how);
    }
    let mut reader = open();
    reader.search("HIT.");
    reader.assert_shows("HIT1", "search.start");
    for (key, hit) in [("n", "HIT2"), ("N", "HIT1")] {
        reader.key(key);
        let name = reader.doc.name;
        assert_eq!(reader.sideways(), sideways, "{name}: {key}");
        reader.assert_shows(hit, key);
    }
}

/// Lines as those of [`long_lines`] with hits in the columns 100 and 134: the
/// screen that begins at 98 ends with the second.
fn beside() -> String {
    let mut lines = vec!["abcdefghi ".repeat(30); 60];
    lines[20].replace_range(100..104, "HIT1");
    lines[40].replace_range(134..138, "HIT2");
    lines.join("\n") + "\n"
}

#[test]
fn a_hit_on_the_screen_moves_nothing_in_chopped_lines_and_code() {
    let code = Doc {
        text: format!("words\n\n```text\n{}```\n", beside()),
        ..code()
    };
    // The frame of the code takes two columns.
    for (doc, sideways) in [(chopped(&beside()), 98), (code, 100)] {
        let open = || {
            let mut reader = doc.clone().open();
            reader.scroll_to(sideways);
            reader
        };
        assert_stays(open, sideways);
    }
}

/// Tables scrolled to column 100, beside the first, with the hits in `column`,
/// left of which `frozen` columns stay.
fn assert_stays_in_tables(column: usize, frozen: usize) {
    let mut cells = cells();
    for ((row, column), hit) in [(5, 200), (30, 120), (45, 1)].into_iter().zip(HITS) {
        cells[row][column] = hit.to_lowercase();
    }
    for (row, hit) in [(20, HITS[0]), (40, HITS[1])] {
        cells[row][column] = hit.to_owned();
    }
    for doc in [csv("wide.csv", &cells), table("wide.md", &cells)] {
        let open = || {
            let mut reader = doc.clone().open();
            reader.doc.frozen = frozen;
            reader.scroll_to(990);
            reader
        };
        assert_stays(open, 990);
    }
}

#[test]
fn a_hit_on_the_screen_moves_nothing_in_a_table() {
    assert_stays_in_tables(100, CELL);
    assert_stays_in_tables(102, CELL);
}

#[test]
fn a_hit_in_the_frozen_column_moves_nothing_sideways() {
    assert_stays_in_tables(0, 0);
}

/// Lines that fit stay where they are when a wide table is scrolled.
#[test]
fn a_hit_in_a_paragraph_beside_a_scrolled_table_moves_nothing_sideways() {
    let mut doc = table("wide.md", &cells());
    doc.text = doc.text.replace("HIT", "hit");
    doc.text.push_str("\nwith HIT1 in it\n\nand HIT2\n");
    doc.frozen = 0;
    let open = || {
        let mut reader = doc.clone().open();
        reader.scroll_to(500);
        reader
    };
    assert_stays(open, 500);
}

/// Which shows its lines chopped, as `less` does, until it is back at the left
/// edge.
#[test]
fn a_hit_on_the_screen_moves_nothing_from_a_wrapping_document_scrolled_sideways() {
    let open = || {
        let mut reader = Doc {
            wraps: None,
            ..chopped(&beside())
        }
        .open();
        reader.scroll_to(98);
        reader
    };
    assert_stays(open, 98);
}

/// More of it would be seen from further to the right, but its start is.
#[test]
fn a_hit_wider_than_the_screen_whose_start_is_seen_moves_nothing() {
    let line = format!("{}HIT{}", "a".repeat(120), "=".repeat(150));
    let mut reader = chopped(&format!("{line}\n")).open();
    reader.scroll_to(100);
    reader.search("HIT=+");
    assert_eq!(reader.sideways(), 100);
    assert_eq!(reader.column_of("HIT"), Some(20));
}
