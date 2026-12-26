//! Labels in other scripts have their right widths, and no control or
//! bidi character of a label comes out.

mod common;

use common::{Grid, cells, check, drawn, texts};
use pathlamp_draw::{Glyphs, NotDrawn, TextDrawing};
use pathlamp_text::is_unsafe;

#[test]
fn a_box_is_as_wide_as_its_label() {
    for (label, width) in [
        ("Kök på ön", 9),
        ("日本語", 6),
        ("🎉", 2),
        ("Fest 🎉 日本", 12),
    ] {
        assert_eq!(cells(label), width);
        let drawing = drawn(
            &format!("flowchart LR\n  a[\"{label}\"]"),
            80,
            Glyphs::Unicode,
        );
        let line = "─".repeat(width + 2);
        assert_eq!(
            texts(&drawing),
            [
                format!("┌{line}┐"),
                format!("│ {label} │"),
                format!("└{line}┘"),
            ]
        );
        assert_eq!(drawing.width, width + 4);
    }
}

/// Characters that are several code points: an emoji joined of two, a
/// flag, one made an emoji by a selector, and a letter with its accent
/// apart.
#[test]
fn a_box_is_straight_round_a_character_of_several_code_points() {
    for label in ["👩\u{200d}💻", "🇸🇪", "❤\u{fe0f}", "o\u{308}l"] {
        let drawing = drawn(
            &format!("flowchart LR\n  a[\"{label}\"]"),
            80,
            Glyphs::Unicode,
        );
        let rows = texts(&drawing);
        assert!(rows[1].contains(label), "{rows:#?}");
        for row in &rows {
            assert_eq!(cells(row), cells(label) + 4, "{label:?}: {rows:#?}");
        }
    }
}

#[test]
fn every_type_draws_labels_in_other_scripts() {
    let sources = [
        "flowchart LR\n  a[Kök] -->|går| b[日本]",
        "sequenceDiagram\n  participant a as Kök\n  participant b as 日本\n  a->>b: går",
        "classDiagram\n  class a[\"Kök\"]\n  class b[\"日本\"]\n  a --> b : går",
        "stateDiagram-v2\n  a : Kök\n  b : 日本\n  a --> b : går",
        "erDiagram\n  a[\"Kök\"]\n  b[\"日本\"]\n  a ||--|| b : \"går\"",
        "gantt\n  title går\n  dateFormat YYYY-MM-DD\n  Kök :a, 2026-03-02, 3d\n  日本 :after a, 3d",
    ];
    for source in sources {
        let answer = check(source, 80, Glyphs::Unicode).unwrap();
        let grid = Grid::new(&answer.unwrap_or_else(|why| panic!("{why:?}\n{source}")));
        for word in ["Kök", "日本", "går"] {
            assert!(grid.has(word), "{word}\n{grid}");
        }
    }
}

#[test]
fn tabs_and_windows_line_ends_change_nothing() {
    let plain = "flowchart LR\n  a[Write] --> b[Ship]\n";
    let expected = drawn(plain, 80, Glyphs::Unicode);
    for source in [
        plain.replace("  ", "\t"),
        plain.replace('\n', "\r\n"),
        plain.replace("  ", "\t").replace('\n', "\r\n"),
    ] {
        assert_eq!(drawn(&source, 80, Glyphs::Unicode), expected, "{source:?}");
    }
}

/// What could act on a terminal or reorder a row, as it stands in a file.
const UNSAFE: [&str; 9] = [
    "\u{1b}[31m",
    "\u{1b}]0 title\u{7}",
    "\u{1b}",
    "\u{8}\u{8}",
    "\u{7f}",
    "\u{9b}31m",
    "\u{202e}",
    "\u{2066}",
    "\u{e0041}",
];

/// The same as entities, which a mermaid reader turns into characters
/// after the source has been looked at.
const UNSAFE_ENTITIES: [&str; 8] = [
    "#27;", "&#27;", "&#x1b;", "#7;", "#155;", "#8238;", "#8294;", "#10;",
];

fn safe(source: &str) -> Result<TextDrawing, NotDrawn> {
    let mut last = Err(NotDrawn::Invalid);
    for glyphs in [Glyphs::Ascii, Glyphs::Unicode] {
        last = check(source, 80, glyphs).unwrap_or_else(|e| panic!("{e}\n{source:?}"));
    }
    last
}

#[test]
fn no_unsafe_character_of_a_label_comes_out() {
    for text in UNSAFE {
        assert!(text.chars().any(is_unsafe), "{text:?}");
    }
    for text in UNSAFE.iter().chain(&UNSAFE_ENTITIES) {
        // The reader still sees the rest of the label.
        for source in [
            format!("flowchart LR\n  a[\"red {text} tail\"]"),
            format!("sequenceDiagram\n  A->>B: red {text} tail"),
        ] {
            let drawing = safe(&source).unwrap_or_else(|why| panic!("{why:?}\n{source:?}"));
            let grid = Grid::new(&drawing);
            assert!(grid.has("red") && grid.has("tail"), "{source:?}\n{grid}");
        }
    }
}

#[test]
fn no_unsafe_character_comes_out_wherever_it_stands() {
    let mut drawings = 0;
    for text in UNSAFE.iter().chain(&UNSAFE_ENTITIES) {
        for source in [
            format!(
                "flowchart LR\n  a{text}b -->|x{text}y| c\n  subgraph g [f{text}g]\n    d\n  end"
            ),
            format!("---\ntitle: x{text}y\n---\nflowchart LR\n  a --> b"),
            format!(
                "sequenceDiagram\n  participant a as x{text}y\n  Note over a: n{text}m\n  loop x{text}y\n    a->>a: hi\n  end"
            ),
            format!(
                "classDiagram\n  class a[\"x{text}y\"] {{\n    +int m{text}n\n  }}\n  a --> b : x{text}y"
            ),
            format!("stateDiagram-v2\n  a : x{text}y\n  a --> b : x{text}y"),
            format!(
                "erDiagram\n  a[\"x{text}y\"] {{\n    int n \"x{text}y\"\n  }}\n  a ||--|| b : \"x{text}y\""
            ),
            format!(
                "gantt\n  title x{text}y\n  dateFormat YYYY-MM-DD\n  section x{text}y\n  x{text}y :a, 2026-03-02, 3d"
            ),
        ] {
            drawings += usize::from(safe(&source).is_ok());
        }
    }
    // Enough of them are drawn for this test to look at labels.
    assert!(drawings >= 40, "{drawings}");
}
