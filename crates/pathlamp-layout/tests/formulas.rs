//! Formulas that are not drawn are laid out as they are written, in classes
//! of their own (markdown 6, formulas-in-the-model): with the rows, the cells
//! and the places they had when the model knew no formulas.

mod common;
#[path = "../../../test-support/formulas.rs"]
mod written;

use common::{doc, lay, texts};
use pathlamp_layout::{Cell, Glyphs, Layout, LayoutOptions, Line, layout};
use pathlamp_text::{WidthOptions, grapheme_width, graphemes};
use proptest::prelude::*;
use written::{Form, Written, documents, restored};

/// The text and the class of each run of the document's `line`.
fn runs(md: &str, line: usize) -> Vec<(String, String)> {
    let runs = lay(&doc(md)).lines[line].runs.clone();
    runs.into_iter().map(|r| (r.text, r.class)).collect()
}

/// The class of the only run of `md` whose text is `text`.
fn class_of(md: &str, text: &str) -> String {
    let layout = lay(&doc(md));
    let mut found = layout
        .lines
        .iter()
        .flat_map(|line| &line.runs)
        .filter(|run| run.text.trim() == text);
    let run = found
        .next()
        .unwrap_or_else(|| panic!("no run {text:?} in {:?}", layout.lines));
    assert_eq!(found.next(), None, "{md:?}");
    run.class.clone()
}

#[test]
fn a_formula_in_text_has_the_class_math_inline() {
    let run = |text: &str, class: &str| (text.to_string(), class.to_string());
    assert_eq!(
        runs("a $x$ b", 0),
        [
            run("a ", "text"),
            run("$x$", "math.inline"),
            run(" b", "text")
        ]
    );
    for (md, formula) in [
        ("a $$x$$ b", "$$x$$"),
        ("a $`x`$ b", "$`x`$"),
        ("*a $x$ b*", "$x$"),
        ("- $x$ b", "$x$"),
        ("> $x$ b", "$x$"),
        ("| h | i |\n|---|---|\n| $x$ | b |", "$x$"),
    ] {
        assert_eq!(class_of(md, formula), "math.inline", "{md:?}");
    }
    assert_eq!(class_of("## a $x$", "$x$"), "heading.2.math.inline");
}

#[test]
fn a_formula_in_a_link_is_a_part_of_the_link() {
    let layout = lay(&doc("[a $x$ b](u)"));
    let links: Vec<_> = layout.lines[0].runs.iter().map(|r| &r.link).collect();
    assert_eq!(links, vec![&Some("l1".to_string()); 3]);
}

#[test]
fn a_formula_alone_has_the_class_math_block() {
    for md in ["$$x$$", "a\n\n$$x$$\n\nb", "- a\n\n  $$x$$", "> $$x$$"] {
        assert_eq!(class_of(md, "$$x$$"), "math.block", "{md:?}");
    }
}

#[test]
fn a_formula_in_a_fence_has_the_class_math_block_in_the_frame_of_code() {
    let md = "```math\nx_1 + y_1\n```";
    assert_eq!(class_of(md, "x_1 + y_1"), "math.block");
    let shown = texts(&lay(&doc(md)));
    assert!(shown[0].starts_with("┌ math ─"), "{shown:?}");
    assert!(shown[1].starts_with("│ x_1 + y_1 "), "{shown:?}");
    assert!(shown[2].starts_with("└─"), "{shown:?}");
}

#[test]
fn a_formula_is_shown_as_it_is_written() {
    for md in [
        "a $a_1 + b_1$ b",
        "a $`x_1 *y*`$ b",
        "$$x \\_ [a](b) \\\\ &amp;$$",
        "$$x$$",
    ] {
        assert_eq!(texts(&lay(&doc(md))), [md]);
    }
}

/// One cell of a row: what it shows, how, and where that is written.
#[derive(Debug, PartialEq)]
struct Shown {
    text: String,
    class: String,
    link: Option<String>,
    source: Option<usize>,
}

fn shown(layout: &Layout, line: usize) -> Vec<Shown> {
    let mut col = 0;
    let mut out = Vec::new();
    for run in &layout.lines[line].runs {
        for text in graphemes(&run.text) {
            out.push(Shown {
                text: text.to_string(),
                class: run.class.clone(),
                link: run.link.clone(),
                source: layout.map.to_source(Cell { line, col }),
            });
            col += grapheme_width(text, WidthOptions::default());
        }
    }
    out
}

/// Whether `class` is what a cell has that had the class `before` when there
/// were no formulas.
fn is_class(cell: &Shown, before: &str, written: &Written) -> bool {
    let own = |formula: &&written::Formula| {
        cell.source
            .is_some_and(|source| formula.source.contains(&source))
    };
    match written.formulas.iter().find(own).map(|f| f.form) {
        // Of a blank there is nothing to see.
        _ if cell.text == " " => true,
        Some(Form::Inline) => cell.class.ends_with("math.inline"),
        Some(Form::Alone) => cell.class == "math.block",
        Some(Form::Fenced) if before == "code.block" => cell.class == "math.block",
        _ => cell.class == before,
    }
}

fn place(line: &Line) -> (usize, usize, &str, Option<usize>) {
    let (start, end) = (line.source.start.offset, line.source.end.offset);
    (start, end, &line.block, line.row)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(768))]

    /// The rows of a document with formulas are those of `plain`, which a
    /// parser that knows no formulas reads as the same document, but for
    /// markdown within a formula: there it has a letter for each mark
    /// (`test-support/formulas.rs`), and shows the letter where the mark must be.
    #[test]
    fn a_document_with_formulas_has_the_rows_it_had(
        written in documents(),
        width in 1usize..100,
        join_lines in any::<bool>(),
        code_line_numbers in any::<bool>(),
        ascii in any::<bool>(),
    ) {
        let options = LayoutOptions {
            join_lines,
            code_line_numbers,
            ..LayoutOptions::default()
        };
        let glyphs = if ascii { Glyphs::Ascii } else { Glyphs::Unicode };
        let lay = |md: &str| layout(&doc(md), width, &options, glyphs);
        let with = lay(&written.md);
        let before = lay(&written.plain);
        let rows: Vec<String> = texts(&before).iter().map(|row| restored(row)).collect();
        prop_assert_eq!(texts(&with), rows, "{:?}", written.md);
        for (line, (l, b)) in with.lines.iter().zip(&before.lines).enumerate() {
            prop_assert_eq!(place(l), place(b));
            let units = |layout: &Layout| layout.map.units(line).collect::<Vec<_>>();
            prop_assert_eq!(units(&with), units(&before));
            for (cell, b) in shown(&with, line).iter().zip(shown(&before, line)) {
                prop_assert_eq!((&cell.link, cell.source), (&b.link, b.source));
                prop_assert!(is_class(cell, &b.class, &written), "{:?} was {:?}", cell, b);
            }
        }
        prop_assert_eq!(with.tables, before.tables);
        prop_assert_eq!(with.code_blocks, before.code_blocks);
    }
}
