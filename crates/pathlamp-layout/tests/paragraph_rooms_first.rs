//! What is written right before a formula that begins its paragraph is shown
//! with it (markdown 6, text-beside-a-formula-has-its-row): the first row of
//! the room begins where the paragraph does, so that a link definition there has
//! its row as it has without a picture, and the box of a task stands beside the
//! picture and not on a row of its own.

mod common;
mod picture_common;

use std::ops::Range;

use common::{block, cells, doc, text};
use pathlamp_layout::{Cell, Glyphs, Layout, LayoutOptions, Line, layout};
use pathlamp_model::Document;
use picture_common::{sized, standing};
use proptest::prelude::*;

/// The size of the picture `n` of a paragraph.
const SIZES: [(u16, u16); 2] = [(5, 3), (4, 1)];

const WIDTHS: [usize; 4] = [16, 23, 40, 100];

fn lay(d: &Document, width: usize, join_lines: bool, which: &[usize]) -> Layout {
    let mut options = LayoutOptions {
        join_lines,
        ..LayoutOptions::default()
    };
    for (n, (id, _)) in standing(d).into_iter().enumerate() {
        if which.contains(&n) {
            let (cols, rows) = SIZES[n % SIZES.len()];
            options.drawings.insert(id, sized(cols, rows));
        }
    }
    layout(d, width, &options, Glyphs::Unicode)
}

fn source(line: &Line) -> Range<usize> {
    line.source.start.offset..line.source.end.offset
}

/// What `line` begins with before its first cell of source.
fn before(line: &Line, l: &Layout, n: usize) -> String {
    let from = l.map.units(n).map(|unit| unit.col).min();
    let cells = cells(line).into_iter();
    let cells = cells.take_while(|(col, _)| from.is_none_or(|from| *col < from));
    cells.map(|(_, shown)| shown).collect()
}

/// Each row of `l` as its text, `#` for the blanks of a room, with its source.
fn rows<'a>(md: &'a str, l: &Layout) -> Vec<(String, &'a str)> {
    let row = |(n, line): (usize, &Line)| {
        let shown = match line.picture {
            Some(_) => format!("{}#", before(line, l, n)),
            None => text(line),
        };
        (shown, &md[source(line)])
    };
    l.lines.iter().enumerate().map(row).collect()
}

/// `lines` with `first` before the first and `others` before the others.
fn inside(lines: &str, (first, others): (&str, &str)) -> String {
    let lines = lines.lines().enumerate();
    lines
        .map(|(n, line)| format!("{}{line}\n", if n == 0 { first } else { others }))
        .collect()
}

/// What is above the paragraph and the rows of that, what the paragraph's
/// first line and the others begin with, and what its first row and the others
/// do.
type Place = (
    &'static str,
    usize,
    (&'static str, &'static str),
    (&'static str, &'static str),
);

const PLACES: [Place; 9] = [
    ("", 0, ("", ""), ("", "")),
    ("", 0, ("> ", "> "), ("│ ", "│ ")),
    // Lines that go on without the mark.
    ("", 0, ("> ", ""), ("│ ", "│ ")),
    ("", 0, ("- ", "  "), ("• ", "  ")),
    ("- a\n", 1, ("  1. ", "     "), ("  1. ", "     ")),
    ("- a\n", 1, ("  - ", "    "), ("  ◦ ", "    ")),
    ("", 0, ("- > ", "  > "), ("• │ ", "  │ ")),
    ("", 0, ("> - ", ">   "), ("│ • ", "│   ")),
    // A footnote's paragraph, under that of its mark and a blank row.
    ("a[^1]\n\n", 2, ("[^1]: ", "    "), ("", "")),
];

/// The formula a paragraph begins with, and what is under it: lines of text and
/// formulas.
const PARAGRAPHS: [(&str, &[&str]); 5] = [
    ("$$x$$", &[]),
    ("$$x$$", &["c"]),
    ("$$\nx\n= y\n$$", &["c"]),
    ("$$x$$", &["$$y$$"]),
    ("$$x$$", &["c", "$$y$$", "d"]),
];

/// Checks the rows of `lead`, lines without a row of their own, with each of
/// [`PARAGRAPHS`] under them in `place`, `boxed` beside the first and `under`
/// before the others: the first row of the first room has the source from the
/// first of these lines on, and every other row that of its formula or text.
#[track_caller]
fn assert_with_it(lead: &str, place: &Place, (boxed, under): (&str, &str)) {
    let (above, over, written, (first, others)) = *place;
    for (formula, below) in PARAGRAPHS {
        let lines = [&[lead, formula], below].concat().join("\n");
        let md = format!("{above}{}", inside(&lines, written));
        for md in [md.clone(), md.replace('\n', "\r\n")] {
            let d = doc(&md);
            let formulas = standing(&d);
            if formulas.is_empty() {
                // The parser takes these for text, whatever is drawn.
                let is_known = lead.starts_with('[') && formula.starts_with("$$\n");
                assert!(is_known && written.0 == "> - ", "the premise: {md:?}");
                continue;
            }
            let of = &block(&d.blocks, &formulas[0].0.block).unwrap().source;
            let start = of.start.offset;
            let mut expected: Vec<(String, &str)> = Vec::new();
            let mut nth = 0;
            for piece in [&[formula], below].concat() {
                if !piece.starts_with("$$") {
                    let at = md.rfind(&format!("{piece}{}", line_end(&md))).unwrap();
                    let line = md[..at].rfind('\n').map_or(0, |end| end + 1);
                    expected.push((format!("{others}{under}{piece}"), &md[line..=at]));
                    continue;
                }
                let own = &md[formulas[nth].1.clone()];
                for row in 0..SIZES[nth].1 {
                    expected.push(match (nth, row) {
                        (0, 0) => (format!("{first}{boxed}#"), &md[start..formulas[0].1.end]),
                        _ => (format!("{others}{under}#"), own),
                    });
                }
                nth += 1;
            }
            for width in WIDTHS {
                for join_lines in [true, false] {
                    let l = lay(&d, width, join_lines, &[0, 1]);
                    let what = format!("{width}, joined {join_lines}: {md:?}");
                    let mut rows = rows(&md, &l);
                    assert_eq!(rows.split_off(over), expected, "{what}");
                    let plain = lay(&d, width, join_lines, &[]);
                    assert_eq!(
                        source(&l.lines[over]).start,
                        source(&plain.lines[over]).start,
                        "{what}: without pictures"
                    );
                }
            }
        }
    }
}

fn line_end(md: &str) -> &str {
    if md.contains("\r\n") { "\r\n" } else { "\n" }
}

/// One, two, and one over two lines and over three.
const DEFINITIONS: [&str; 4] = [
    "[a]: b",
    "[a]: b\n[c]: <d> \"e\"",
    "[a]:\n  b",
    "[a]: b\n'e\nf'",
];

#[test]
fn a_definition_right_above_is_on_the_first_row_of_the_room() {
    for place in &PLACES {
        for lead in DEFINITIONS {
            assert_with_it(lead, place, ("", ""));
        }
    }
}

/// No cell of the room is one of the definition's, and what is asked for the
/// definition has the room's first cell, as any text under one.
#[test]
fn every_cell_of_the_row_is_the_formula_s_and_the_definition_leads_to_it() {
    for place in &PLACES {
        let (above, over, written, (first, _)) = *place;
        let md = format!("{above}{}", inside("[a]: b\n[c]: d\n$$x$$\ne", written));
        let d = doc(&md);
        let formula = standing(&d)[0].1.clone();
        for join_lines in [true, false] {
            let l = lay(&d, 40, join_lines, &[0]);
            let line = &l.lines[over];
            assert_eq!(
                source(line),
                md.find("[a]:").unwrap()..formula.end,
                "{md:?}"
            );
            let wide = usize::from(SIZES[0].0) + 2;
            let from = text(line).chars().count() - wide;
            assert_eq!(first.chars().count(), from, "{md:?}: {:?}", text(line));
            for col in 0..from + wide + 2 {
                let at = l.map.to_source(Cell { line: over, col });
                let there = (from..from + wide).contains(&col);
                assert_eq!(at, there.then_some(formula.start), "{md:?}: column {col}");
            }
            for at in md.find("[a]:").unwrap()..formula.end {
                let cell = l.map.to_cell(at);
                let expected = Cell {
                    line: over,
                    col: from,
                };
                assert_eq!(cell, Some(expected), "{md:?}: {at}");
            }
        }
    }
}

/// The places where the paragraph begins an item, which may have a box.
fn items() -> impl Iterator<Item = &'static Place> {
    let items = PLACES.iter();
    items.filter(|(_, _, (first, _), _)| first.ends_with("- ") || first.ends_with(". "))
}

const BOXES: [(&str, &str); 2] = [("[ ]", "☐ "), ("[x]", "☑ ")];

/// Open and done, with a blank after it as well.
#[test]
fn a_task_s_box_with_the_formula_on_the_next_line_is_beside_the_picture() {
    assert!(items().count() > 3, "the premise");
    for place in items() {
        for (written, shown) in BOXES {
            for lead in [written.to_owned(), format!("{written} ")] {
                assert_with_it(&lead, place, (shown, "  "));
            }
        }
    }
}

/// A hard break after the box is no more a row than any other beside a formula.
#[test]
fn a_box_with_a_hard_break_after_it_is_beside_the_picture() {
    for place in items() {
        for lead in ["[ ]  ", "[x]   ", "[ ]\\"] {
            let (_, shown) = BOXES[usize::from(lead.starts_with("[x]"))];
            assert_with_it(lead, place, (shown, "  "));
        }
    }
}

#[test]
fn a_box_under_a_definition_is_beside_the_picture_and_both_are_on_its_row() {
    for place in items() {
        for definition in DEFINITIONS {
            for (written, shown) in BOXES {
                let lead = format!("{definition}\n{written}");
                assert_with_it(&lead, place, (shown, "  "));
            }
        }
    }
}

/// Text, or a formula without a picture, that is first has all that is before
/// it on its row, and the room under it has the formula's source alone.
#[test]
fn before_text_the_definition_and_the_box_are_on_its_row() {
    let room = ("#", "$$y$$");
    let shown = |md: &'static str, join_lines| {
        let d = doc(md);
        let last = standing(&d).len() - 1;
        let l = lay(&d, 40, join_lines, &[last]);
        let rows = rows(md, &l).into_iter();
        let rows = rows.map(|(row, source)| (row.trim_start().to_owned(), source));
        let mut rows: Vec<_> = rows.collect();
        let of_room = rows.split_off(rows.len() - usize::from(SIZES[last].1));
        assert!(
            of_room
                .iter()
                .all(|(row, source)| (&**row, *source) == room),
            "{md:?}"
        );
        rows
    };
    for join_lines in [true, false] {
        for (md, row) in [
            ("[a]: b\nc\n$$y$$\n", ("c", "[a]: b\nc")),
            ("[a]: b\n$$x$$\n$$y$$\n", ("$$x$$", "[a]: b\n$$x$$")),
            ("- [ ] c\n  $$y$$\n", ("• ☐ c", "c")),
        ] {
            assert_eq!(shown(md, join_lines), [(row.0.to_owned(), row.1)], "{md:?}");
        }
    }
    // On the next line the box is beside the text if the lines are joined.
    for (md, text) in [
        ("- [ ]\n  c\n  $$y$$\n", "c"),
        ("- [ ]\n  $$x$$\n  $$y$$\n", "$$x$$"),
    ] {
        let joined = shown(md, true);
        assert_eq!(joined[0].0, format!("• ☐  {text}"), "{md:?}");
        assert_eq!(joined.len(), 1, "{md:?}");
        let kept = shown(md, false).into_iter().map(|(row, _)| row);
        assert_eq!(kept.collect::<Vec<_>>(), ["• ☐ ", text], "{md:?}");
    }
}

/// The text a paragraph of the property is written of: lines with a row to
/// see, and formulas.
const PIECES: [&str; 6] = [
    "words",
    "*more* `of` it",
    "日本語",
    "$$x$$",
    "$$\nx\n$$",
    "$$x\n+y$$",
];

/// Whether `gap`, source that no row has, is no more than the end of a line
/// with what the next one begins with.
fn is_a_line_end(gap: &str) -> bool {
    gap.matches('\n').count() == 1 && gap.trim_matches([' ', '\t', '\r', '\n', '>']).is_empty()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// Definitions, a box, both or neither before any text and formulas, some of
    /// them drawn: nothing of the paragraph is on no row but line ends beside
    /// a drawn formula, never the first; a formula that is drawn first has the
    /// first row, with all that is before it there without pictures; and no
    /// room has a row of blanks above or under it.
    #[test]
    fn all_of_a_paragraph_but_the_line_ends_beside_its_rooms_is_on_a_row(
        place in 0..PLACES.len(),
        definitions in prop::collection::vec(0..DEFINITIONS.len(), 0..3),
        boxed in prop::option::of(0..BOXES.len()),
        pieces in prop::collection::vec((0..PIECES.len(), any::<bool>()), 1..5),
        width in 16usize..90,
        join_lines in any::<bool>(),
        crlf in any::<bool>(),
    ) {
        let (above, _, written, _) = PLACES[place];
        let boxed = boxed.filter(|_| items().any(|item| item.2 == written));
        let lead = definitions.iter().map(|n| DEFINITIONS[*n]);
        let lead = lead.chain(boxed.map(|n| BOXES[n].0));
        let lines: Vec<&str> = lead.chain(pieces.iter().map(|(n, _)| PIECES[*n])).collect();
        let mut md = format!("{above}{}", inside(&lines.join("\n"), written));
        if crlf {
            md = md.replace('\n', "\r\n");
        }
        let d = doc(&md);
        let formulas = standing(&d);
        let drawn: Vec<bool> = pieces.iter().filter(|(n, _)| *n > 2).map(|(_, on)| *on).collect();
        prop_assume!(formulas.len() == drawn.len() && drawn.contains(&true));
        let which: Vec<usize> = (0..drawn.len()).filter(|n| drawn[*n]).collect();
        let l = lay(&d, width, join_lines, &which);
        let plain = lay(&d, width, join_lines, &[]);
        let (id, _) = &formulas[0];
        let of = &block(&d.blocks, &id.block).unwrap().source;
        let own = |l: &Layout| -> Vec<(usize, Line)> {
            let lines = l.lines.iter().cloned().enumerate();
            lines.filter(|(_, line)| line.block == id.block).collect()
        };
        let what = format!("{width}, joined {join_lines}, drawn {which:?}: {md:?}");

        let mut end = of.start.offset;
        for (at, (_, line)) in own(&l).into_iter().enumerate() {
            let (from, to) = (source(&line).start, source(&line).end);
            if from > end {
                let beside = |n: &usize| formulas[*n].1.start == from || formulas[*n].1.end == end;
                // Lines that are not joined end between any two rows.
                let is_beside = !join_lines || which.iter().any(beside);
                prop_assert!(is_beside && is_a_line_end(&md[end..from]), "{end}..{from}, {what}");
                prop_assert!(at > 0, "above the first row, {what}");
            }
            end = end.max(to);
        }
        prop_assert_eq!(end, of.end.offset, "{}", what);

        let ((n, first), (as_text, plain_first)) = (own(&l).remove(0), own(&plain).remove(0));
        prop_assert_eq!(source(&first).start, source(&plain_first).start, "{}", what);
        prop_assert_eq!(before(&first, &l, n), before(&plain_first, &plain, as_text), "{}", what);
        let is_first = pieces[0].0 > 2 && drawn[0];
        prop_assert_eq!(first.picture.is_some(), is_first, "{}", what);
        // The box is alone over text on a line of its own.
        let alone = boxed.is_some() && !join_lines && !is_first;
        for (at, (n, _)) in own(&l).into_iter().enumerate() {
            let shows = l.map.units(n).next().is_some();
            prop_assert!(shows || at == 0 && alone, "row {n} is blank, {what}");
        }
        let rooms = own(&l).into_iter().filter(|(_, line)| line.picture.is_some());
        let high: u16 = which.iter().map(|n| SIZES[n % SIZES.len()].1).sum();
        prop_assert_eq!(rooms.count(), usize::from(high), "{}", what);
    }
}
