//! What is drawn over a formula is drawn over the colours of its TeX, in both
//! views, as over other code (markdown 6, tex-colours): the cursor's line
//! bold, and a search match, the selection, the column cursor and the link
//! chosen reversed, each on the same colour as without it; and the label of a
//! hint, which has no colour, is whole.

mod source_colours_common;
mod tex_colours_common;

use std::collections::BTreeMap;
use std::ops::Range;

use pathlamp_theme::{Style, Underline};
use pathlamp_tui::Viewing;
use serde_json::json;
use source_colours_common::*;
use tex_colours_common::*;

const TEXT: &str = "\
start

so $\\alpha_1 + b^2$ is it

$$
\\frac{a}{b} + 3
$$

```math
x_1 = \\beta
```

to [the $\\gamma_4 + c$ here](a.md) it

end
";

fn formulas() -> Vec<Place> {
    let linked = Formula {
        written: "$\\gamma_4 + c$",
        tex: "\\gamma_4 + c",
        class: "math.inline+link",
    };
    places_of_formulas(
        TEXT,
        &[
            inline("$\\alpha_1 + b^2$", "\\alpha_1 + b^2"),
            block("$$\n\\frac{a}{b} + 3\n$$", "\\frac{a}{b} + 3"),
            block("```math\nx_1 = \\beta\n```", "x_1 = \\beta"),
            linked,
        ],
    )
}

/// A viewer on [`TEXT`], in its colours, on its first line: rendered, or as
/// it is `written`.
fn shown(written: bool) -> Viewer {
    let mut v = viewer(TEXT, TALL);
    if written {
        v.write_out();
    }
    v.settle();
    assert_formulas_painted(&mut v, "dark", TEXT, &formulas());
    v
}

/// The characters of the screen look as `before`, but bold where they are on
/// the cursor's row, and those in `reversed`, and no others but the one under
/// the column cursor, reversed.
#[track_caller]
fn assert_over(v: &mut Viewer, before: &BTreeMap<usize, Drawn>, reversed: &Range<usize>) {
    let after = v.drawn();
    let shown = |drawn: &BTreeMap<usize, Drawn>| -> Vec<(usize, String)> {
        let cells = drawn.values();
        cells.map(|cell| (cell.at, cell.text.clone())).collect()
    };
    assert_eq!(shown(&after), shown(before), "the text moved");
    for (at, cell) in &after {
        let was = before[at].style;
        let expected = Style {
            bold: cell.on_cursor || was.bold && !before[at].on_cursor,
            reverse: cell.at_cursor || reversed.contains(at),
            ..was
        };
        let blank = cell.text.trim().is_empty() && !cell.style.reverse && !expected.reverse;
        assert!(
            cell.style == expected || blank,
            "{:?} at {at} should be {expected:?}: {:?}",
            cell.text,
            cell.style
        );
    }
}

#[test]
fn a_search_match_is_reversed_over_the_colours_of_tex() {
    for written in [false, true] {
        let mut v = shown(written);
        let before = v.drawn();
        for pattern in [
            "pha_1 + b",
            "$\\alp",
            "a}{b} + 3",
            "1 = \\be",
            "mma_4 + c$ he",
        ] {
            v.ok("search.start", json!({"pattern": pattern, "mode": "plain"}));
            v.ok("search.accept", json!({}));
            assert_over(&mut v, &before, &place_of(TEXT, pattern));
        }
    }
}

#[test]
fn the_selection_and_the_cursors_line_are_over_the_colours_of_tex() {
    for written in [false, true] {
        for line in [
            "so $\\alpha_1 + b^2$ is it",
            "\\frac{a}{b} + 3",
            "x_1 = \\beta",
        ] {
            let mut v = shown(written);
            let before = v.drawn();
            let place = place_of(TEXT, line);
            v.go_to(TEXT[..place.start].matches('\n').count() + 1);
            let on_cursor = v.drawn();
            assert!(on_cursor[&place.start].on_cursor, "the premise");
            assert_over(&mut v, &before, &(0..0));
            v.ok("sel.start", json!({"mode": "line"}));
            // The rendered row has all of the block that is on it.
            let selected = v.drawn();
            for (at, cell) in selected
                .range(place.clone())
                .filter(|(_, cell)| !cell.at_cursor)
            {
                let expected = Style {
                    reverse: true,
                    ..on_cursor[at].style
                };
                assert_eq!(cell.style, expected, "{:?} at {at}", cell.text);
            }
            v.ok("sel.clear", json!({}));
            assert_over(&mut v, &before, &(0..0));
        }
    }
}

#[test]
fn the_column_cursor_is_reversed_over_the_colours_of_tex() {
    for written in [false, true] {
        let mut v = shown(written);
        let before = v.drawn();
        v.ok("view.column", json!({"enabled": true}));
        let row = "so $\\alpha_1 + b^2$ is it";
        let start = place_of(TEXT, row).start;
        for col in 1..=row.len() {
            v.ok("view.cursor", json!({"line": 3, "col": col}));
            let at = start + col - 1;
            assert!(v.drawn()[&at].style.reverse, "column {col}");
            assert_over(&mut v, &before, &(at..at + 1));
        }
    }
}

#[test]
fn a_link_that_is_chosen_is_reversed_over_the_colours_of_the_tex_in_it() {
    for written in [false, true] {
        let mut v = shown(written);
        let before = v.drawn();
        v.ok("view.goto", json!({"target": "link", "direction": "next"}));
        let link = "[the $\\gamma_4 + c$ here](a.md)";
        assert_over(&mut v, &before, &place_of(TEXT, link));
    }
}

/// The label is on the first cells of the link. It is as long as the TeX goes
/// under it.
#[test]
fn a_hints_label_is_whole_over_the_colours_of_tex() {
    let links: String = (0..12)
        .map(|n| format!("- [$\\alpha_1 + {n}$ b](to{n}.md)\n"))
        .collect();
    let text = format!("start\n\n{links}\nend\n");
    let label = Style {
        bold: true,
        underline: Underline::Single,
        reverse: true,
        ..Default::default()
    };
    for written in [false, true] {
        let mut v = viewer(&text, TALL);
        if written {
            v.write_out();
        }
        v.settle();
        let before = v.drawn();
        v.view.view_mut().set_hint_alphabet("jk");
        v.ok("hints.show", json!({}));
        for n in 0..12 {
            let link = place_of(&text, &format!("[$\\alpha_1 + {n}$ b]")).start;
            let start = if written { link } else { link + 1 };
            // The premise: the command of the TeX has its colour.
            let alpha = before[&(link + 2)].style;
            assert_eq!(alpha, look("dark", "token.keyword+link"));
            let row = v.screen()[usize::from(before[&start].cell.1)].clone();
            for at in start..start + 4 {
                let cell = &before[&at];
                assert_eq!(v.style(cell.cell), label, "{row:?} at {}", at - start);
            }
            let after = start + 4..link + 12;
            for at in after {
                let cell = &before[&at];
                assert_eq!(v.style(cell.cell), cell.style, "{row:?} at {}", at - start);
            }
        }
        v.ok("hints.cancel", json!({}));
        assert_eq!(v.drawn(), before);
    }
}
