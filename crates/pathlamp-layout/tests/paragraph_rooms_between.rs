//! A line of a paragraph that shows nothing, a hard break alone or a blank
//! written as a character reference, has its row between two rooms and beside
//! one (markdown 6, text-beside-a-formula-has-its-row): the author put it there.
//! Only before the first formula, where a task's box is, blanks give no row.

mod common;
mod picture_common;

use common::{doc, text};
use pathlamp_layout::{Glyphs, LayoutOptions, layout};
use picture_common::{sized, standing};

/// What a row shows after the prefix of its container, `#` for a room, and
/// the source lines it is of, the first and the last.
type Row = (&'static str, usize, usize);

/// The lines of a paragraph, its rows with the lines joined, and its rows with
/// a row to a line where that is another.
type Case = (&'static str, &'static [Row], Option<&'static [Row]>);

const CASES: [Case; 14] = [
    (
        "$$x$$\n\\\n$$z$$",
        &[("#", 1, 1), ("", 2, 2), ("#", 3, 3)],
        None,
    ),
    (
        "$$x$$\n&#32;\n$$z$$",
        &[("#", 1, 1), (" ", 2, 2), ("#", 3, 3)],
        None,
    ),
    (
        "$$x$$\n\\\n\\\n$$z$$",
        &[("#", 1, 1), ("", 2, 2), ("", 3, 3), ("#", 4, 4)],
        None,
    ),
    (
        "$$x$$\n&#32;\n&#32;\n$$z$$",
        &[("#", 1, 1), ("   ", 2, 3), ("#", 4, 4)],
        Some(&[("#", 1, 1), (" ", 2, 2), (" ", 3, 3), ("#", 4, 4)]),
    ),
    (
        "$$x$$\n\\\n&#32;\n$$z$$",
        &[("#", 1, 1), ("", 2, 2), (" ", 3, 3), ("#", 4, 4)],
        None,
    ),
    (
        "$$x$$\n&#32;\n\\\n$$z$$",
        &[("#", 1, 1), ("  ", 2, 3), ("#", 4, 4)],
        Some(&[("#", 1, 1), (" ", 2, 2), ("", 3, 3), ("#", 4, 4)]),
    ),
    (
        "$$x$$\n\\\nc",
        &[("#", 1, 1), ("", 2, 2), ("c", 3, 3)],
        None,
    ),
    (
        "$$x$$\n&#32;\nc",
        &[("#", 1, 1), ("  c", 2, 3)],
        Some(&[("#", 1, 1), (" ", 2, 2), ("c", 3, 3)]),
    ),
    (
        "$$x$$\n\\\n\\\nc",
        &[("#", 1, 1), ("", 2, 2), ("", 3, 3), ("c", 4, 4)],
        None,
    ),
    (
        "$$x$$\n&#32;\n&#32;\nc",
        &[("#", 1, 1), ("    c", 2, 4)],
        Some(&[("#", 1, 1), (" ", 2, 2), (" ", 3, 3), ("c", 4, 4)]),
    ),
    (
        "c\n\\\n$$x$$",
        &[("c ", 1, 2), ("#", 3, 3)],
        Some(&[("c", 1, 1), ("", 2, 2), ("#", 3, 3)]),
    ),
    (
        "c\n&#32;\n$$x$$",
        &[("c  ", 1, 2), ("#", 3, 3)],
        Some(&[("c", 1, 1), (" ", 2, 2), ("#", 3, 3)]),
    ),
    (
        "c\n\\\n\\\n$$x$$",
        &[("c ", 1, 2), ("", 3, 3), ("#", 4, 4)],
        Some(&[("c", 1, 1), ("", 2, 2), ("", 3, 3), ("#", 4, 4)]),
    ),
    (
        "c\n&#32;\n&#32;\n$$x$$",
        &[("c    ", 1, 3), ("#", 4, 4)],
        Some(&[("c", 1, 1), (" ", 2, 2), (" ", 3, 3), ("#", 4, 4)]),
    ),
];

/// What the first line and the others begin with, and the rows.
const PLACES: [[&str; 4]; 4] = [
    ["", "", "", ""],
    ["> ", "> ", "│ ", "│ "],
    ["- ", "  ", "• ", "  "],
    ["> - ", ">   ", "│ • ", "│   "],
];

/// Checks the cases for which `which` says so.
#[track_caller]
fn assert_rows(which: impl Fn(&str) -> bool) {
    let cases = CASES.iter().filter(|(lines, ..)| which(lines));
    for (lines, joined, kept) in cases {
        for [first, others, shown_first, shown_others] in PLACES {
            let begin = |n: usize| if n == 0 { first } else { others };
            let lines = lines.lines().enumerate();
            let md: String = lines
                .map(|(n, line)| format!("{}{line}\n", begin(n)))
                .collect();
            let d = doc(&md);
            let formulas = standing(&d);
            assert_eq!(formulas.len(), md.matches("$$").count() / 2, "{md:?}");
            for join_lines in [true, false] {
                let mut options = LayoutOptions {
                    join_lines,
                    ..LayoutOptions::default()
                };
                for (id, _) in &formulas {
                    options.drawings.insert(id.clone(), sized(4, 1));
                }
                let l = layout(&d, 40, &options, Glyphs::Unicode);
                let rows = l.lines.iter().enumerate().map(|(n, line)| {
                    let prefix = if n == 0 { shown_first } else { shown_others };
                    let shown = text(line);
                    let shown = shown.strip_prefix(prefix).expect("the prefix").to_owned();
                    let shown = match line.picture {
                        Some(_) => "#".to_owned(),
                        None => shown,
                    };
                    (shown, line.source.start.line, line.source.end.line)
                });
                let expected = if join_lines {
                    joined
                } else {
                    kept.as_ref().unwrap_or(joined)
                };
                let expected = expected.iter().map(|(s, a, b)| ((*s).to_owned(), *a, *b));
                assert_eq!(
                    rows.collect::<Vec<_>>(),
                    expected.collect::<Vec<_>>(),
                    "joined {join_lines}: {md:?}"
                );
            }
        }
    }
}

#[test]
fn lines_that_show_nothing_have_their_rows_between_two_rooms() {
    assert_rows(|lines| lines.contains("$$z$$"));
}

#[test]
fn lines_that_show_nothing_have_their_rows_between_a_room_and_text() {
    assert_rows(|lines| !lines.contains("$$z$$"));
}
