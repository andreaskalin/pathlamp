//! The edges of stepping a list by entry (P105, `list_cursor.rs` has the
//! rules): screens of a row or two, wide characters, a resize, a wrap
//! toggle or a page in the middle of an entry, a list replaced under the
//! cursor, a list whose entries are a row each, and what a step and a
//! large count cost.

mod mouse_common;

use std::time::{Duration, Instant};

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size, Viewing};
use proptest::prelude::*;
use serde_json::json;
use tempfile::TempDir;

/// The results document of the lines that hold `pattern` in a file of
/// `lines`.
fn results(lines: &[String], pattern: &str, width: u16, height: u16) -> (EventLoop, TempDir) {
    let (mut view, dir) = viewing_file(
        "lines.txt",
        &(lines.join("\n") + "\n"),
        Size { width, height },
        true,
    );
    ok(
        &mut view,
        "search.filter_lines",
        json!({ "pattern": pattern }),
    );
    view.draw().unwrap();
    (view, dir)
}

fn step(view: &mut EventLoop, count: i64) {
    ok(view, "view.scroll", json!({"unit": "line", "count": count}));
}

fn row(view: &mut EventLoop) -> u64 {
    ok(view, "view.cursor", json!({}))["index"]
        .as_u64()
        .unwrap()
}

/// The entry, the cursor's layout line and the top.
fn place(view: &mut EventLoop) -> (u64, u64, u64) {
    (cursor(view), row(view), top(view))
}

/// The first layout line of each entry, and after them the end; the view
/// is left at the top.
fn starts(view: &mut EventLoop, entries: usize) -> Vec<u64> {
    let mut starts: Vec<u64> = (1..=entries)
        .map(|line| {
            ok(view, "view.cursor", json!({ "line": line }));
            row(view)
        })
        .collect();
    ok(view, "view.goto", json!({"target": "bottom"}));
    starts.push(row(view) + 1);
    ok(view, "view.goto", json!({"target": "top"}));
    starts
}

/// Presses `j` or `k` once and checks what one press may do.
fn press(view: &mut EventLoop, starts: &[u64], rows: u64, count: i64) {
    let (entry, _, top) = place(view);
    step(view, count);
    let (now, at, now_top) = place(view);
    let of = |entry: u64| {
        let entry = usize::try_from(entry).unwrap();
        (starts[entry - 1], starts[entry])
    };
    let what = format!("{count} from entry {entry}, top {top}: {now}, row {at}, top {now_top}");
    let (start, end) = of(now);
    assert!((start..end).contains(&at), "{what}: a row of the entry");
    assert!((now_top..now_top + rows).contains(&at), "{what}: on screen");
    let shown = end.min(now_top + rows).saturating_sub(start.max(now_top));
    let last = starts.len() as u64 - 1;
    if now == entry && end - start > rows && now_top != top {
        assert_eq!(now_top.abs_diff(top), 1, "{what}: a row in a tall entry");
        return;
    }
    assert_eq!(shown, (end - start).min(rows), "{what}: all that fits");
    if now == entry {
        assert_eq!(entry, if count > 0 { last } else { 1 }, "{what}: an end");
    } else {
        assert_eq!(now, entry.checked_add_signed(count).unwrap(), "{what}");
        assert_eq!(at, start.max(now_top), "{what}: the first row that shows");
    }
}

/// An entry of `cells` cells, every third character two cells wide.
fn mixed_width(cells: usize) -> String {
    ["漢", "a", "b"]
        .iter()
        .cycle()
        .take(cells * 3 / 4 + 1)
        .copied()
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// From wherever paging, a resize or a wrap toggle leaves the view, a
    /// press is one entry or one row of a tall one, and a count is that
    /// many presses.
    #[test]
    fn a_press_is_a_step_whatever_the_screen_and_the_place(
        cells in prop::collection::vec(1_usize..160, 1..9),
        height in 3_u16..12,
        moves in prop::collection::vec((0_u8..7, 1_i64..9), 1..12),
    ) {
        let lines: Vec<String> = cells.iter().map(|&n| mixed_width(n)).collect();
        let (mut view, _dir) = results(&lines, "漢", 20, height);
        let mut height = height;
        let mut wrapped = true;
        for (kind, n) in moves {
            match kind {
                0 | 1 => {
                    let sign = if kind == 0 { 1 } else { -1 };
                    let from = place(&mut view);
                    let (mut other, _other_dir) = results(&lines, "漢", 20, height);
                    ok(&mut other, "view.wrap", json!({ "enabled": wrapped }));
                    // Both from the entry's first row.
                    ok(&mut view, "view.goto", json!({"target": "line", "value": from.0}));
                    ok(&mut other, "view.goto", json!({"target": "line", "value": from.0}));
                    prop_assert_eq!(place(&mut view), place(&mut other));
                    step(&mut view, sign * n);
                    for _ in 0..n {
                        step(&mut other, sign);
                    }
                    prop_assert_eq!(place(&mut view), place(&mut other), "count {}", sign * n);
                }
                2 => {
                    ok(&mut view, "view.scroll", json!({"unit": "half_page", "count": 1}));
                }
                3 => {
                    ok(&mut view, "view.scroll", json!({"unit": "page", "count": -1}));
                }
                4 => {
                    height = 2 + u16::try_from(n).unwrap();
                    ok(&mut view, "view.resize", json!({"width": 20, "height": height}));
                }
                5 => {
                    wrapped = !wrapped;
                    ok(&mut view, "view.wrap", json!({ "enabled": wrapped }));
                }
                _ => {
                    ok(&mut view, "view.goto", json!({"target": "bottom"}));
                }
            }
            // The rows of the entries, read in a view of its own.
            let (mut twin, _twin_dir) = results(&lines, "漢", 20, height);
            ok(&mut twin, "view.wrap", json!({ "enabled": wrapped }));
            let starts = starts(&mut twin, lines.len());
            for count in [1, 1, -1] {
                press(&mut view, &starts, u64::from(height) - 2, count);
            }
        }
    }

    /// A list of entries of a row each is stepped as the text of the same
    /// lines is.
    #[test]
    fn a_list_of_short_entries_is_stepped_as_text(
        entries in 1_usize..40,
        height in 3_u16..14,
        margin in 0_usize..5,
        counts in prop::collection::vec(-12_i64..12, 1..30),
    ) {
        let lines: Vec<String> = (1..=entries).map(|i| format!("line {i}")).collect();
        let (mut list, _dir) = results(&lines, "line", 40, height);
        let size = Size { width: 40, height };
        let (mut text, _text_dir) = viewing_file("a.txt", &(lines.join("\n") + "\n"), size, true);
        list.view_mut().set_margin(margin);
        text.view_mut().set_margin(margin);
        for count in counts {
            step(&mut list, count);
            step(&mut text, count);
            prop_assert_eq!(place(&mut list), place(&mut text), "after {}", count);
        }
    }
}

#[test]
fn a_shorter_list_in_place_of_the_one_stepped_is_stepped_from_its_own_top() {
    let lines: Vec<String> = (1..=30)
        .map(|i| format!("{i:02} {}", "x ".repeat(30)))
        .collect();
    let (mut view, _dir) = results(&lines, "x", 20, 10);
    step(&mut view, 25);
    assert_eq!(cursor(&mut view), 26);
    ok(&mut view, "nav.back", json!({}));
    ok(&mut view, "search.filter_lines", json!({"pattern": "0"}));
    // Entries 1 to 9, 10, 20 and 30.
    step(&mut view, 100);
    assert_eq!(cursor(&mut view), 12);
    step(&mut view, -1);
    assert_eq!(cursor(&mut view), 11);
}

/// A terminal of two rows has none for the document, and the bottom puts
/// the top past the last row there.
#[test]
fn stepping_back_from_the_bottom_of_a_view_with_no_rows_ends_at_the_first_entry() {
    for count in [-1, -100] {
        let entry = "word ".repeat(12).trim_end().to_owned();
        let (mut view, _dir) = results(&[entry], "word", 20, 9);
        ok(&mut view, "view.resize", json!({"width": 20, "height": 2}));
        ok(&mut view, "view.goto", json!({"target": "bottom"}));
        for _ in 0..8 {
            step(&mut view, count);
        }
        assert_eq!(place(&mut view), (1, 0, 0), "count {count}");
    }
}

/// Prints and returns what `count` costs in `view`.
fn took(view: &mut EventLoop, count: i64, what: &str) -> Duration {
    let started = Instant::now();
    step(view, count);
    let took = started.elapsed();
    println!("{what}: {took:?}");
    took
}

/// Many entries of two rows, a count of all of them. The heights of the
/// entries are measured once, as `G` measures them, and stepping adds
/// little to that.
#[test]
fn a_count_over_a_hundred_thousand_entries_costs_about_what_the_bottom_does() {
    const ENTRIES: usize = 100_000;
    let lines: Vec<String> = (0..ENTRIES)
        .map(|i| format!("src/some/long/path/of/a/file/number_{i}.rs with more words"))
        .collect();
    let (mut bottom, _bottom_dir) = results(&lines, "words", 40, 30);
    let started = Instant::now();
    ok(&mut bottom, "view.goto", json!({"target": "bottom"}));
    let measured = started.elapsed();
    println!("bottom: {measured:?}");
    let (mut view, _dir) = results(&lines, "words", 40, 30);
    let down = took(&mut view, 100_000, "count 100000, unmeasured");
    assert_eq!(cursor(&mut view), ENTRIES as u64);
    let up = took(&mut view, -100_000, "count -100000, measured");
    assert_eq!(cursor(&mut view), 1);
    let again = took(&mut view, 100_000, "count 100000, measured");
    took(&mut view, -1, "one press");
    let room = Duration::from_millis(if cfg!(debug_assertions) { 1000 } else { 100 });
    assert!(down < 2 * measured + room, "{down:?}, bottom {measured:?}");
    assert!(up < room && again < room, "{up:?}, {again:?}");
}

/// A press in an entry of a megabyte costs no layout of it.
#[test]
fn a_press_in_an_entry_of_a_megabyte_is_cheap() {
    let long = "words of a very long line ".repeat(40_000);
    let lines = ["first words".to_owned(), long, "last words".to_owned()];
    let (mut view, _dir) = results(&lines, "words", 40, 30);
    took(&mut view, 1, "onto the long entry");
    let mut worst = Duration::ZERO;
    for _ in 0..5 {
        worst = worst.max(took(&mut view, 1, "in the long entry"));
    }
    assert_eq!((cursor(&mut view), top(&mut view)), (2, 6), "a row a press");
    took(&mut view, 1_000_000, "to the end");
    assert_eq!(cursor(&mut view), 3);
    assert!(row(&mut view) > 20_000, "the entry is of many rows");
    took(&mut view, -1, "back onto it");
    let room = Duration::from_millis(if cfg!(debug_assertions) { 500 } else { 50 });
    assert!(worst < room, "{worst:?}");
}
