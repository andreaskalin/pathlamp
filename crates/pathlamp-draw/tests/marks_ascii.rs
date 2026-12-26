//! What the larger marks leave as it was: the ASCII drawings, the width
//! of each row, the roles, and the marks that were large enough.

mod common;

use common::marks::MARKED;
use common::{DIAGRAMS, cells, drawn, texts};
use pathlamp_draw::{Glyphs, Role, TextDrawing};

/// The ASCII drawings at 80 cells, each after a line with its name, as
/// they were before the marks were changed.
const ASCII: &str = include_str!("ascii_drawings.txt");

#[test]
fn an_ascii_drawing_is_as_it_was() {
    let mut rows = ASCII.lines();
    for (name, source) in DIAGRAMS.iter().chain(&MARKED) {
        assert_eq!(rows.next(), Some(format!("== {name}").as_str()));
        let drawing = texts(&drawn(source, 80, Glyphs::Ascii));
        let expected: Vec<&str> = rows.by_ref().take(drawing.len()).collect();
        assert_eq!(drawing, expected, "{name}");
    }
    assert_eq!(rows.next(), None);
}

/// The runs of each row: their roles and their widths.
fn runs(drawing: &TextDrawing) -> Vec<Vec<(Role, usize)>> {
    let row = |row: &Vec<pathlamp_draw::Run>| {
        row.iter().map(|run| (run.role, cells(&run.text))).collect()
    };
    drawing.rows.iter().map(row).collect()
}

/// The library lays a diagram out before it picks the glyphs, so the
/// ASCII drawing says which runs there are.
#[test]
fn a_row_has_the_width_and_the_roles_it_has_in_ascii() {
    let labels = "flowchart LR\n  a[▸ ⬥] -->|▾| b[B]\n  subgraph g [◃]\n    c[C]\n  end\n";
    let sources = DIAGRAMS.iter().chain(&MARKED).map(|(_, source)| *source);
    for source in sources.chain([labels]) {
        let unicode = drawn(source, 80, Glyphs::Unicode);
        let ascii = drawn(source, 80, Glyphs::Ascii);
        assert_eq!(unicode.width, ascii.width, "{source}");
        assert_eq!(runs(&unicode), runs(&ascii), "{source}");
    }
}

#[test]
fn the_other_marks_stay() {
    for (name, marks) in [
        ("choice", "⬤◉"),
        ("commits", "⬤◉╳"),
        ("messages", "╳"),
        ("entities", "oVɅ┼"),
    ] {
        let (_, source) = MARKED.iter().find(|(n, _)| *n == name).unwrap();
        let picture = texts(&drawn(source, 80, Glyphs::Unicode)).join("\n");
        for mark in marks.chars() {
            assert!(picture.contains(mark), "{mark} in {name}\n{picture}");
        }
    }
}
