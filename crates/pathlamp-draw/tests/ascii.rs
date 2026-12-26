//! With ASCII glyphs there is only ASCII outside the labels.

mod common;

use common::{DIAGRAMS, Grid, check, row_text, texts};
use pathlamp_draw::{Glyphs, Role, TextDrawing};

fn ascii(source: &str, width: usize) -> TextDrawing {
    check(source, width, Glyphs::Ascii)
        .unwrap()
        .unwrap_or_else(|why| panic!("{why:?} at {width}\n{source}"))
}

fn assert_ascii(drawing: &TextDrawing) {
    for row in &drawing.rows {
        let row = row_text(row);
        assert!(row.is_ascii(), "{row:?}");
    }
}

#[test]
fn a_box_is_drawn_with_ascii() {
    let drawing = ascii("flowchart LR\n  a[Write]", 80);
    assert_eq!(texts(&drawing), ["+-------+", "| Write |", "+-------+"]);
}

#[test]
fn a_diagram_with_ascii_labels_is_all_ascii() {
    for (_, source) in DIAGRAMS {
        assert_ascii(&ascii(source, 80));
    }
}

#[test]
fn every_shape_and_line_has_an_ascii_form() {
    let sources = [
        "flowchart TD\n  a((Ring)) -.-> b[(Disk)]\n  b ==> c{{Six}}\n  c --o d[[Sub]]\n  d --x e>Flag]\n  e --- f[/Lean/]",
        "sequenceDiagram\n  actor A\n  participant B\n  A->>+B: ask\n  B--x-A: lost\n  A-)B: later\n  Note over A,B: both\n  loop again\n    B->>B: think\n  end\n  alt yes\n    A->B: one\n  else no\n    A-->B: two\n  end",
        "classDiagram\n  A <|-- B\n  A *-- C\n  A o-- D\n  A ..> E\n  A ..|> F",
        "stateDiagram-v2\n  state pick <<choice>>\n  state split <<fork>>\n  [*] --> pick\n  pick --> split\n  split --> A\n  split --> B\n  A --> [*]\n  note right of B : beside",
        "erDiagram\n  A |o--o| B : has\n  A }|..|{ C : holds",
        "gantt\n  dateFormat YYYY-MM-DD\n  Half :a, 2026-03-02, 3d\n  Mark :milestone, m, after a, 0d\n  Rest :crit, after m, 5d",
    ];
    for source in sources {
        assert_ascii(&ascii(source, 80));
    }
}

/// The mark of a cut is ours, not the label's.
#[test]
fn a_label_that_is_cut_is_marked_with_ascii() {
    let source = "gantt\n  title A long title for a narrow window that has no room for all of it\n  dateFormat YYYY-MM-DD\n  Prepare the ground behind the house for the summer flowers :a, 2026-03-02, 3d";
    assert_ascii(&ascii(source, 30));
}

#[test]
fn a_label_keeps_its_own_characters() {
    let source =
        "flowchart LR\n  a[Kök] -->|går| b[日本]\n  subgraph g [Trädgård]\n    c[Sådd]\n  end";
    let drawing = ascii(source, 80);
    let grid = Grid::new(&drawing);
    for word in ["Kök", "går", "日本", "Trädgård", "Sådd"] {
        assert!(grid.has(word), "{word}\n{grid}");
    }
    for run in drawing.rows.iter().flatten() {
        if matches!(run.role, Role::Node | Role::Edge | Role::Blank) {
            assert!(run.text.is_ascii(), "{run:?}");
        }
        // A frame's title may have the role of the frame.
        let own = |c: char| c.is_ascii() || source.contains(c);
        assert!(run.text.chars().all(own), "{run:?}");
    }
}
