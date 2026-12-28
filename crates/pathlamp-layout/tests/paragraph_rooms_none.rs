//! What the rooms of formulas in a paragraph (markdown 6,
//! formula-in-a-paragraph) leave as it is: a paragraph without a picture, and
//! every formula that does not begin its line and end one, or is in other
//! markup.

mod common;
mod picture_common;

use common::{doc, texts};
use pathlamp_layout::{DrawnId, Glyphs, LayoutOptions, layout};
use picture_common::{CONTEXTS, PARAGRAPHS, inside, paragraph, sized, spans, standing};

fn joining(join_lines: bool) -> LayoutOptions {
    LayoutOptions {
        join_lines,
        ..LayoutOptions::default()
    }
}

/// The rows, classes and sources of paragraphs with formulas in every
/// container, to the letter.
#[test]
fn a_paragraph_without_pictures_is_laid_out_as_it_was() {
    let mut out = String::new();
    let alone = PARAGRAPHS.iter().map(|pieces| paragraph(pieces));
    let within = CONTEXTS.iter().flat_map(|context| {
        let some = [0, 1, 5].into_iter();
        some.filter_map(|n| inside(context, &paragraph(PARAGRAPHS[n])))
    });
    let lazy = ["> above\n$$x$$\nbelow\n", "above  \n  $$x$$\\\nbelow\r\n"];
    for md in alone.chain(within).chain(lazy.map(str::to_owned)) {
        for join_lines in [true, false] {
            out.push_str(&format!("{md:?} joined {join_lines}\n"));
            let l = layout(&doc(&md), 16, &joining(join_lines), Glyphs::Unicode);
            assert!(l.lines.iter().all(|line| line.picture.is_none()));
            for line in l.lines {
                let (start, end) = (line.source.start.offset, line.source.end.offset);
                let runs = line.runs.iter();
                let runs: Vec<_> = runs.map(|r| format!("{}{:?}", r.class, r.text)).collect();
                let runs = runs.join(" ");
                out.push_str(&format!("  {} {start}..{end} {runs}\n", line.block));
            }
        }
    }
    let want = include_str!("paragraph_rooms_none.txt");
    for (got, want) in out.lines().zip(want.lines()) {
        assert_eq!(got, want);
    }
    assert_eq!(out, want);
}

/// Text before it or after it on its line, a full stop too; within emphasis or
/// a link; in a heading and in a table's cell; and other marks than `$$`.
const KEPT: [&str; 28] = [
    "so $$x$$\nbelow\n",
    "above\nso $$x$$\n",
    "above\n$$x$$ is\nbelow\n",
    "above\n$$x$$.\nbelow\n",
    "above\n$$x$$,\nbelow\n",
    "$$x$$.\n",
    "above\n($$x$$)\nbelow\n",
    "above\nso $$x\n+y$$\nbelow\n",
    "above\n$$x\n+y$$ is\nbelow\n",
    "above\n$$x$$ $$y$$\nbelow\n",
    "above\n$$x$$<br>\nbelow\n",
    "above\n<b>$$x$$\nbelow</b>\n",
    "above\n`c`$$x$$\nbelow\n",
    "above *all\n$$x$$\nbelow*\n",
    "*$$x$$*\nbelow\n",
    "above\n**$$x$$**\nbelow\n",
    "above ~~all\n$$x$$\nbelow~~\n",
    "above [all\n$$x$$\nbelow](u)\n",
    "above\n[$$x$$](u)\nbelow\n",
    "above\n$$x$$\n---\n",
    "above\n$$x$$\nbelow\n===\n",
    "## $$x$$\n",
    "| a | b |\n|---|---|\n| $$x$$ | $$y$$ |\n",
    "above\n$x$\nbelow\n",
    "above\n$`x`$\nbelow\n",
    "> above\n> $$x$$.\n> below\n",
    "- so $$x$$\n  below\n",
    // The mark of a hard break is no blank.
    "above\n$$x$$\\\nbelow\n",
];

#[test]
fn a_formula_that_is_not_on_lines_of_its_own_keeps_its_source() {
    for md in KEPT {
        for md in [md.to_owned(), md.replace('\n', "\r\n")] {
            let d = doc(&md);
            assert_eq!(standing(&d), [], "{md:?}: the premise");
            let found = spans(&d);
            assert!(!found.is_empty(), "{md:?}: the premise");
            for join_lines in [true, false] {
                let mut options = joining(join_lines);
                let plain = layout(&d, 40, &options, Glyphs::Unicode);
                let pictures = found.iter().map(|(id, _)| (id.clone(), sized(9, 3)));
                options.drawings.extend(pictures);
                let l = layout(&d, 40, &options, Glyphs::Unicode);
                assert_eq!(texts(&l), texts(&plain), "{md:?}");
                assert_eq!(l, plain, "{md:?}");
            }
        }
    }
}

/// A picture is of the span that begins at its place, and of no other block's.
#[test]
fn a_picture_of_a_place_where_no_formula_begins_makes_no_room() {
    let md = "above\n$$x$$\nbelow\n\n> above\n> $$y$$\n";
    let d = doc(md);
    let formulas = standing(&d);
    assert_eq!(formulas.len(), 2, "the premise");
    let plain = layout(&d, 40, &joining(true), Glyphs::Unicode);
    for block in ["b1", "b2", "b2.1", "b9"] {
        for at in 0..=md.len() {
            let id = DrawnId {
                block: block.to_owned(),
                span: Some(at),
            };
            if formulas.iter().any(|(of, _)| *of == id) {
                continue;
            }
            let mut options = joining(true);
            options.drawings.insert(id, sized(9, 3));
            let l = layout(&d, 40, &options, Glyphs::Unicode);
            assert_eq!(l, plain, "{block} at {at}");
        }
    }
}
