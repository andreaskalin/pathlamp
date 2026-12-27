//! The colours of markdown shown as it is written follow the characters,
//! not the columns (markdown 6, markdown-source-colours): over lines and
//! rows, with other line endings, tabs, wide and combining characters, and
//! in lines longer than the screen, wrapped, scrolled and laid out in
//! pieces.

mod source_colours_common;

use pathlamp_tui::Size;
use serde_json::json;
use source_colours_common::*;

const NARROW: Size = Size {
    width: 24,
    height: 30,
};

#[test]
fn emphasis_and_links_over_two_lines_are_coloured_on_both() {
    assert_colours(
        "some *emphasis\nover two* lines, **strong  \nafter a break** and `code\nspan` and\n\
         a [link\nover lines](a.md\n\"title\") here\n\nend\n",
        &[
            ("*emphasis\nover two*", "emphasis"),
            ("**strong  \nafter a break**", "strong"),
            ("`code\nspan`", "code.inline"),
            ("[link\nover lines](a.md\n\"title\")", "link+link"),
        ],
    );
}

#[test]
fn crlf_line_endings_move_nothing() {
    assert_colours(
        "---\r\nt: 1\r\n---\r\n\r\n## Head\r\n\r\nsome *em\r\nover* lines\r\n\r\n\
         Setext\r\n===\r\n\r\n```nolang\r\ncode\r\n```\r\n\r\n<p>\r\nraw\r\n</p>\r\n\r\nend\r\n",
        &[
            ("---\r\nt: 1\r\n---", "token.comment"),
            ("## Head", "heading.2"),
            ("*em\r\nover*", "emphasis"),
            ("Setext\r\n===", "heading.1"),
            ("```nolang\r\n", "code.frame"),
            ("nolang", "code.lang"),
            ("code\r\n", "code.block"),
            ("```\r\n\r\n<", "code.frame"),
            ("<p>\r\nraw\r\n</p>", "html.block"),
        ],
    );
}

#[test]
fn wide_and_combining_characters_are_coloured_whole() {
    let text = "\u{6f22}\u{5b57} *\u{6f22}\u{5b57} e\u{301}x* \u{e9} **\u{1f600}!** \
                `\u{5b57}` a\n\n# \u{6f22} \u{5b57}\n\n```nolang\n\u{6f22} = \u{5b57}\n```\n\nend\n";
    assert_colours(
        text,
        &[
            ("*\u{6f22}\u{5b57} e\u{301}x*", "emphasis"),
            ("**\u{1f600}!**", "strong"),
            ("`\u{5b57}`", "code.inline"),
            ("# \u{6f22} \u{5b57}", "heading.1"),
            ("```nolang\n\u{6f22} = \u{5b57}\n```", "code.frame"),
            ("nolang", "code.lang"),
            ("\u{6f22} = \u{5b57}", "code.block"),
        ],
    );
}

/// A tab is as many cells as it takes, all of its character.
#[test]
fn a_tab_is_coloured_over_all_its_cells() {
    let text = "a\t~~bb\tc~~\td\n\nend\n";
    let mut v = written(text, TALL);
    v.ok("view.goto", json!({"target": "bottom"}));
    assert_painted(&mut v, "dark", text, &[("~~bb\tc~~", "strike")]);
    let tab = place_of(text, "\tc").start;
    let cells = v.cells();
    let cells: Vec<_> = cells.iter().filter(|cell| cell.at == tab).collect();
    assert!(cells.len() > 1, "the premise: {cells:?}");
    for cell in cells {
        assert_eq!(cell.style, look("dark", "strike"), "{cell:?}");
    }
}

fn long() -> String {
    format!(
        "{}**strong {}*em* after** then [a link](a.md) end\n\nend.\n",
        "word ".repeat(6),
        "more ".repeat(8)
    )
}

const LONG: [(&str, &str); 4] = [
    ("*em*", "emphasis"),
    (" after** then ", "strong"),
    (" then ", "plain"),
    ("[a link](a.md)", "link+link"),
];

/// The pieces of [`long`], the strong text first.
fn long_pieces(text: &str) -> Vec<(&str, &'static str)> {
    let strong = place_of(text, "**strong").start..place_of(text, "after**").end;
    let mut pieces = vec![(&text[strong], "strong")];
    pieces.extend(LONG);
    pieces
}

#[test]
fn a_line_that_wraps_is_coloured_on_every_row() {
    let text = long();
    let mut v = written(&text, NARROW);
    v.ok("view.goto", json!({"target": "bottom"}));
    assert_all_shown(&mut v, &text);
    assert_painted(&mut v, "dark", &text, &long_pieces(&text));
    let rows: std::collections::BTreeSet<u16> = v
        .cells()
        .iter()
        .filter(|cell| cell.style == look("dark", "strong"))
        .map(|cell| cell.cell.1)
        .collect();
    assert!(rows.len() >= 3, "the premise: {rows:?}");
}

#[test]
fn a_line_scrolled_sideways_is_coloured_where_it_is_shown() {
    let text = long();
    let mut v = written(&text, NARROW);
    v.ok("view.wrap", json!({"enabled": false}));
    v.ok("view.goto", json!({"target": "bottom"}));
    let mut seen = std::collections::BTreeSet::new();
    for offset in 0..110 {
        v.ok("view.hscroll", json!({"offset": offset}));
        assert_painted(&mut v, "dark", &text, &long_pieces(&text));
        seen.extend(v.drawn().into_keys());
    }
    let link = place_of(&text, "[a link](a.md)");
    assert!(link.clone().all(|at| seen.contains(&at)), "the premise");
}

/// With line numbers the text begins further right.
#[test]
fn line_numbers_are_not_coloured_and_move_nothing() {
    let text = "# One\n\nsome *em*\n\nend\n";
    let mut v = written(text, TALL);
    let set = json!({"name": "view.line_numbers", "value": true});
    v.ok("config.set", set);
    v.ok("view.goto", json!({"target": "bottom"}));
    let pieces = [("# One", "heading.1"), ("*em*", "emphasis")];
    assert_painted(&mut v, "dark", text, &pieces);
    let (left, y) = v.drawn()[&0].cell;
    assert!(left > 0, "the premise");
    let gutter = look("dark", "rule").fg;
    for x in 0..left {
        let style = v.style((x, y));
        assert!(style.fg.is_none() || style.fg == gutter, "{x}: {style:?}");
        assert!(!style.bold, "{x}: {style:?}");
    }
}

/// A line of more than 16 KiB is laid out in pieces.
#[test]
fn what_is_far_into_a_very_long_line_is_coloured() {
    let filler = "word ".repeat(8_000);
    let text = format!("{filler}**strong *em* it** and [far](a.md) end\n");
    let mut v = written(&text, TALL);
    v.ok("view.goto", json!({"target": "bottom"}));
    v.ok("view.scroll", json!({"unit": "line", "count": -3}));
    v.ok("view.goto", json!({"target": "bottom"}));
    let shown = v.drawn();
    let marks = place_of(&text, "**strong *em* it**").start..text.len() - 1;
    assert!(
        marks.clone().all(|at| shown.contains_key(&at)),
        "the premise"
    );
    let pieces = [
        ("**strong *em* it**", "strong"),
        ("*em*", "emphasis"),
        ("[far](a.md)", "link+link"),
    ];
    assert_painted(&mut v, "dark", &text, &pieces);
}
