//! A formula within a line of text that has a picture one row high is one
//! word of the line, blank, as wide as the picture and never broken (markdown
//! 6, room-in-a-line). `Line::inline` says where each is. Layout knows no
//! picture but its size, which the tests give.

mod common;
mod inline_common;
mod picture_common;

use common::{text, texts, width};
use inline_common::Case;
use pathlamp_layout::{Cell, InlinePicture, Layout, LayoutOptions, PictureSize};
use pathlamp_text::{AmbiguousWidth, WidthOptions};
use picture_common::{CONTEXTS, inside, sized};

fn joining(join_lines: bool) -> LayoutOptions {
    LayoutOptions {
        join_lines,
        ..LayoutOptions::default()
    }
}

/// `md` with pictures of `cols` columns, laid out at `width` with its lines
/// joined and not, each as its twin of letters, and the rows of the first.
#[track_caller]
fn rows(md: &str, cols: &[usize], width: usize) -> Vec<String> {
    let case = Case::all(md, cols);
    case.assert_is_as_letters(width, &joining(false));
    texts(&case.assert_is_as_letters(width, &joining(true)))
}

/// Where the pictures of `l` are: the row, the column and the width of each.
fn places(l: &Layout) -> Vec<(usize, usize, usize)> {
    let lines = l.lines.iter().enumerate();
    lines
        .flat_map(|(n, line)| line.inline.iter().map(move |p| (n, p.col, p.width)))
        .collect()
}

#[test]
fn a_formula_with_a_picture_is_blanks_as_wide_as_it() {
    let md = "so $x^2$ is\n";
    let case = Case::all(md, &[5]);
    let l = case.assert_is_as_letters(40, &joining(true));
    assert_eq!(texts(&l), ["so       is"]);
    let [line] = &l.lines[..] else {
        panic!("{:?}", texts(&l));
    };
    let of = case.formulas[0].id.clone();
    assert_eq!(of.span, Some(3), "the premise");
    let picture = InlinePicture {
        of,
        col: 3,
        width: 5,
    };
    assert_eq!(*line.inline, [picture]);
    assert_eq!(line.picture, None);
    let units: Vec<_> = l.map.units(0).collect();
    let units: Vec<_> = units.iter().map(|u| (u.col, u.width, u.offset)).collect();
    let expected = [
        (0, 1, 0),
        (1, 1, 1),
        (2, 1, 2),
        (3, 5, 3),
        (8, 1, 8),
        (9, 1, 9),
        (10, 1, 10),
    ];
    assert_eq!(units, expected);
    // The dollar signs are at the picture too.
    for at in 3..8 {
        let cell = Cell { line: 0, col: 3 };
        assert_eq!(l.map.to_cell(at), Some(cell), "{at}");
    }
    for col in 3..8 {
        assert_eq!(l.map.to_source(Cell { line: 0, col }), Some(3), "{col}");
    }
}

/// Narrower than its source, as wide, and wider; in each way to write one.
#[test]
fn the_picture_says_the_width_whatever_is_written() {
    for written in ["$x$", "$$x$$", "$`x`$", "$a + b$", "$\\{y\\}$"] {
        for cols in [1, 2, 3, 5, 7, 20] {
            for md in [
                format!("so {written} is\n"),
                format!("{written} is\n"),
                format!("so {written}\n"),
                format!("a so {written} is\nmore\n"),
            ] {
                for width in [20, 24, 80] {
                    rows(&md, &[cols], width);
                }
            }
        }
    }
    // One alone in its paragraph with single dollar signs is within a line.
    assert_eq!(rows("$x$\n", &[4], 40), [" ".repeat(4)]);
}

/// A formula of the source's two lines is one word.
#[test]
fn a_formula_that_is_written_on_two_lines_is_on_one_row() {
    for md in [
        "so $x +\ny$ is\n",
        "> so $x +\n> y$ is\n",
        "so $x +\r\ny$ is\r\n",
    ] {
        let shown = rows(md, &[4], 40);
        let bar = if md.starts_with('>') { "│ " } else { "" };
        assert_eq!(shown, [format!("{bar}so      is")], "{md:?}");
    }
}

/// What stands right beside it is of its word and goes with it to the next
/// row.
#[test]
fn text_right_beside_it_stays_with_it() {
    let md = "it is so ($x$), then\n";
    assert_eq!(rows(md, &[4], 40), ["it is so (    ), then"]);
    assert_eq!(rows(md, &[4], 16), ["it is so (    ),", "then"]);
    assert_eq!(rows(md, &[4], 15), ["it is so", "(    ), then"]);
    let md = "it is so pre-$x$-post then\n";
    assert_eq!(rows(md, &[4], 20), ["it is so", "pre-    -post then"]);
}

/// Its blanks are no space: they are not dropped at the end and the start of
/// a row, and give no place to break.
#[test]
fn at_the_edges_of_a_row_it_has_all_of_its_cells() {
    let md = "one two $x$ three four\n";
    assert_eq!(rows(md, &[4], 12), ["one two     ", "three four"]);
    assert_eq!(rows(md, &[4], 11), ["one two", "     three", "four"]);
    let md = "one $x$\n";
    assert_eq!(rows(md, &[6], 10), ["one       "]);
    assert_eq!(rows(md, &[6], 9), ["one", "      "]);
    assert_eq!(rows("$x$ one\n", &[6], 9), ["      ", "one"]);
    assert_eq!(rows("$x$ $y$ $z$\n", &[3, 3, 3], 7), ["       ", "   "]);
}

#[test]
fn a_picture_of_one_column_is_one_blank_that_is_a_word() {
    let md = "a $x$ b $y$, $z$\n";
    assert_eq!(rows(md, &[1, 1, 1], 40), ["a   b  ,  "]);
    assert_eq!(rows(md, &[1, 1, 1], 3), ["a  ", "b", " ,", " "]);
}

#[test]
fn one_as_wide_as_the_line_has_a_row_of_its_own() {
    let blank = " ".repeat(20);
    let md = "one $x$ two\n";
    assert_eq!(rows(md, &[20], 20), ["one", &blank, "two"]);
    assert_eq!(rows("$x$\n", &[20], 20), [&*blank]);
    assert_eq!(rows("$x$ $y$\n", &[20, 20], 20), [&*blank, &blank]);
}

/// With text right beside it the word is wider than the line and is broken
/// there, but not in the picture.
#[test]
fn a_word_wider_than_the_line_is_broken_beside_the_picture_and_not_in_it() {
    let blank = " ".repeat(8);
    for (md, cols, expected) in [
        ("so ($x$), it\n", &[8][..], vec!["so", "(", &blank, "), it"]),
        (
            "so abcde,$x$ it\n",
            &[6],
            vec!["so", "abcde,", "      ", "it"],
        ),
        ("abcdefghi,$x$\n", &[4], vec!["abcdefgh", "i,    "]),
        ("a,$x$$y$.\n", &[5, 5], vec!["a,     ", "     ."]),
    ] {
        let case = Case::all(md, cols);
        let l = case.layout(8, &joining(true));
        assert_eq!(texts(&l), expected, "{md:?}");
        let shown: Vec<usize> = places(&l).iter().map(|place| place.2).collect();
        assert_eq!(shown, cols, "{md:?}");
        assert!(l.lines.iter().all(|line| width(line) <= 8), "{md:?}");
        case.assert_parts(&l, 8, &joining(true));
    }
}

/// Two are two words with a space between, and one word without.
#[test]
fn two_beside_each_other_are_two_pictures() {
    let md = "so $x$ $y$ is\n";
    assert_eq!(rows(md, &[3, 4], 40), ["so          is"]);
    assert_eq!(rows(md, &[3, 4], 7), ["so    ", "     is"]);
    let md = "so $x$$y$ is\n";
    let case = Case::all(md, &[3, 4]);
    let l = case.assert_is_as_letters(40, &joining(true));
    assert_eq!(places(&l), [(0, 3, 3), (0, 6, 4)]);
    assert_eq!(rows(md, &[3, 4], 9), ["so", "       ", "is"]);
}

/// Each is where it is written, also when they are the same.
#[test]
fn the_same_formula_twice_is_two_pictures() {
    let case = Case::all("so $x$ and $x$ and\n$x$\n", &[4, 4, 4]);
    let l = case.assert_is_as_letters(12, &joining(true));
    let ids = l.lines.iter().flat_map(|line| &line.inline);
    let ids: Vec<_> = ids.map(|picture| picture.of.clone()).collect();
    let expected: Vec<_> = case.formulas.iter().map(|f| f.id.clone()).collect();
    assert_eq!(ids, expected);
    assert_eq!(ids.len(), 3);
}

/// Wide characters, a mark that joins none of its cells, and tabs, which are
/// as wide as their column says.
#[test]
fn beside_other_characters_it_keeps_its_cells() {
    for md in [
        "日本 $x$ 語\n",
        "日 、$x$、 語\n",
        "a\t$x$\tb\n",
        "a,$x$\tb\n",
        "\u{1f468}\u{200d}\u{1f469}$x$\u{1f1f8}\u{1f1ea}\n",
        "(\u{301}$x$)\u{301} e\u{301}\n",
        "a\u{a0}$x$\u{a0}b c\n",
    ] {
        for cols in [1, 2, 5] {
            for width in [9, 12, 40] {
                rows(md, &[cols], width);
            }
        }
    }
    let options = LayoutOptions {
        width: WidthOptions {
            ambiguous: AmbiguousWidth::Wide,
        },
        ..LayoutOptions::default()
    };
    let case = Case::all("> “a” $x$ → $y$\n", &[3, 1]);
    for width in [11, 40] {
        case.assert_is_as_letters(width, &options);
    }
}

/// The mark is none of the picture's: it joins what is before it, and a blank
/// is no letter.
#[test]
fn a_combining_mark_after_it_does_not_join_it() {
    for mark in ["\u{301}", "\u{20d7}", "\u{fe0f}", "\u{200d}"] {
        let md = format!("so $x$,ab and $y${mark}ab\n");
        let case = Case::all(&md, &[4, 4]);
        for columns in [40, 10] {
            let l = case.layout(columns, &joining(true));
            let what = format!("{md:?} at {columns}: {:#?}", texts(&l));
            let found = places(&l);
            assert_eq!(found.len(), 2, "{what}");
            for ((row, col, cols), formula) in found.into_iter().zip(&case.formulas) {
                assert_eq!(cols, 4, "{what}");
                let mut units = l
                    .map
                    .units(row)
                    .filter(|u| u.offset == formula.source.start);
                let unit = units.next().unwrap();
                assert_eq!((unit.col, unit.width), (col, 4), "{what}");
                assert_eq!(units.count(), 0, "{what}");
                let a = formula.source.end
                    + if formula.source.start > 9 {
                        mark.len()
                    } else {
                        0
                    };
                let after = l.map.to_cell(a).unwrap();
                let expected = Cell {
                    line: row,
                    col: col + 4,
                };
                assert_eq!(after, expected, "{what}: the letter after it");
            }
        }
    }
}

#[test]
fn right_after_a_break_it_begins_the_row() {
    let soft = "one\n$x$ two\n";
    assert_eq!(rows(soft, &[4], 40), ["one      two"]);
    for hard in ["one  \n$x$ two\n", "one\\\n$x$ two\n"] {
        assert_eq!(rows(hard, &[4], 40), ["one", "     two"], "{hard:?}");
    }
    assert_eq!(
        rows("one $x$  \n$y$\\\ntwo\n", &[4, 2], 40),
        ["one     ", "  ", "two"]
    );
    let case = Case::all(soft, &[4]);
    let kept = case.assert_is_as_letters(40, &joining(false));
    assert_eq!(texts(&kept), ["one", "     two"]);
    let crlf = rows("one\r\n$x$ two  \r\n$y$\r\n", &[4, 2], 40);
    assert_eq!(crlf, ["one      two", "  "]);
}

const SENTENCES: [(&str, &[usize]); 6] = [
    ("Of $x$ and ($y$), it is $z$.\n", &[1, 4, 7]),
    ("$x$ is first, and last $y$\n", &[5, 3]),
    ("so $x$$y$ joined\nover lines $z$\n", &[2, 3, 5]),
    ("so *$x$ in* **$y$** ~~a $z$~~\n", &[2, 3, 5]),
    ("a [link $x$](u) and [$y$](v) here\n", &[4, 3]),
    ("a *[nested **$x$** one](u)* `code`$y$\n", &[6, 2]),
];

#[test]
fn in_a_container_its_row_has_the_prefix_of_any_other() {
    for context in CONTEXTS {
        for (written, cols) in SENTENCES {
            let md = inside(context, written).unwrap();
            for width in [24, 33, 80] {
                rows(&md, cols, width);
                rows(&md.replace('\n', "\r\n"), cols, width);
            }
        }
    }
}

/// With what a heading has before and under it.
#[test]
fn in_a_heading_it_is_a_word_as_well() {
    for (written, cols) in SENTENCES {
        let line = written.trim_end().replace('\n', " ");
        for md in [
            format!("# {line}\n"),
            format!("### {line} ###\n\ntext\n"),
            format!("{line}\n===\n"),
            format!("{line}\n---\n\ntext\n"),
            format!("> ## {line}\n"),
            format!("- # {line}\n"),
        ] {
            for width in [20, 80] {
                rows(&md, cols, width);
            }
        }
    }
}

/// The cells are of the link, so that it is followed there.
#[test]
fn in_a_link_its_cells_are_the_links() {
    for (md, expected) in [
        ("a [$x$](u) b\n", true),
        ("a [so *$x$* is](u) b\n", true),
        ("a *$x$* [b](u)\n", false),
    ] {
        let case = Case::all(md, &[4]);
        let l = case.assert_is_as_letters(40, &joining(true));
        let mut col = 0;
        let mut over = Vec::new();
        for run in &l.lines[0].runs {
            let cols = run.text.chars().count();
            let picture = &l.lines[0].inline[0];
            if col < picture.col + picture.width && col + cols > picture.col {
                over.push(run.link.is_some());
            }
            col += cols;
        }
        assert!(!over.is_empty(), "{md:?}");
        assert!(over.iter().all(|link| *link == expected), "{md:?}");
    }
}

/// Some formulas have a picture and others not, and a room is between the
/// text with some.
#[test]
fn beside_others_that_are_source_or_rooms_it_is_a_word() {
    let case = Case::new("so $x$ and $y$ and $z$\n", &[Some(3), None, Some(4)]);
    for width in [14, 40] {
        case.assert_is_as_letters(width, &joining(true));
    }
    let l = case.layout(40, &joining(true));
    assert_eq!(texts(&l), ["so     and $y$ and     "]);

    let md = "so $x$\n$$b$$\nand $y$ it\n";
    let case = Case::all(md, &[3, 4]);
    let mut options = joining(true);
    let rooms = picture_common::standing(&case.document);
    options.drawings.insert(rooms[0].0.clone(), sized(5, 2));
    let l = case.layout(40, &options);
    let room = " ".repeat(7);
    assert_eq!(texts(&l), ["so    ", &room, &room, "and      it"]);
    assert_eq!(places(&l), [(0, 3, 3), (3, 4, 4)]);
    let of_room: Vec<_> = l.lines.iter().map(|line| line.picture.is_some()).collect();
    assert_eq!(of_room, [false, true, true, false]);
    case.assert_parts(&l, 40, &options);
}

/// The most a picture may have, however much is given.
#[test]
fn the_width_is_no_more_than_a_picture_may_have() {
    let case = Case::all("so $x$ it\n", &[usize::from(u16::MAX)]);
    let most = PictureSize {
        cols: u16::MAX,
        rows: 1,
    };
    let most = usize::from(most.bounded().cols);
    let l = case.layout(most, &joining(true));
    assert_eq!(places(&l), [(1, 0, most)]);
    assert_eq!(text(&l.lines[0]), "so");
}

/// One that fits is a picture beside one that does not, and at a width where
/// both do they both are.
#[test]
fn one_that_fits_is_a_picture_beside_one_that_does_not() {
    let md = "so $x$ and $y$ is it\n";
    let options = joining(true);
    let of = |width| {
        let l = Case::all(md, &[4, 15]).layout(width, &options);
        let widths = l.lines.iter().flat_map(|line| &line.inline);
        (texts(&l), widths.map(|p| p.width).collect::<Vec<_>>())
    };
    let blank = " ".repeat(15);
    assert_eq!(
        of(14),
        (vec!["so      and".into(), "$y$ is it".into()], vec![4])
    );
    let wide = vec!["so      and".into(), blank, "is it".into()];
    assert_eq!(of(15), (wide, vec![4, 15]));
}
