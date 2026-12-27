//! What is drawn over the text is drawn over its colours, in markdown shown
//! as it is written as in a source file (markdown 6,
//! markdown-source-colours): the cursor's line bold, and a search match, the
//! selection, the column cursor and the link chosen reversed, each on the
//! same colour and attributes as without it.

mod source_colours_common;

use std::ops::Range;

use pathlamp_theme::{Style, Underline};
use pathlamp_tui::Size;
use serde_json::json;
use source_colours_common::*;

/// Room for the whole text.
const SIZE: Size = Size {
    width: 60,
    height: 18,
};

const TEXT: &str = "\
start

## Head with *more*
some *slanted*, **strong** and `code` words
a [link](a.md) and **a [bold one
over two](b.md) lines**

```rust
fn main() {}
```

<div>
***

end
";

const PIECES: [(&str, &str); 14] = [
    ("## Head with *more*", "heading.2"),
    ("*slanted*", "emphasis"),
    ("**strong**", "strong"),
    ("`code`", "code.inline"),
    ("[link](a.md)", "link+link"),
    ("**a [bold one\nover two](b.md) lines**", "strong"),
    ("[bold one\nover two](b.md)", "strong+link"),
    ("```rust\nfn main() {}\n```", "code.frame"),
    ("rust", "code.lang"),
    ("fn main() {}", "code.block"),
    ("fn", "token.keyword"),
    ("main", "token.function"),
    // What the highlighter calls the rest is not of this story.
    ("<div>\n***", "html.block"),
    ("end", "plain"),
];

fn shown() -> Viewer {
    let mut v = written(TEXT, SIZE);
    v.settle();
    v
}

/// The line `line` of the text, from 1, without its ending.
fn line(line: usize) -> Range<usize> {
    let start: usize = TEXT
        .split_inclusive('\n')
        .take(line - 1)
        .map(str::len)
        .sum();
    start..start + TEXT.lines().nth(line - 1).unwrap().len()
}

fn column(v: &mut Viewer, enabled: bool) {
    v.ok("view.column", json!({"enabled": enabled}));
}

#[test]
fn the_cursors_line_is_bold_over_every_colour() {
    let mut v = shown();
    for theme in THEMES {
        v.theme(theme);
        for line in 1..=TEXT.lines().count() {
            v.go_to(line);
            assert_painted(&mut v, theme, TEXT, &PIECES);
        }
    }
}

/// The match goes over the marks of each, and past them.
#[test]
fn a_search_match_is_reversed_over_the_colours() {
    let mut v = shown();
    for enabled in [false, true] {
        column(&mut v, enabled);
        for pattern in [
            "Head with *mo",
            "ed*, **st",
            "g** and `c",
            "a [li",
            "](a.md) and",
            "div",
        ] {
            v.ok("search.start", json!({"pattern": pattern, "mode": "plain"}));
            v.ok("search.accept", json!({}));
            let place = place_of(TEXT, pattern);
            assert_painted_over(&mut v, "dark", TEXT, &PIECES, &[place]);
        }
    }
    v.ok("search.clear", json!({}));
    column(&mut v, false);
    assert_painted(&mut v, "dark", TEXT, &PIECES);
}

#[test]
fn the_selection_is_reversed_over_the_colours() {
    for number in [3, 4, 5, 9] {
        let mut v = shown();
        v.go_to(number);
        v.ok("sel.start", json!({"mode": "line"}));
        assert_painted_over(&mut v, "dark", TEXT, &PIECES, &[line(number)]);
        v.ok("sel.clear", json!({}));
        assert_painted(&mut v, "dark", TEXT, &PIECES);
    }
}

#[test]
fn characters_selected_in_the_cursor_mode_are_reversed_over_the_colours() {
    let mut v = shown();
    let from = place_of(TEXT, "*slanted*").start - line(4).start + 1;
    v.ok("view.cursor", json!({"line": 4, "col": from}));
    column(&mut v, true);
    v.ok("view.cursor", json!({"line": 4, "col": from}));
    v.ok("sel.start", json!({"mode": "char"}));
    v.ok("view.cursor", json!({"line": 4, "col": from + 14}));
    let selected = line(4).start + from - 1..line(4).start + from + 14;
    assert_painted_over(&mut v, "dark", TEXT, &PIECES, &[selected]);
}

#[test]
fn the_column_cursor_is_reversed_over_the_colours() {
    let mut v = shown();
    column(&mut v, true);
    for number in [3, 4, 5, 6, 9] {
        for col in (1..=line(number).len()).step_by(3) {
            v.ok("view.cursor", json!({"line": number, "col": col}));
            assert_painted(&mut v, "dark", TEXT, &PIECES);
            let at = line(number).start + col - 1;
            assert!(v.drawn()[&at].style.reverse, "line {number}, column {col}");
        }
    }
}

/// The link chosen is reversed whole, on both of its lines, and keeps its
/// colour, its underline and what it is in.
#[test]
fn the_link_chosen_is_reversed_over_its_colours() {
    for enabled in [false, true] {
        let mut v = shown();
        column(&mut v, enabled);
        for link in ["[link](a.md)", "[bold one\nover two](b.md)"] {
            v.ok("view.goto", json!({"target": "link", "direction": "next"}));
            let place = place_of(TEXT, link);
            for theme in THEMES {
                v.theme(theme);
                assert_painted_over(&mut v, theme, TEXT, &PIECES, std::slice::from_ref(&place));
            }
            v.theme("dark");
        }
    }
}

/// A label stands in the first cells of its link and is not of its colour;
/// only the link's underline is under it, as in the rendered view.
#[test]
fn a_hints_label_is_not_coloured() {
    let mut v = shown();
    v.go_to(1);
    let shown = v.drawn();
    v.ok("hints.show", json!({}));
    let label = Style {
        bold: true,
        underline: Underline::Single,
        reverse: true,
        ..Default::default()
    };
    for (link, class) in [
        ("[link](a.md)", "link+link"),
        ("[bold one\nover", "strong+link"),
    ] {
        let at = place_of(TEXT, link).start;
        assert_eq!(v.style(shown[&at].cell), label, "{link}: {:#?}", v.screen());
        // The rest of the link is as it was.
        assert_eq!(
            v.style(shown[&(at + 4)].cell),
            look("dark", class),
            "{link}"
        );
    }
}
