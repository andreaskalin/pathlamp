//! An image that is not drawn says that it is one: `[image: alt]`, and
//! `[image]` when there is no alt text.

mod common;

use common::{doc, texts, width};
use pathlamp_layout::{Glyphs, Layout, LayoutOptions, layout};

fn lay_at(md: &str, columns: usize) -> Layout {
    layout(
        &doc(md),
        columns,
        &LayoutOptions::default(),
        Glyphs::Unicode,
    )
}

/// The lines that show something.
fn shown(md: &str) -> Vec<String> {
    texts(&lay_at(md, 80))
        .into_iter()
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty())
        .collect()
}

/// All that is shown of images, in the class `image` or one of a heading,
/// without its blanks.
fn image_text(l: &Layout) -> String {
    l.lines
        .iter()
        .flat_map(|line| &line.runs)
        .filter(|run| run.class == "image" || run.class.ends_with(".image"))
        .flat_map(|run| run.text.chars())
        .filter(|c| !c.is_whitespace())
        .collect()
}

#[test]
fn in_a_sentence() {
    assert_eq!(shown("x ![a](i.png) y"), ["x [image: a] y"]);
}

#[test]
fn alone_in_a_paragraph() {
    assert_eq!(shown("![a b](i.png)"), ["[image: a b]"]);
}

#[test]
fn two_on_a_line() {
    assert_eq!(shown("![a](i.png)![b](j.png)"), ["[image: a][image: b]"]);
}

#[test]
fn an_empty_alt_text() {
    assert_eq!(shown("x ![](i.png) y"), ["x [image] y"]);
    assert_eq!(shown("![](i.png)"), ["[image]"]);
    // Nothing of this alt text is shown either.
    assert_eq!(shown("![![](j.png)](i.png)"), ["[image]"]);
}

#[test]
fn a_reference_image() {
    for md in [
        "![a][r]\n\n[r]: i.png",
        "![a][]\n\n[a]: i.png",
        "![a]\n\n[a]: i.png",
    ] {
        assert_eq!(shown(md), ["[image: a]"], "{md:?}");
    }
    assert_eq!(shown("![][r]\n\n[r]: i.png"), ["[image]"]);
}

#[test]
fn emphasis_and_code_in_the_alt_text() {
    assert_eq!(shown("![*a* **b** `c` ~~d~~](i.png)"), ["[image: a b c d]"]);
}

#[test]
fn an_image_within_an_image_says_it_once() {
    assert_eq!(shown("![![x](x)x](y)"), ["[image: xx]"]);
}

#[test]
fn in_a_heading() {
    for md in ["# T ![a](i.png)", "T ![a](i.png)\n===", "### T ![a](i.png)"] {
        let lines = shown(md);
        assert!(lines[0].contains("T [image: a]"), "{md:?}: {lines:?}");
    }
}

#[test]
fn what_is_added_in_a_heading_is_of_the_headings_class() {
    for md in [
        "## ![a](i.png)",
        "## ![](i.png) t",
        "> ## t ![a](i.png)",
        "## a long title ![and a long alt text](i.png)",
    ] {
        for columns in [1, 9, 80] {
            let l = lay_at(md, columns);
            let runs = l.lines.iter().flat_map(|line| &line.runs);
            for run in runs.filter(|run| {
                !matches!(run.class.as_str(), "quote.bar" | "prefix")
                    && !run.class.ends_with(".prefix")
            }) {
                assert!(
                    run.class == "heading.2" || run.class == "heading.2.image",
                    "{md:?} at {columns}: {run:?}"
                );
            }
        }
    }
}

#[test]
fn in_a_list_and_a_task() {
    assert_eq!(
        shown("- ![a](i.png)\n- ![](i.png)"),
        ["• [image: a]", "• [image]"]
    );
    assert_eq!(shown("1. ![a](i.png)"), ["1. [image: a]"]);
    assert_eq!(shown("- [ ] ![a](i.png)"), ["• ☐ [image: a]"]);
}

#[test]
fn in_a_quote_and_an_alert() {
    let quote = shown("> x ![a](i.png)");
    assert!(quote[0].ends_with("x [image: a]"), "{quote:?}");
    let alert = shown("> [!NOTE]\n> ![a](i.png)");
    assert!(alert.iter().any(|l| l.ends_with("[image: a]")), "{alert:?}");
}

#[test]
fn in_a_table_cell_with_the_column_wide_enough() {
    let lines = shown("| h | i |\n|---|---|\n| ![ab](i.png) | ![](i.png) |");
    let row = lines.last().unwrap();
    assert!(row.contains("[image: ab] │ [image]"), "{lines:?}");
}

#[test]
fn in_a_footnote() {
    let lines = shown("x[^n]\n\n[^n]: see ![a](i.png)");
    assert!(
        lines.iter().any(|l| l.ends_with("see [image: a]")),
        "{lines:?}"
    );
}

#[test]
fn with_ascii_glyphs() {
    let l = layout(
        &doc("- ![a](i.png)"),
        80,
        &LayoutOptions::default(),
        Glyphs::Ascii,
    );
    assert_eq!(texts(&l), ["* [image: a]"]);
}

#[test]
fn a_line_ending_in_the_alt_text_ends_the_line() {
    for join_lines in [true, false] {
        let options = LayoutOptions {
            join_lines,
            ..LayoutOptions::default()
        };
        let l = layout(&doc("x ![a\nb](i.png) y"), 80, &options, Glyphs::Unicode);
        assert_eq!(texts(&l), ["x [image: a", "b] y"], "join {join_lines}");
    }
}

#[test]
fn it_is_wrapped_as_text() {
    assert_eq!(
        texts(&lay_at("see ![one two](i.png) now", 8)),
        ["see", "[image:", "one two]", "now"]
    );
}

/// Each document with what its images show, without blanks.
const EVERYWHERE: &[(&str, &str)] = &[
    ("see ![ab cd](i.png) now", "[image:abcd]"),
    ("see ![](i.png) now", "[image]"),
    ("![日本語 の図](i.png)", "[image:日本語の図]"),
    ("![a](i.png)![](i.png)", "[image:a][image]"),
    ("# T ![ab](i.png)", "[image:ab]"),
    ("T ![ab](i.png)\n---", "[image:ab]"),
    ("- ![ab](i.png)\n  - ![](i.png)", "[image:ab][image]"),
    ("10. [x] ![ab](i.png)", "[image:ab]"),
    ("> > ![ab](i.png)", "[image:ab]"),
    ("> [!TIP]\n> - ![ab](i.png)", "[image:ab]"),
    (
        "| h |\n|---|\n| ![ab cd](i.png) |\n| ![](i.png) |",
        "[image:abcd][image]",
    ),
    ("x[^n]\n\n[^n]: ![ab](i.png)", "[image:ab]"),
    ("[![ab](i.png)](u.md)", "[image:ab]"),
];

#[test]
fn at_every_width() {
    for (md, want) in EVERYWHERE {
        for columns in 1..=40 {
            let l = lay_at(md, columns);
            assert_eq!(image_text(&l), *want, "{md:?} at {columns}");
        }
    }
}

#[test]
fn what_is_added_is_within_the_width() {
    for md in [
        "see ![ab cd](i.png) now",
        "![日本語 の図](i.png)",
        "![a](i.png)![](i.png)",
    ] {
        for columns in 2..=30 {
            let l = lay_at(md, columns);
            for line in &l.lines {
                assert!(width(line) <= columns, "{md:?} at {columns}: {line:?}");
            }
        }
    }
}

#[test]
fn an_html_image_stays_the_text_it_is() {
    assert_eq!(
        shown("x <img src=i.png alt=a> y"),
        ["x <img src=i.png alt=a> y"]
    );
}
