//! What pictures within a line of text (markdown 6, room-in-a-line) leave as
//! it is: a text without one, and a formula whose picture is wider than its
//! line or not one row high, which is its source.

mod common;
mod inline_common;
mod picture_common;

use common::{doc, texts};
use inline_common::{Case, within_lines};
use pathlamp_layout::{DrawnId, Glyphs, LayoutOptions, layout, layout_record};
use picture_common::{CONTEXTS, inside, sized, standing};

fn joining(join_lines: bool) -> LayoutOptions {
    LayoutOptions {
        join_lines,
        ..LayoutOptions::default()
    }
}

/// Texts with formulas in all that a formula can be in.
const TEXTS: [&str; 16] = [
    "Of $x$ and ($y+1$), it is $`z`$.\n",
    "$x$ is first, and last $$y$$\n",
    "so $x$$y$ joined\nover lines $z$  \nand $u$\\\n$v$ on\n",
    "so *$x$ in* **$y$** ~~a $z$~~\n",
    "a [link $x$](u) and [$y$](v) here\n",
    "日本 $x$ 語\t$y$\tb\n",
    "so $x$\u{301}ab $x +\ny$ is\n",
    "above\n$$x$$.\nbelow $y$\n",
    "## A *head* of $x$\n",
    "Set $x$ so\n===\n\ntext\n",
    "| a | $b$ |\n|---|---|\n| $x$ | so $y$ is |\n",
    "| a | $b$ |\n|--:|:-:|\n| $x$ | so $y$ is what it is about |\n| *$z$* | [$x$](u) |\n",
    "| $abc$ | $b$ | c | d |\n|---|---|---|---|\n| $x$ | y | averyveryverylongword | it |\n",
    "- $x$ a\n  - [ ] so $y$\n",
    "> [!NOTE]\n> of $x$\n",
    "a[^1]\n\n[^1]: note $x$\n",
];

/// The rows, classes, links and sources, to the letter.
#[test]
fn a_text_without_pictures_is_laid_out_as_it_was() {
    let mut out = String::new();
    let within = CONTEXTS
        .iter()
        .filter_map(|context| inside(context, TEXTS[2]));
    let all = TEXTS.iter().map(|&md| md.to_owned()).chain(within);
    for md in all {
        let d = doc(&md);
        assert!(!within_lines(&d).is_empty(), "{md:?}: the premise");
        for (width, join_lines) in [(12, true), (30, true), (30, false)] {
            out.push_str(&format!("{md:?} at {width} joined {join_lines}\n"));
            let l = layout(&d, width, &joining(join_lines), Glyphs::Unicode);
            for (n, line) in l.lines.iter().enumerate() {
                assert!(line.picture.is_none() && line.inline.is_empty());
                let (start, end) = (line.source.start.offset, line.source.end.offset);
                let runs = line.runs.iter().map(|run| {
                    let link = run.link.as_deref().unwrap_or_default();
                    format!("{}{link}{:?}", run.class, run.text)
                });
                let runs = runs.collect::<Vec<_>>().join(" ");
                let units = l.map.units(n);
                let units: Vec<_> = units
                    .map(|u| format!("{}+{}@{}", u.col, u.width, u.offset))
                    .collect();
                let units = units.join(" ");
                let block = &line.block;
                out.push_str(&format!("  {block} {start}..{end} {runs}\n    {units}\n"));
            }
        }
    }
    let want = include_str!("inline_pictures_none.txt");
    for (got, want) in out.lines().zip(want.lines()) {
        assert_eq!(got, want);
    }
    assert_eq!(out, want);
}

/// A row more or none is no picture of a line.
#[test]
fn a_formula_whose_picture_is_not_one_row_high_is_its_source() {
    for md in TEXTS {
        let d = doc(md);
        for rows in [0, 2, 7] {
            for width in [12, 40] {
                let mut options = joining(true);
                let plain = layout(&d, width, &options, Glyphs::Unicode);
                for (id, _) in within_lines(&d) {
                    options.drawings.insert(id, sized(4, rows));
                }
                let l = layout(&d, width, &options, Glyphs::Unicode);
                assert_eq!(l, plain, "{md:?} at {width}, {rows} rows");
            }
        }
    }
}

/// The line is what the containers leave of the width.
#[test]
fn a_formula_whose_picture_is_wider_than_its_line_is_its_source() {
    let one = "it is so $x + y$, then\n";
    let alone = [("", one, 0), ("# ", one, 2), ("a[^1]\n\n[^1]: ", one, 0)];
    let within = [
        ("> ", one, 2),
        ("- ", one, 2),
        ("- > ", one, 4),
        ("> - ", one, 4),
    ];
    for (before, text, prefix) in alone.into_iter().chain(within) {
        let md = format!("{before}{text}");
        for width in [12, 17, 40] {
            let line = width - prefix;
            let options = joining(true);
            for cols in [line + 1, line + 2, 300] {
                let case = Case::all(&md, &[cols]);
                let plain = layout(&case.document, width, &options, Glyphs::Unicode);
                let l = case.layout(width, &options);
                assert_eq!(l, plain, "{md:?} at {width}, {cols} columns");
                case.assert_parts(&l, width, &options);
            }
        }
    }
}

/// A picture is of the span that begins at its place in the block, and of no
/// other block's.
#[test]
fn a_picture_of_a_place_where_no_formula_begins_is_nowhere() {
    let md = "so $x$ is\n\n> - so *$y$* is\n\n| a | b |\n|---|---|\n| c | $z$ |\n";
    let d = doc(md);
    let formulas = within_lines(&d);
    assert_eq!(formulas.len(), 3, "the premise");
    let plain = layout(&d, 40, &joining(true), Glyphs::Unicode);
    for block in ["b1", "b2", "b2.1", "b2.1.1", "b2.1.1.1", "b3", "b9"] {
        for at in 0..=md.len() {
            let id = DrawnId {
                block: block.to_owned(),
                span: Some(at),
            };
            if formulas.iter().any(|(of, _)| *of == id) {
                continue;
            }
            let mut options = joining(true);
            options.drawings.insert(id, sized(9, 1));
            let l = layout(&d, 40, &options, Glyphs::Unicode);
            assert_eq!(l, plain, "{block} at {at}");
        }
    }
}

/// The record of a row whose value is narrower than the picture.
#[test]
fn in_a_record_one_wider_than_the_value_is_its_source() {
    let d = doc("| name | b |\n|---|---|\n| c | so $z$ is |\n");
    let [(id, _)] = &within_lines(&d)[..] else {
        panic!("the premise");
    };
    let mut options = joining(true);
    let record = |options: &LayoutOptions| layout_record(&d, "b1", 1, 20, options, Glyphs::Unicode);
    let plain = record(&options);
    // The label, the bar and the blanks beside it take 7.
    options.drawings.insert(id.clone(), sized(14, 1));
    assert_eq!(record(&options), plain);
}

/// `$$x$$` on a line of its own has its room, one row high as any.
#[test]
fn a_formula_on_lines_of_its_own_with_a_picture_of_one_row_has_a_room() {
    let case = Case::new("so\n$$x$$\nit\n", &[]);
    let mut options = joining(true);
    let rooms = standing(&case.document);
    options.drawings.insert(rooms[0].0.clone(), sized(4, 1));
    let l = case.layout(40, &options);
    assert_eq!(texts(&l), ["so", "      ", "it"]);
    assert!(l.lines[1].picture.is_some());
    assert!(l.lines.iter().all(|line| line.inline.is_empty()));
}
